//! `--mstp PORT` of the commands: joins an MS/TP trunk like the program does (docs/concept-mstp.md).
//! Listening comes first and sends nothing; bacnetio joins only at the speed it heard and at an
//! address nobody answered from.

use anyhow::{Context, anyhow, bail};
use bacnetio::connection::{self, Connection, Trunk};
use bacnetio::mstp::{self, Heard};
use bacnetio::waiting::Timings;
use clap::Args;

use crate::console::say;

#[derive(Args)]
pub struct MstpArgs {
    /// Serial port of an MS/TP trunk (COM7, /dev/ttyUSB0) instead of the IP network
    #[arg(long, value_name = "PORT", conflicts_with_all = ["interface", "bbmd", "port"])]
    pub mstp: Option<String>,
    /// Speed of the trunk: 9600, 19200, 38400, 76800 or 115200 (default: listen to find it)
    #[arg(long, requires = "mstp", value_parser = parse_baud)]
    pub baud: Option<u32>,
    /// Own station address, 0 to 127 (default: the free one right above the highest station heard)
    #[arg(long, requires = "mstp", value_parser = clap::value_parser!(u8).range(0..=127))]
    pub station: Option<u8>,
}

fn parse_baud(text: &str) -> Result<u32, String> {
    let baud = text
        .parse()
        .map_err(|_| format!("{text} is not a speed like 38400"))?;
    mstp::check_speed(baud)
}

/// Listens to the trunk on `port`, then joins it.
pub async fn join(args: &MstpArgs, port: &str) -> anyhow::Result<Connection> {
    let speeds = args
        .baud
        .map_or_else(|| mstp::SPEEDS.to_vec(), |baud| vec![baud]);
    say!("MS/TP: listening on {port} ...");
    let heard = mstp::listen(
        |baud| mstp::open_receive_only(port, baud),
        &speeds,
        mstp::LISTEN_PER_SPEED,
    )
    .await?;
    let trunk = trunk_to_join(port, &heard, args.station)?;
    say!(
        "Heard the trunk at {} baud, stations {}. Joining as station {}.",
        trunk.baud,
        station_list(&heard.stations),
        trunk.station
    );
    connection::open_mstp(&trunk, Timings::default()).await
}

/// Where bacnetio may join after listening, or why it must not.
fn trunk_to_join(port: &str, heard: &Heard, station: Option<u8>) -> anyhow::Result<Trunk> {
    let Some(baud) = heard.baud else {
        bail!("{}", nothing_clean(port, heard));
    };
    let station = station.or(heard.proposed_station).ok_or_else(|| {
        anyhow!("no free station address on the trunk: choose one with --station")
    })?;
    mstp::may_join(heard, baud, station)
        .map_err(|reason| anyhow!(reason))
        .with_context(|| format!("cannot join {port}"))?;
    Ok(Trunk {
        port: port.to_string(),
        baud,
        station,
        max_master: mstp::MAX_MASTER,
    })
}

/// Why no speed was found: octets came but no clean frames (as from a trunk at a speed that is
/// not tried, or swapped wires), or nothing came.
fn nothing_clean(port: &str, heard: &Heard) -> String {
    let damaged: Vec<String> = heard
        .trials
        .iter()
        .filter(|trial| trial.damaged > 0)
        .map(|trial| trial.baud.to_string())
        .collect();
    if damaged.is_empty() {
        return format!(
            "nothing was heard on {port}: check the cable, the port and the speed (--baud), and \
             that the trunk is in use"
        );
    }
    format!(
        "only damaged frames were heard on {port} at {} baud: possibly A and B swapped, no \
         termination, or a speed BACnetIO does not try (--baud)",
        damaged.join(", ")
    )
}

fn station_list(stations: &[u8]) -> String {
    let texts: Vec<String> = stations.iter().map(u8::to_string).collect();
    texts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(stations: Vec<u8>, proposed_station: Option<u8>) -> Heard {
        Heard {
            baud: Some(38_400),
            trials: Vec::new(),
            stations,
            max_master: Some(127),
            proposed_max_master: 127,
            lost_tokens: 0,
            proposed_station,
        }
    }

    #[test]
    fn the_proposed_station_is_taken_when_none_is_given() {
        let trunk = trunk_to_join("COM7", &heard(vec![5], Some(6)), None).unwrap();
        assert_eq!((trunk.baud, trunk.station), (38_400, 6));
        let chosen = trunk_to_join("COM7", &heard(vec![5], Some(6)), Some(127)).unwrap();
        assert_eq!(chosen.station, 127);
    }

    #[test]
    fn a_station_that_answered_is_refused() {
        let error = trunk_to_join("COM7", &heard(vec![5], Some(6)), Some(5)).unwrap_err();
        assert!(format!("{error:#}").contains("another device uses it"));
    }

    #[test]
    fn a_silent_port_is_not_joined() {
        let silent = Heard {
            baud: None,
            ..heard(Vec::new(), None)
        };
        let error = trunk_to_join("COM7", &silent, Some(1)).unwrap_err();
        assert!(error.to_string().contains("nothing was heard on COM7"));
    }

    #[test]
    fn the_speed_must_be_one_of_the_trunks() {
        assert_eq!(parse_baud("115200"), Ok(115_200));
        assert!(parse_baud("57600").is_err());
        assert!(parse_baud("fast").is_err());
    }
}
