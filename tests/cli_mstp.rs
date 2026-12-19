//! `bacnetio scan` and `read` on an MS/TP trunk (`--mstp`), against the simulated device on a
//! pseudo-terminal, and the CSV file that is written whatever becomes of the console.
#![cfg(target_os = "linux")]

mod common;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::pty_trunk::SimulatedTrunk;

/// The simulated MS/TP device (station 5, device 2005).
struct Trunk(SimulatedTrunk);

impl Trunk {
    fn start() -> Self {
        Trunk(SimulatedTrunk::start(&["5"]))
    }

    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_bacnetio"))
            .args(arguments)
            .args(["--mstp", &self.0.terminal, "--wait", "2"])
            .output()
            .unwrap()
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn failure(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Where a test saves its CSV; the file is removed when read.
fn csv_path(test: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "bacnetio-cli-mstp-{}-{test}.csv",
        std::process::id()
    ))
}

fn take_csv(path: &Path) -> String {
    let csv = std::fs::read_to_string(path).unwrap();
    std::fs::remove_file(path).unwrap();
    csv
}

#[test]
fn scan_listens_joins_and_finds_the_device() {
    let trunk = Trunk::start();
    let csv = csv_path("scan");
    let output = trunk.run(&["scan", "--csv", csv.to_str().unwrap()]);
    let text = stdout(&output);
    assert!(output.status.success(), "{text}{}", failure(&output));
    // the pseudo-terminal has no speed: it is heard at the first one tried
    assert!(
        text.contains("Heard the trunk at 38400 baud, stations 5. Joining as station 6."),
        "{text}"
    );
    assert!(text.contains("2005") && text.contains("MSTP-05"), "{text}");
    assert!(take_csv(&csv).contains("2005"));
}

#[test]
fn read_takes_the_speed_and_the_station_as_given() {
    let trunk = Trunk::start();
    let output = trunk.run(&["read", "2005", "--baud", "38400", "--station", "127"]);
    let text = stdout(&output);
    assert!(output.status.success(), "{text}{}", failure(&output));
    assert!(text.contains("Joining as station 127."), "{text}");
    assert!(text.contains("Room temperature"), "{text}");
}

#[test]
fn a_station_that_answered_is_not_taken() {
    let trunk = Trunk::start();
    let output = trunk.run(&["scan", "--station", "5"]);
    assert!(!output.status.success());
    assert!(
        failure(&output).contains("another device uses it"),
        "{}",
        failure(&output)
    );
}

#[test]
fn a_closed_console_costs_neither_the_file_nor_the_exit_code() {
    let trunk = Trunk::start();
    let csv = csv_path("closed");
    let mut command = Command::new(env!("CARGO_BIN_EXE_bacnetio"));
    command
        .args(["read", "2005", "--csv", csv.to_str().unwrap()])
        .args(["--mstp", &trunk.0.terminal, "--wait", "2"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    // the reader is gone before the first line is written
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", failure(&output));
    assert!(take_csv(&csv).contains("Room temperature"));
}

#[test]
fn the_mstp_options_do_not_mix_with_the_ip_ones() {
    for arguments in [
        vec!["scan", "--mstp", "COM7", "--interface", "10.0.0.1"],
        vec!["scan", "--mstp", "COM7", "--no-sweep"],
        vec!["read", "5", "--mstp", "COM7", "--address", "10.0.0.5"],
        vec!["read", "5", "--baud", "38400"],
        vec!["read", "5", "--mstp", "COM7", "--baud", "57600"],
        vec!["read", "5", "--mstp", "COM7", "--station", "128"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_bacnetio"))
            .args(&arguments)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{arguments:?} was not refused");
    }
}

/// Ctrl+C while the command waits: it leaves the ring in words and ends with the exit code of an
/// interrupted command, not with the abrupt end of a process that had no handler.
#[test]
fn ctrl_c_ends_the_command_with_130_after_closing() {
    let trunk = Trunk::start();
    let mut child = Command::new(env!("CARGO_BIN_EXE_bacnetio"))
        .args(["read", "9999", "--mstp", &trunk.0.terminal, "--wait", "30"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    // the trunk is joined once the line says so; the command then looks for device 9999
    loop {
        let line = lines.next().expect("the command ended early").unwrap();
        if line.contains("Joining as station") {
            break;
        }
    }
    // SAFETY: the process id is the child's, which has not been waited for
    unsafe { libc::kill(child.id() as i32, libc::SIGINT) };
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{}", failure(&output));
    assert!(
        failure(&output).contains("Interrupted"),
        "{}",
        failure(&output)
    );
}
