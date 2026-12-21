//! MS/TP over a serial port (docs/concept-mstp.md): the ports to choose from, listening to a
//! trunk without joining it, to find its speed, its stations and a free address for bacnetio, and
//! whether bacnetio keeps the token ring's timing once it joined.

use std::time::Duration;

use anyhow::Context;
use bacnet_transport::any::AnyTransport;
use bacnet_transport::mstp::MstpDiagnosticsSnapshot;
use bacnet_transport::mstp::monitor::{
    MaxMaster, MonitorConfig, MonitorRead, MonitorStats, MstpMonitor,
};
use bacnet_transport::mstp_serial::{ReceiveOnlyPort, SerialConfig};
use serde::Serialize;

/// The speeds MS/TP trunks run at, the most common first (Clause 9.2.1 allows 9600 to 115200).
pub const SPEEDS: [u32; 5] = [38_400, 76_800, 19_200, 9_600, 115_200];
/// The highest master address on a trunk (Clause 9.5.2).
pub const MAX_MASTER: u8 = 127;
/// How long to listen at one speed: a token ring passes the token many times a second, and a
/// lone master still polls for others at least every few hundred milliseconds.
pub const LISTEN_PER_SPEED: Duration = Duration::from_secs(2);
/// How long Who-Is answers are awaited on a trunk: it answers only as the token comes round, so
/// longer than on IP.
pub const WHO_IS_WAIT: Duration = Duration::from_secs(5);
/// Valid frames needed before a speed counts as the trunk's: one could be chance.
const FRAMES_FOR_A_SPEED: u64 = 3;

/// A serial port to choose, as the system names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SerialPortChoice {
    /// `COM3`, `/dev/ttyACM0`.
    pub name: String,
    /// What the adapter calls itself (`USB Single Serial`), when it says.
    pub description: Option<String>,
    pub usb: bool,
}

/// The serial ports of this computer, USB adapters first.
pub fn serial_ports() -> anyhow::Result<Vec<SerialPortChoice>> {
    let ports = tokio_serial::available_ports().context("cannot list the serial ports")?;
    let mut choices: Vec<SerialPortChoice> = ports
        .into_iter()
        .map(|port| match port.port_type {
            tokio_serial::SerialPortType::UsbPort(usb) => SerialPortChoice {
                name: port.port_name,
                description: usb.product.or(usb.manufacturer),
                usb: true,
            },
            _ => SerialPortChoice {
                name: port.port_name,
                description: None,
                usb: false,
            },
        })
        .collect();
    sort_ports(&mut choices);
    Ok(choices)
}

fn sort_ports(choices: &mut [SerialPortChoice]) {
    choices.sort_by(|a, b| b.usb.cmp(&a.usb).then_with(|| a.name.cmp(&b.name)));
}

/// What listening at one speed heard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trial {
    pub baud: u32,
    /// Frames with a valid header and data.
    pub frames: u64,
    /// Frames the decoder refused: a broken CRC, a frame cut off, octets that make no frame.
    pub damaged: u64,
}

/// What bacnetio heard on a trunk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Heard {
    /// The trunk's speed, or none when no speed gave clean frames.
    pub baud: Option<u32>,
    /// Every speed tried, in order.
    pub trials: Vec<Trial>,
    /// Stations that sent a frame at the trunk's speed.
    pub stations: Vec<u8>,
    /// The highest master address the stations poll for, as far as their polls show.
    pub max_master: Option<u8>,
    /// The Max_Master proposed for bacnetio: what the stations poll up to where their polls
    /// show it for sure, else [`MAX_MASTER`].
    pub proposed_max_master: u8,
    /// Silences long enough to mean the token was lost.
    pub lost_tokens: u64,
    /// The address proposed for bacnetio: the highest free one up to Max_Master.
    pub proposed_station: Option<u8>,
}

/// The trunk's speed: the speed tried with the most valid frames, with more valid frames than
/// damaged ones. A wrong speed yields garbage, rarely a frame whose CRC holds.
pub fn trunk_speed(trials: &[Trial]) -> Option<u32> {
    trials
        .iter()
        .filter(|trial| trial.frames >= FRAMES_FOR_A_SPEED && trial.frames > trial.damaged)
        .max_by_key(|trial| trial.frames)
        .map(|trial| trial.baud)
}

/// `baud` when it is a speed MS/TP trunks run at, otherwise the reason in words.
pub fn check_speed(baud: u32) -> Result<u32, String> {
    if SPEEDS.contains(&baud) {
        return Ok(baud);
    }
    Err(format!(
        "{baud} baud is no MS/TP speed: 9600, 19200, 38400, 76800 or 115200"
    ))
}

/// The first free address right above a station heard, the highest station first, up to
/// `max_master`. A master polls the addresses after its own one by one, in a ring only one every
/// 50 token passes (Clause 9.5.6): right above it bacnetio is taken into the ring at once, at 127
/// it may wait minutes (decided with the maintainer on 7 November 2026). Without such an address,
/// the highest free one.
pub fn proposed_station(stations: &[u8], max_master: Option<u8>) -> Option<u8> {
    let highest = max_master.unwrap_or(MAX_MASTER).min(MAX_MASTER);
    let free = |address: &u8| *address <= highest && !stations.contains(address);
    let mut heard: Vec<u8> = stations.to_vec();
    heard.sort_unstable_by(|a, b| b.cmp(a));
    heard
        .iter()
        .filter_map(|station| station.checked_add(1))
        .find(free)
        .or_else(|| (0..=highest).rev().find(free))
}

/// The Max_Master to poll for, from what the stations' polls showed. Only a wrap to 0 shows a
/// station's Max_Master; the highest address polled so far is a lower bound, and polling up to
/// that alone would leave masters above it out. So the highest wrap, unless a station or a poll
/// was seen above it, else [`MAX_MASTER`].
fn proposed_max_master(stations: &[u8], polls: &[MaxMaster]) -> u8 {
    let shown = polls.iter().filter_map(|poll| match poll {
        MaxMaster::Exact(address) => Some(*address),
        MaxMaster::AtLeast(_) => None,
    });
    let seen = polls
        .iter()
        .map(|poll| poll.value())
        .chain(stations.iter().copied());
    match (shown.max(), seen.max()) {
        (Some(wrap), Some(highest)) if wrap >= highest => wrap,
        _ => MAX_MASTER,
    }
}

/// Whether bacnetio as `station` may poll up to `max_master` (Clause 9.5.2: a master's own
/// address is at most its Max_Master). The reason in words when not.
pub fn check_max_master(station: u8, max_master: u8) -> Result<(), String> {
    if !(1..=MAX_MASTER).contains(&max_master) {
        return Err(format!("Max_Master is 1 to {MAX_MASTER}, not {max_master}"));
    }
    if station > max_master {
        return Err(format!(
            "station {station} is above Max_Master {max_master}"
        ));
    }
    Ok(())
}

/// Whether bacnetio may join the trunk it heard at `baud` as `station`: only at the speed it
/// heard, and never at an address that answered (docs/concept-mstp.md, "Joining a trunk is an
/// intervention"). The reason in words when not.
pub fn may_join(heard: &Heard, baud: u32, station: u8) -> Result<(), String> {
    match heard.baud {
        None => return Err("nothing was heard on this port: listen to the trunk first".to_string()),
        Some(found) if found != baud => {
            return Err(format!(
                "the trunk was heard at {found} baud, not {baud}: listen again at {baud} first"
            ));
        }
        Some(_) => {}
    }
    if station > MAX_MASTER {
        return Err(format!(
            "station {station} is above {MAX_MASTER}, the highest master address"
        ));
    }
    if heard.stations.contains(&station) {
        return Err(format!(
            "station {station} answered while listening: another device uses it"
        ));
    }
    Ok(())
}

/// Listens at each speed in turn until one gives clean frames, opening the line anew for each.
/// `open` hands out a receive-only reader at a speed.
pub async fn listen<R, F>(mut open: F, speeds: &[u32], per_speed: Duration) -> anyhow::Result<Heard>
where
    R: MonitorRead + Send + 'static,
    F: FnMut(u32) -> anyhow::Result<R>,
{
    let mut trials = Vec::new();
    let mut found = None;
    for &baud in speeds {
        let stats = listen_at(open(baud)?, baud, per_speed).await?;
        trials.push(trial(baud, &stats));
        if trunk_speed(&trials) == Some(baud) {
            found = Some(stats);
            break;
        }
    }
    Ok(heard(trials, found.as_ref()))
}

async fn listen_at<R>(reader: R, baud: u32, duration: Duration) -> anyhow::Result<MonitorStats>
where
    R: MonitorRead + Send + 'static,
{
    let mut monitor = MstpMonitor::start(reader, MonitorConfig::new(baud))
        .await
        .with_context(|| format!("cannot listen at {baud} baud"))?;
    tokio::time::sleep(duration).await;
    monitor
        .stop()
        .await
        .with_context(|| format!("listening at {baud} baud failed"))
}

fn trial(baud: u32, stats: &MonitorStats) -> Trial {
    let errors = &stats.errors;
    Trial {
        baud,
        frames: stats.frames.total(),
        damaged: errors.header_crc + errors.data_crc + errors.malformed + errors.frame_aborts,
    }
}

fn heard(trials: Vec<Trial>, found: Option<&MonitorStats>) -> Heard {
    let Some(stats) = found else {
        return Heard {
            baud: None,
            trials,
            stations: Vec::new(),
            max_master: None,
            proposed_max_master: MAX_MASTER,
            lost_tokens: 0,
            proposed_station: None,
        };
    };
    let stations: Vec<u8> = stats.present_stations().collect();
    let polls: Vec<MaxMaster> = stats
        .stations
        .values()
        .filter_map(|station| station.max_master)
        .collect();
    let max_master = polls.iter().map(|poll| poll.value()).max();
    let proposed_max_master = proposed_max_master(&stations, &polls);
    Heard {
        baud: trials.last().map(|trial| trial.baud),
        proposed_station: proposed_station(&stations, Some(proposed_max_master)),
        proposed_max_master,
        trials,
        stations,
        max_master,
        lost_tokens: stats.lost_tokens,
    }
}

/// Opens a serial port to listen only: nothing is sent.
pub fn open_receive_only(port: &str, baud: u32) -> anyhow::Result<ReceiveOnlyPort> {
    let config = SerialConfig {
        port_name: port.to_string(),
        baud_rate: baud,
    };
    ReceiveOnlyPort::open(&config, None).map_err(|error| {
        let error: anyhow::Error = error.into();
        if is_permission_denied(&error) {
            error.context(format!(
                "no permission to open {port}: add yourself to the group dialout \
                 (sudo usermod -aG dialout $USER) and log in again"
            ))
        } else {
            error.context(format!("cannot open {port}"))
        }
    })
}

fn is_permission_denied(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.kind() == std::io::ErrorKind::PermissionDenied)
            || cause.to_string().contains("Permission denied")
    })
}

/// Whether bacnetio answers the token ring in time, counted since it joined the trunk
/// (docs/concept-mstp.md, "Answering the token in time"). An answer to a Poll For Master that
/// cannot start within 20 ms is dropped, and the polling master leaves bacnetio out of the ring.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TokenTiming {
    /// Tokens bacnetio passed on to the next station.
    pub token_rotations: u64,
    /// Answers dropped unsent because they could no longer start in time: the asker had stopped
    /// waiting. Above zero, bacnetio answers too late.
    pub expired_requests: u64,
    /// Answers that started after their send-by time; they were still sent.
    pub late_replies: u64,
    /// Own frames that waited because the line was active just before them.
    pub deferred_starts: u64,
    /// Token passes repeated because the next station did not take the token.
    pub token_retries: u64,
    /// Tokens bacnetio made anew after the token was lost: the ring broke, or bacnetio is alone.
    pub token_regenerations: u64,
    /// The largest delay of any timer wake since joining past the moment it was due, in
    /// milliseconds: about 15 on Windows without the fine timer, about 1 with it. A single late
    /// wake stays here until bacnetio leaves the trunk.
    pub longest_wake_delay_ms: f64,
    /// The MAC loop runs on a thread of its own, apart from the web server and reading.
    pub dedicated_thread: bool,
}

impl TokenTiming {
    fn of(snapshot: &MstpDiagnosticsSnapshot, dedicated_thread: bool) -> Self {
        let mac = &snapshot.mac;
        let wake_delay_us = mac.deadline_lateness.max.as_micros() as f64;
        Self {
            token_rotations: mac.token_rotations,
            expired_requests: mac.expired_requests,
            late_replies: mac.late_replies,
            deferred_starts: mac.deferred_starts,
            token_retries: mac.token_retries,
            token_regenerations: mac.token_regenerations,
            longest_wake_delay_ms: (wake_delay_us / 100.0).round() / 10.0,
            dedicated_thread,
        }
    }
}

/// The token timing of the client's trunk; `None` when the client is not on one.
pub fn token_timing(client: &crate::connection::Client) -> Option<TokenTiming> {
    let AnyTransport::Mstp(transport) = client.transport() else {
        return None;
    };
    let diagnostics = transport.diagnostics();
    let dedicated_thread = diagnostics
        .execution_status()
        .is_some_and(|status| status.dedicated_thread);
    Some(TokenTiming::of(&diagnostics.snapshot(), dedicated_thread))
}

/// Whether the serial line of the client's trunk is gone, as when the USB adapter is pulled out:
/// the transport ends its MAC loop at the first failed read, counts it and refuses every send
/// (bacnet-transport, `serial_read_errors`). Only a read error tells so on every system; where
/// only a write fails, the MAC loop goes on and so does this answer. `false` off a trunk.
pub fn adapter_lost(client: &crate::connection::Client) -> bool {
    let AnyTransport::Mstp(transport) = client.transport() else {
        return false;
    };
    transport.diagnostics().snapshot().serial_read_errors > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_timing_takes_the_counts_that_tell_a_late_answer() {
        let mut snapshot = MstpDiagnosticsSnapshot::default();
        snapshot.mac.token_rotations = 330;
        snapshot.mac.expired_requests = 138;
        snapshot.mac.late_replies = 4;
        snapshot.mac.deferred_starts = 2;
        snapshot.mac.token_retries = 3;
        snapshot.mac.token_regenerations = 1;
        // the MS/TP core's own time type, which bacnet-network re-exports
        snapshot.mac.deadline_lateness.max =
            bacnet_network::router_table::Duration::from_micros(15_620);
        let timing = TokenTiming::of(&snapshot, true);
        assert_eq!(
            serde_json::to_value(timing).unwrap(),
            serde_json::json!({
                "token_rotations": 330,
                "expired_requests": 138,
                "late_replies": 4,
                "deferred_starts": 2,
                "token_retries": 3,
                "token_regenerations": 1,
                "longest_wake_delay_ms": 15.6,
                "dedicated_thread": true,
            })
        );
    }

    fn trial(baud: u32, frames: u64, damaged: u64) -> Trial {
        Trial {
            baud,
            frames,
            damaged,
        }
    }

    #[test]
    fn the_speed_with_clean_frames_is_the_trunks() {
        let trials = [
            trial(38_400, 0, 12),
            trial(76_800, 40, 1),
            trial(19_200, 2, 0),
        ];
        assert_eq!(trunk_speed(&trials), Some(76_800));
    }

    #[test]
    fn mostly_damaged_frames_or_too_few_find_no_speed() {
        assert_eq!(trunk_speed(&[trial(38_400, 5, 9)]), None);
        assert_eq!(trunk_speed(&[trial(38_400, 2, 0)]), None);
        assert_eq!(trunk_speed(&[]), None);
    }

    #[test]
    fn the_free_address_right_above_the_highest_station_is_proposed() {
        assert_eq!(proposed_station(&[5, 6, 7], None), Some(8));
        assert_eq!(proposed_station(&[8, 5, 6, 7], Some(127)), Some(9));
        // the highest station sits at Max_Master: right above a lower one
        assert_eq!(proposed_station(&[5, 63], Some(63)), Some(6));
        assert_eq!(proposed_station(&[], Some(200)), Some(127));
        let all: Vec<u8> = (0..=3).collect();
        assert_eq!(proposed_station(&all, Some(3)), None);
    }

    #[test]
    fn joining_needs_the_speed_heard_and_a_free_address() {
        let heard = Heard {
            baud: Some(38_400),
            trials: Vec::new(),
            stations: vec![5, 6],
            max_master: Some(127),
            proposed_max_master: 127,
            lost_tokens: 0,
            proposed_station: Some(7),
        };
        assert_eq!(may_join(&heard, 38_400, 7), Ok(()));
        assert!(
            may_join(&heard, 38_400, 6)
                .unwrap_err()
                .contains("another device uses it")
        );
        assert!(
            may_join(&heard, 76_800, 7)
                .unwrap_err()
                .contains("heard at 38400 baud")
        );
        assert!(
            may_join(&heard, 38_400, 128)
                .unwrap_err()
                .contains("above 127")
        );
        let silent = Heard {
            baud: None,
            ..heard
        };
        assert!(
            may_join(&silent, 38_400, 7)
                .unwrap_err()
                .contains("listen to the trunk first")
        );
    }

    #[test]
    fn max_master_is_taken_from_a_wrap_and_never_from_a_lower_bound() {
        use MaxMaster::{AtLeast, Exact};
        assert_eq!(proposed_max_master(&[5, 9], &[Exact(63)]), 63);
        assert_eq!(proposed_max_master(&[5, 9], &[AtLeast(8), Exact(63)]), 63);
        // only a lower bound, nothing polled, or something above the wrap: all of them
        assert_eq!(proposed_max_master(&[5, 9], &[AtLeast(40)]), 127);
        assert_eq!(proposed_max_master(&[5], &[]), 127);
        assert_eq!(proposed_max_master(&[70], &[Exact(63)]), 127);
        assert_eq!(proposed_max_master(&[5], &[Exact(31), AtLeast(40)]), 127);
    }

    #[test]
    fn max_master_is_1_to_127_and_at_least_the_own_address() {
        assert_eq!(check_max_master(6, 6), Ok(()));
        assert_eq!(check_max_master(0, 127), Ok(()));
        assert!(check_max_master(0, 0).unwrap_err().contains("1 to 127"));
        assert!(check_max_master(6, 128).unwrap_err().contains("1 to 127"));
        assert!(
            check_max_master(10, 9)
                .unwrap_err()
                .contains("above Max_Master 9")
        );
    }

    #[test]
    fn only_the_speeds_of_trunks_are_accepted() {
        assert_eq!(check_speed(76_800), Ok(76_800));
        assert!(check_speed(57_600).unwrap_err().contains("no MS/TP speed"));
    }

    #[test]
    fn usb_adapters_come_first() {
        let port = |name: &str, usb| SerialPortChoice {
            name: name.to_string(),
            description: None,
            usb,
        };
        let mut ports = vec![
            port("/dev/ttyS0", false),
            port("/dev/ttyUSB1", true),
            port("/dev/ttyACM0", true),
        ];
        sort_ports(&mut ports);
        let names: Vec<&str> = ports.iter().map(|port| port.name.as_str()).collect();
        assert_eq!(names, ["/dev/ttyACM0", "/dev/ttyUSB1", "/dev/ttyS0"]);
    }
}
