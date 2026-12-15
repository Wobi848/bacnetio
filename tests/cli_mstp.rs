//! `bacnetio scan` and `read` on an MS/TP trunk (`--mstp`), against the simulated device on a
//! pseudo-terminal, and the CSV file that is written whatever becomes of the console.
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

/// The simulated MS/TP device (station 5, device 2005); stopped when dropped.
struct Trunk {
    simulator: Child,
    terminal: String,
}

impl Trunk {
    fn start() -> Self {
        let bacnetio = PathBuf::from(env!("CARGO_BIN_EXE_bacnetio"));
        let simulator = bacnetio.parent().unwrap().join("examples/simulated_mstp");
        let mut simulator = Command::new(simulator)
            .arg("5")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(simulator.stdout.take().unwrap()).lines();
        let printed = lines.next().unwrap().unwrap();
        // "Simulated MS/TP device 2005 "MSTP-05", station 5, on /dev/pts/7 (38400 baud). ..."
        let terminal = printed
            .split(" on ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .unwrap()
            .to_string();
        // the simulator prints no more; the pipe is only for the name
        std::mem::forget(lines);
        Trunk {
            simulator,
            terminal,
        }
    }

    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_bacnetio"))
            .args(arguments)
            .args(["--mstp", &self.terminal, "--wait", "2"])
            .output()
            .unwrap()
    }
}

impl Drop for Trunk {
    fn drop(&mut self) {
        let _ = self.simulator.kill();
        let _ = self.simulator.wait();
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
        .args(["--mstp", &trunk.terminal, "--wait", "2"])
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
