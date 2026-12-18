//! The simulated MS/TP station of `examples/simulated_mstp` on a pseudo-terminal, started as the
//! program it is. Linux only: the callers are.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// A simulated station on a trunk of its own; stopped when dropped.
pub struct SimulatedTrunk {
    simulator: Child,
    /// The pseudo-terminal bacnetio opens as a serial port.
    pub terminal: String,
}

impl SimulatedTrunk {
    /// Starts `simulated_mstp` with `arguments` (a station, `--fault KIND`).
    pub fn start(arguments: &[&str]) -> Self {
        let bacnetio = PathBuf::from(env!("CARGO_BIN_EXE_bacnetio"));
        let simulator = bacnetio.parent().unwrap().join("examples/simulated_mstp");
        let mut simulator = Command::new(simulator)
            .args(arguments)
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
        Self {
            simulator,
            terminal,
        }
    }
}

impl Drop for SimulatedTrunk {
    fn drop(&mut self) {
        let _ = self.simulator.kill();
        let _ = self.simulator.wait();
    }
}
