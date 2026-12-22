// Windows: a program of its own with an icon in the notification area, not a console program; the
// commands attach to the console they were typed in (docs/concept-app-window.md section 9.3)
#![cfg_attr(windows, windows_subsystem = "windows")]
// Rust 1.99 cannot lay out the nested async commands of an Android release build within the default of 128
#![recursion_limit = "256"]

use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, anyhow};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::address::Address;
use bacnetio::connection::{self, BACNET_PORT, Connection, Endpoint};
use bacnetio::diagnosis;
use bacnetio::failure;
use bacnetio::interfaces::{self, Adapter, Subnet};
use bacnetio::mcp_bridge;
#[cfg(not(target_os = "android"))]
use bacnetio::mstp;
use bacnetio::points::{self, DeviceReading};
use bacnetio::scan::{self, Device, Reach, ScanReport, Search};
use bacnetio::server::{self, Open};
use bacnetio::waiting::Timings;
use bacnetio::{export, present, storage, table};
use clap::{Args, Parser, Subcommand};
use closing::Interrupted;
use console::say;
use mstp_cli::MstpArgs;

mod closing;
mod console;
mod mstp_cli;
#[cfg(windows)]
mod tray;
mod write_cli;

#[derive(Parser)]
#[command(
    version,
    about = "BACnet browser. Without a command it opens in a window of its own."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Port of the local web server
    #[arg(long, default_value_t = server::DEFAULT_PORT, global = true)]
    web_port: u16,
    /// Do not open the browser
    #[arg(long)]
    no_browser: bool,
    /// Open a tab in the default browser instead of a window of its own
    #[arg(long, conflicts_with = "no_browser")]
    tab: bool,
    /// Folder for the write log (default: the user's local application data)
    #[arg(long, value_name = "DIR", global = true)]
    data_dir: Option<PathBuf>,
    /// Offer the loopback interface as an adapter, for the browser tests' simulated devices
    #[arg(long, hide = true)]
    test_loopback: bool,
    /// Windows: no icon in the notification area; the server runs on the main thread (the browser
    /// tests and CI use it, so that no test depends on a desktop)
    #[arg(long, hide = true)]
    no_tray: bool,
}

/// The networks of `scan --network`, parsed as one list; under this name clap takes the whole list
/// as one value instead of one network per value.
type NetworkList = Vec<u16>;

#[derive(Subcommand)]
enum Command {
    /// Find BACnet devices on the network
    Scan {
        #[command(flatten)]
        link: NetworkArgs,
        /// Do not ask each address of the subnet directly
        #[arg(long, conflicts_with_all = ["network", "address", "mstp"])]
        no_sweep: bool,
        /// Save the device list as CSV (for Excel)
        #[arg(long, value_name = "FILE")]
        csv: Option<PathBuf>,
        /// Only devices with an ID in this range, e.g. 1000-1999
        #[arg(long, value_name = "FROM-TO", value_parser = parse_range)]
        range: Option<(u32, u32)>,
        /// Ask every address of this subnet instead of the adapter's, e.g. a plant behind a VPN
        #[arg(long, value_name = "NET/BITS", value_parser = Subnet::parse, conflicts_with_all = ["network", "address", "mstp"])]
        subnet: Option<Subnet>,
        /// Only the devices on these networks behind a router (1 to 65534, at most 64), e.g. MS/TP
        /// trunks: 166 or 166,170-175
        #[arg(long, value_name = "LIST", value_parser = scan::parse_networks)]
        network: Option<NetworkList>,
        /// Ask only this address, a device or a router (IP or IP:PORT), instead of everyone
        #[arg(long, value_name = "ADDRESS", value_parser = connection::parse_address, conflicts_with = "mstp")]
        address: Option<SocketAddrV4>,
    },
    /// Read the data points of one device
    Read {
        /// Device ID
        #[arg(required_unless_present = "address")]
        device: Option<u32>,
        /// IP address of the device; needed when it does not answer Who-Is
        #[arg(long, conflicts_with = "mstp")]
        address: Option<Ipv4Addr>,
        /// Save the point list as CSV (for Excel)
        #[arg(long, value_name = "FILE")]
        csv: Option<PathBuf>,
        #[command(flatten)]
        network: NetworkArgs,
    },
    /// Write a present value, e.g.: write 1001 ao:1 42.5 --priority 8
    Write {
        #[command(flatten)]
        target: DeviceArgs,
        /// Object: ai ao av bi bo bv msi mso msv and the instance, e.g. ao:1
        #[arg(value_parser = present::parse_object)]
        object: ObjectIdentifier,
        /// New value: a number, active/inactive, or a state number
        value: String,
        /// Priority 1 to 16; leave out for objects without priority array
        #[arg(long)]
        priority: Option<u8>,
    },
    /// Release a priority written before, e.g.: release 1001 ao:1 --priority 8
    Release {
        #[command(flatten)]
        target: DeviceArgs,
        #[arg(value_parser = present::parse_object)]
        object: ObjectIdentifier,
        #[arg(long)]
        priority: u8,
    },
    /// List network adapters
    Interfaces,
    /// Let an AI program read the plant: MCP over stdin and stdout, forwarded to the running bacnetio
    Mcp,
}

/// A device by ID, or by address when it does not answer Who-Is.
#[derive(Args)]
struct DeviceArgs {
    /// Device ID
    device: u32,
    /// IP address of the device; needed when it does not answer Who-Is
    #[arg(long, conflicts_with = "mstp")]
    address: Option<Ipv4Addr>,
    #[command(flatten)]
    network: NetworkArgs,
}

#[derive(Args)]
struct NetworkArgs {
    /// IP address of the network adapter to use (default: picked automatically)
    #[arg(long)]
    interface: Option<Ipv4Addr>,
    /// UDP port of the BACnet network
    #[arg(long, default_value_t = BACNET_PORT)]
    port: u16,
    /// Seconds to wait for answers to Who-Is (default: 3, on MS/TP 5)
    #[arg(long)]
    wait: Option<u64>,
    /// BBMD to register with, to reach devices in other subnets (IP or IP:PORT)
    #[arg(long, value_name = "ADDRESS", value_parser = connection::parse_address)]
    bbmd: Option<SocketAddrV4>,
    #[command(flatten)]
    mstp: MstpArgs,
}

impl Cli {
    /// How the start without a command shows the page; `None` with `--no-browser`.
    fn open(&self) -> Option<Open> {
        if self.no_browser {
            None
        } else if self.tab {
            Some(Open::Tab)
        } else {
            Some(Open::Window)
        }
    }
}

fn parse_range(text: &str) -> Result<(u32, u32), String> {
    let invalid = || format!("{text} is not a range like 1000-1999");
    let (from, to) = text.split_once('-').ok_or_else(invalid)?;
    let from = from.trim().parse().map_err(|_| invalid())?;
    let to = to.trim().parse().map_err(|_| invalid())?;
    if from > to {
        return Err(invalid());
    }
    Ok((from, to))
}

fn main() -> anyhow::Result<()> {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            // the help and the errors of clap are printed to the terminal the program was typed in
            console::attach_parent();
            error.exit()
        }
    };
    if cli.command.is_some() {
        console::attach_parent();
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("cannot start the runtime")?;
    #[cfg(windows)]
    if cli.command.is_none() && !cli.no_tray {
        return tray::run(runtime, tray::Start::of(cli));
    }
    let result = runtime.block_on(run(cli));
    if let Err(error) = &result
        && let Some(interrupted) = error.downcast_ref::<Interrupted>()
    {
        bacnetio::messages::write_notice(interrupted);
        std::process::exit(closing::INTERRUPTED_EXIT_CODE);
    }
    result
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    let open = cli.open();
    let data_dir = cli.data_dir.or_else(storage::default_dir);
    let Some(command) = cli.command else {
        let served = server::serve(cli.web_port, open, data_dir, cli.test_loopback, None).await;
        if let Err(error) = &served {
            bacnetio::messages::write_notice(format!("Error: {}", failure::chain(error)));
        }
        return served;
    };
    match command {
        Command::Scan {
            link,
            no_sweep,
            csv,
            range,
            subnet,
            network,
            address,
        } => {
            let search = Search::checked(
                range.map(|(from, _)| from),
                range.map(|(_, to)| to),
                network.unwrap_or_default(),
                address.map(Address::Ip),
                false,
            )
            .map_err(|reason| anyhow!(reason))?;
            scan(&link, no_sweep, csv, subnet, &search).await
        }
        Command::Read {
            device,
            address,
            csv,
            network,
        } => read(&network, device, address, csv).await,
        Command::Write {
            target,
            object,
            value,
            priority,
        } => write_cli::write_value(&target, object, &value, priority, data_dir.as_deref()).await,
        Command::Release {
            target,
            object,
            priority,
        } => write_cli::release(&target, object, priority, data_dir.as_deref()).await,
        Command::Interfaces => list_interfaces(),
        Command::Mcp => {
            let input = tokio::io::BufReader::new(tokio::io::stdin());
            mcp_bridge::run(cli.web_port, data_dir, input, tokio::io::stdout()).await
        }
    }
}

fn list_interfaces() -> anyhow::Result<()> {
    let adapters = interfaces::list(false).context("cannot list network adapters")?;
    let default = interfaces::pick_default(&adapters);
    for adapter in &adapters {
        let marker = if Some(adapter) == default { "*" } else { " " };
        say!(
            "{marker} {:<15} /{:<2}  {}",
            adapter.ip.to_string(),
            adapter.prefix_len,
            adapter.name
        );
    }
    if default.is_some() {
        say!("\n* used by default; choose another with: --interface <IP>");
    }
    Ok(())
}

async fn scan(
    network: &NetworkArgs,
    no_sweep: bool,
    csv: Option<PathBuf>,
    subnet: Option<Subnet>,
    search: &Search,
) -> anyhow::Result<()> {
    let adapter = choose_adapter(network)?;
    closing::run(connect(network, adapter.as_ref()), async |connection| {
        search_and_print(
            connection,
            network,
            adapter.as_ref(),
            no_sweep,
            csv,
            subnet,
            search,
        )
        .await
    })
    .await
}

async fn search_and_print(
    connection: &Connection,
    network: &NetworkArgs,
    adapter: Option<&Adapter>,
    no_sweep: bool,
    csv: Option<PathBuf>,
    subnet: Option<Subnet>,
    search: &Search,
) -> anyhow::Result<()> {
    let (sweep, targets) = match adapter {
        Some(adapter) => {
            diagnosis::plan_search_sweep(&search.reach, adapter, subnet, !no_sweep, network.port)
        }
        None => (diagnosis::Sweep::Disabled, Vec::new()),
    };
    let mut asking = format!("Searching: {}", what_is_asked(&search.reach));
    if let Some((from, to)) = search.instances {
        asking.push_str(&format!(" for the IDs {from}-{to}"));
    }
    if search.reach == Reach::Everywhere && !targets.is_empty() {
        asking.push_str(&format!(
            ", then asking {} addresses directly",
            targets.len()
        ));
    }
    say!("{asking} ...\n");

    let report =
        scan::run_search(&connection.client, wait(network), targets, search, &|_| {}).await?;
    let saved = save_csv(
        csv.as_deref(),
        export::device_list_csv(&report.devices),
        "Device list",
    )?;
    print_devices(&report);
    for router in &report.routers {
        let networks: Vec<String> = router.networks.iter().map(u16::to_string).collect();
        say!(
            "Router {} reaches network(s) {}",
            present::address_text(router.address),
            networks.join(", ")
        );
    }
    // the notes speak of the IP network: its adapter, broadcasts and sweep
    if let Some(adapter) = adapter {
        let context = diagnosis::Context {
            instances: search.instances,
            ..diagnosis::Context::new(sweep, adapter, connection.port_unavailable.clone())
        };
        for note in diagnosis::notes(&report, &context) {
            say!("Note: {note}");
        }
    }
    for (address, reason) in &report.refused {
        say!("  {address}: {reason}");
    }
    if let Some(saved) = saved {
        say!("{saved}");
    }
    Ok(())
}

/// Where the search of `scan` goes, for the line before it starts.
fn what_is_asked(reach: &Reach) -> String {
    match reach {
        Reach::Everywhere => "Who-Is broadcast".to_string(),
        Reach::Networks(networks) => match networks.as_slice() {
            [network] => format!("Who-Is to network {network}"),
            _ => format!("Who-Is to the networks {}", scan::networks_text(networks)),
        },
        Reach::Address(address) => format!("Who-Is to {address}"),
    }
}

async fn read(
    network: &NetworkArgs,
    device: Option<u32>,
    address: Option<Ipv4Addr>,
    csv: Option<PathBuf>,
) -> anyhow::Result<()> {
    let adapter = choose_adapter(network)?;
    closing::run(connect(network, adapter.as_ref()), async |connection| {
        let instance = locate(connection, network, device, address).await?;
        say!("Reading device {instance} ...\n");
        let reading = points::read_device(&connection.client, instance).await?;
        let saved = save_csv(
            csv.as_deref(),
            export::point_list_csv(instance, &reading.points),
            "Point list",
        )?;
        print_points(&reading);
        if let Some(saved) = saved {
            say!("{saved}");
        }
        Ok(())
    })
    .await
}

/// Opens the connection of a command to the device of `target` and runs `work` with it and the
/// device's ID; the connection is closed afterwards, see [`closing::run`].
async fn with_device<T>(
    target: &DeviceArgs,
    work: impl AsyncFnOnce(&Connection, u32) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let adapter = choose_adapter(&target.network)?;
    closing::run(
        connect(&target.network, adapter.as_ref()),
        async |connection| {
            let instance = locate(
                connection,
                &target.network,
                Some(target.device),
                target.address,
            )
            .await?;
            work(connection, instance).await
        },
    )
    .await
}

/// Finds the device on the open connection, by Who-Is for its ID or by asking its address.
async fn locate(
    connection: &Connection,
    network: &NetworkArgs,
    device: Option<u32>,
    address: Option<Ipv4Addr>,
) -> anyhow::Result<u32> {
    if let Some(reason) = &connection.port_unavailable {
        say!("Note: {}\n", diagnosis::port_note(reason));
    }
    let address = address.map(|ip| SocketAddrV4::new(ip, network.port));
    scan::locate(
        &connection.client,
        device,
        address.map(Into::into),
        wait(network),
    )
    .await
    .map_err(|error| match (address, &network.mstp.mstp) {
        (None, None) => {
            anyhow!(
                "{}. If `bacnetio scan` found it \"direct\", add --address <IP>.",
                failure::chain(&error)
            )
        }
        _ => error,
    })
}

/// The network adapter of the IP network, and the line that says which one; none for an MS/TP
/// trunk, which has none.
fn choose_adapter(network: &NetworkArgs) -> anyhow::Result<Option<Adapter>> {
    if network.mstp.mstp.is_some() {
        return Ok(None);
    }
    let adapter = interfaces::choose(network.interface, false)
        .map_err(|error| anyhow!("{error}; see: bacnetio interfaces"))?;
    say!(
        "Network: {} {}/{}",
        adapter.name,
        adapter.ip,
        adapter.prefix_len
    );
    Ok(Some(adapter))
}

/// Connects to the MS/TP trunk with `--mstp`, else to the IP network through `adapter`.
async fn connect(network: &NetworkArgs, adapter: Option<&Adapter>) -> anyhow::Result<Connection> {
    let (Some(adapter), None) = (adapter, &network.mstp.mstp) else {
        let port = network.mstp.mstp.as_deref().context("no network adapter")?;
        return mstp_cli::join(&network.mstp, port).await;
    };
    let endpoint = Endpoint {
        interface: adapter.ip,
        broadcast: adapter.broadcast(),
        port: network.port,
        bbmd: network.bbmd,
    };
    let connection = connection::open(&endpoint, Timings::default()).await?;
    if let Some(bbmd) = network.bbmd {
        say!("Registered as foreign device at BBMD {bbmd}");
    }
    Ok(connection)
}

/// Writes the CSV file, if one was asked for, and returns the line that says so. Called before
/// anything is printed: a console that is gone must not cost the file.
fn save_csv(path: Option<&Path>, csv: String, what: &str) -> anyhow::Result<Option<String>> {
    let Some(path) = path else {
        return Ok(None);
    };
    std::fs::write(path, csv).with_context(|| format!("cannot save {}", path.display()))?;
    Ok(Some(format!("{what} saved to {}", path.display())))
}

fn wait(network: &NetworkArgs) -> Duration {
    #[cfg(not(target_os = "android"))]
    let default = if network.mstp.mstp.is_some() {
        mstp::WHO_IS_WAIT
    } else {
        scan::DEFAULT_WHO_IS_WAIT
    };
    #[cfg(target_os = "android")]
    let default = scan::DEFAULT_WHO_IS_WAIT;
    network.wait.map_or(default, Duration::from_secs)
}

fn print_devices(report: &ScanReport) {
    if report.devices.is_empty() {
        say!("No devices found.\n");
        return;
    }
    say!("Found {} devices:", report.devices.len());
    let rows: Vec<Vec<String>> = report.devices.iter().map(device_row).collect();
    say!(
        "{}",
        table::render(
            &["ID", "Address", "Vendor", "Model", "Name", "Found by"],
            &rows
        )
    );
    say!();
    for device in &report.devices {
        if let Some(error) = &device.details.error {
            say!(
                "Device {}: some details could not be read ({error})",
                device.instance
            );
        }
    }
}

fn device_row(device: &Device) -> Vec<String> {
    let ip = present::address_text(device.address);
    let address = match &device.remote {
        None => ip,
        Some(remote) => format!(
            "net {} / {} via {ip}",
            remote.network,
            present::hex(&remote.mac)
        ),
    };
    let unknown = || "?".to_string();
    vec![
        device.instance.to_string(),
        address,
        device.details.vendor.clone().unwrap_or_else(unknown),
        device.details.model.clone().unwrap_or_else(unknown),
        device.details.name.clone().unwrap_or_else(unknown),
        if device.answered_who_is {
            "Who-Is"
        } else {
            "direct"
        }
        .to_string(),
    ]
}

fn print_points(reading: &DeviceReading) {
    say!("{} objects:", reading.points.len());
    let rows: Vec<Vec<String>> = reading
        .points
        .iter()
        .map(|point| {
            vec![
                present::object_text(point.object),
                point.name.clone().unwrap_or_default(),
                present::shown_value(point),
                present::status_text(point.status),
            ]
        })
        .collect();
    say!(
        "{}",
        table::render(&["Object", "Name", "Value", "Status"], &rows)
    );
    say!();
    for point in &reading.points {
        if let Some(error) = &point.error {
            say!("{}: {error}", present::object_text(point.object));
        }
    }
    for note in &reading.notes {
        say!("Note: {note}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flags_say_how_the_start_shows_the_page() {
        let open = |args: &[&str]| Cli::try_parse_from(args).map(|cli| cli.open()).ok();
        assert_eq!(open(&["bacnetio"]), Some(Some(Open::Window)));
        assert_eq!(open(&["bacnetio", "--tab"]), Some(Some(Open::Tab)));
        assert_eq!(open(&["bacnetio", "--no-browser"]), Some(None));
        // one says where to open the page, the other not to
        assert_eq!(open(&["bacnetio", "--tab", "--no-browser"]), None);
    }
}
