//! A simulated MS/TP device on a pseudo-terminal, to try MS/TP without an adapter or a trunk
//! (docs/concept-mstp.md): `cargo run --example simulated_mstp -- [station]`. Linux only.
//!
//! It prints the terminal's name (`/dev/pts/7`); bacnetio opens it like a USB adapter. With
//! `--test-loopback`, set `BACNETIO_TEST_SERIAL` to that name and bacnetio lists it as a port.
//! A pseudo-terminal has no real speed: listening hears the device at any speed it tries first.
//!
//! `--fault KIND` makes the station fail the way real ones do, with the default behaviour left as
//! it is without it (the station is then a raw one, with no device behind it):
//! - `wrong-baud`: its frames are garbage at the trunk's speed, as from a station set to another
//!   speed (a pseudo-terminal cannot differ in speed, so the garbage is made on the line)
//! - `keeps-token`: answers Poll For Master, takes the token, sends one frame and never passes it on
//! - `no-answer`: answers Poll For Master and passes the token back, but never answers a request,
//!   like a controller that was configured wrongly

#[cfg(unix)]
mod pty {
    use bacnet_transport::mstp::{MstpConfig, MstpTransport, SerialPort};
    use bacnet_types::error::Error;
    use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};
    use tokio::sync::Mutex;
    use tokio_serial::SerialStream;

    pub const SPEED: u32 = 38_400;

    /// The device's end of the pseudo-terminal, read and written at the same time.
    pub struct Port {
        reader: Mutex<ReadHalf<SerialStream>>,
        writer: Mutex<WriteHalf<SerialStream>>,
    }

    impl SerialPort for Port {
        async fn write(&self, data: &[u8]) -> Result<(), Error> {
            let mut writer = self.writer.lock().await;
            writer.write_all(data).await.map_err(Error::Transport)?;
            writer.flush().await.map_err(Error::Transport)
        }

        async fn read(&self, buf: &mut [u8]) -> Result<usize, Error> {
            self.reader
                .lock()
                .await
                .read(buf)
                .await
                .map_err(Error::Transport)
        }
    }

    /// The device's transport and the terminal's name for bacnetio. The terminal stays open
    /// here too, without a lock, so the device keeps running while no bacnetio has it open.
    /// A bacnetio that was killed cannot take back its exclusive mark on the terminal, and as the
    /// terminal stays open here, the system never clears it as it does for a USB adapter: every
    /// later opening would be refused as busy. So it is cleared here, now and then.
    pub async fn keep_openable(terminal: std::fs::File) {
        use std::os::fd::AsRawFd;
        loop {
            // SAFETY: TIOCNXCL takes no argument and only clears a flag of this open terminal
            unsafe { libc::ioctl(terminal.as_raw_fd(), libc::TIOCNXCL) };
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
    }

    pub fn open_port() -> (Port, String, std::fs::File) {
        use tokio_serial::SerialPort as _;
        let (device_end, other_end) = SerialStream::pair().expect("cannot open a pseudo-terminal");
        let name = other_end.name().expect("the pseudo-terminal has no name");
        let kept_open = std::fs::File::options()
            .read(true)
            .write(true)
            .open(&name)
            .expect("cannot open the pseudo-terminal");
        // its lock would keep bacnetio out
        drop(other_end);
        let (reader, writer) = tokio::io::split(device_end);
        let port = Port {
            reader: Mutex::new(reader),
            writer: Mutex::new(writer),
        };
        (port, name, kept_open)
    }

    pub fn open(station: u8) -> (MstpTransport<Port>, String, std::fs::File) {
        let (port, name, kept_open) = open_port();
        let config = MstpConfig {
            this_station: station,
            baud_rate: SPEED,
            ..MstpConfig::default()
        };
        (MstpTransport::new(port, config), name, kept_open)
    }
}

/// The ways a station fails (`--fault`), and what a failing station puts on the line.
#[cfg(unix)]
mod fault {
    use std::time::Duration;

    use bacnet_transport::mstp::SerialPort as _;
    use bacnet_transport::mstp::codec::{DecodeEvent, Frame, FrameType, StreamDecoder};

    use super::pty::Port;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Fault {
        WrongBaud,
        KeepsToken,
        NoAnswer,
    }

    impl Fault {
        pub fn parse(text: &str) -> Self {
            match text {
                "wrong-baud" => Self::WrongBaud,
                "keeps-token" => Self::KeepsToken,
                "no-answer" => Self::NoAnswer,
                _ => panic!("--fault is wrong-baud, keeps-token or no-answer, not {text}"),
            }
        }

        pub fn describe(self) -> &'static str {
            match self {
                Self::WrongBaud => "sends garbage, set to another speed than the trunk",
                Self::KeepsToken => "takes the token and does not pass it on",
                Self::NoAnswer => "answers Poll For Master but never a request",
            }
        }
    }

    /// How often a station at the wrong speed sends a frame.
    const GARBAGE_EVERY: Duration = Duration::from_millis(50);

    fn encode(frame_type: FrameType, destination: u8, source: u8) -> Vec<u8> {
        let mut wire = [0u8; 8];
        let length = Frame::new(frame_type, destination, source, &[])
            .encode_into(&mut wire)
            .expect("a frame without data");
        wire[..length].to_vec()
    }

    /// A frame as a receiver at the other speed sees it: the header's CRC does not hold, so it is
    /// refused and counted as damaged, and the station behind it is never named.
    fn garbage(station: u8) -> Vec<u8> {
        let mut wire = encode(FrameType::TOKEN, 0, station);
        wire[7] ^= 0xFF;
        wire
    }

    /// What a station with `fault` sends on a frame it received; `None` where it says nothing.
    fn answer(fault: Fault, station: u8, received: &Frame) -> Option<Vec<u8>> {
        let header = received.header;
        if header.destination != station {
            return None;
        }
        match (fault, header.frame_type) {
            (Fault::WrongBaud, _) => None,
            (_, FrameType::POLL_FOR_MASTER) => Some(encode(
                FrameType::REPLY_TO_POLL_FOR_MASTER,
                header.source,
                station,
            )),
            // one frame shows the token was taken (else the sender would send it again); then
            // silence: the ring has to make a token anew
            (Fault::KeepsToken, FrameType::TOKEN) => Some(encode(
                FrameType::POLL_FOR_MASTER,
                (station + 1) % 128,
                station,
            )),
            (Fault::NoAnswer, FrameType::TOKEN) => {
                Some(encode(FrameType::TOKEN, header.source, station))
            }
            _ => None,
        }
    }

    /// Runs the failing station on `port` for ever.
    pub async fn run(port: Port, station: u8, fault: Fault) {
        if fault == Fault::WrongBaud {
            loop {
                port.write(&garbage(station)).await.expect("cannot write");
                tokio::time::sleep(GARBAGE_EVERY).await;
            }
        }
        let mut storage = [0u8; 1024];
        let mut decoder = StreamDecoder::new(&mut storage);
        let mut buffer = [0u8; 256];
        loop {
            let count = port.read(&mut buffer).await.expect("cannot read");
            let mut event = decoder.push_slice(&buffer[..count]);
            loop {
                match event {
                    DecodeEvent::NeedMore => break,
                    DecodeEvent::Frame { frame, .. } => {
                        if let Some(wire) = answer(fault, station, &frame) {
                            port.write(&wire).await.expect("cannot write");
                        }
                    }
                    _ => {}
                }
                event = decoder.push_slice(&[]);
            }
        }
    }
}

/// The station address and `--fault`, from the command line.
#[cfg(unix)]
fn arguments() -> (u8, Option<fault::Fault>) {
    let mut arguments = std::env::args().skip(1);
    let mut station = 5;
    let mut fault = None;
    while let Some(argument) = arguments.next() {
        if argument == "--fault" {
            let kind = arguments.next().expect("--fault needs a kind");
            fault = Some(fault::Fault::parse(&kind));
        } else {
            station = argument
                .parse()
                .expect("the station is a number from 0 to 127");
        }
    }
    (station, fault)
}

/// A station that fails, instead of the device: nothing of a device is behind it.
#[cfg(unix)]
async fn run_faulty(station: u8, fault: fault::Fault) {
    let (port, terminal, other_end) = pty::open_port();
    tokio::spawn(pty::keep_openable(other_end));
    println!(
        "Simulated MS/TP station {station} that {}, on {terminal} ({} baud). Ctrl+C to stop.",
        fault.describe(),
        pty::SPEED
    );
    fault::run(port, station, fault).await;
}

#[cfg(unix)]
#[tokio::main]
async fn main() {
    use bacnet_objects::analog::{AnalogInputObject, AnalogOutputObject};
    use bacnet_objects::device_identity::{DeviceIdentity, build_database_with_extra};
    use bacnet_objects::traits::BACnetObject;
    use bacnet_server::server::BACnetServer;
    use bacnet_types::enums::EngineeringUnits;

    let (station, fault) = arguments();
    if let Some(fault) = fault {
        return run_faulty(station, fault).await;
    }
    let instance = 2000 + u32::from(station);
    let name = format!("MSTP-{station:02}");
    let mut temperature =
        AnalogInputObject::new(1, "Room temperature", EngineeringUnits::DEGREES_CELSIUS).unwrap();
    temperature.set_present_value(21.5);
    let mut damper = AnalogOutputObject::new(1, "Damper", EngineeringUnits::PERCENT).unwrap();
    damper.set_relinquish_default(0.0).unwrap();
    let objects: Vec<Box<dyn BACnetObject>> = vec![Box::new(temperature), Box::new(damper)];
    // an MS/TP frame carries at most 480 octets of APDU (Clause 9.3)
    let identity = DeviceIdentity::new(instance, 42)
        .unwrap()
        .with_max_apdu(480)
        .unwrap()
        .with_name(&name);
    let database = build_database_with_extra(&identity, objects).unwrap();
    let (transport, terminal, other_end) = pty::open(station);
    tokio::spawn(pty::keep_openable(other_end));
    let _server = BACnetServer::generic_builder()
        .transport(transport)
        .device(identity)
        .database(database)
        .build()
        .await
        .expect("cannot start the simulated device");
    println!(
        "Simulated MS/TP device {instance} \"{name}\", station {station}, on {terminal} ({} baud). Ctrl+C to stop.",
        pty::SPEED
    );
    std::future::pending::<()>().await;
}

#[cfg(not(unix))]
fn main() {
    eprintln!("simulated_mstp needs a pseudo-terminal: Linux only");
}
