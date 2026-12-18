//! The console output of the commands. A program that closes the pipe (`bacnetio read 19 | head`)
//! ends the output, not the command: what the command does besides printing, such as saving a CSV
//! file, goes on.

use std::fmt::Display;
use std::io::{self, Write};

/// Prints `text` and a line break. A closed pipe is the end of the output and says nothing.
pub fn line(text: impl Display) {
    line_to(&mut io::stdout().lock(), text);
}

/// `println!` that ends quietly on a closed pipe.
macro_rules! say {
    () => {
        $crate::console::line("")
    };
    ($($arg:tt)*) => {
        $crate::console::line(format_args!($($arg)*))
    };
}
pub(crate) use say;

/// Windows: the program has no console of its own, so a command typed in a terminal attaches to
/// that terminal's console to print there. Handles that are valid already (a pipe, a file, the pipes
/// of an AI program) are left alone, so redirects work as before; invalid ones are set to the
/// console. A start from Explorer has no parent console and prints nowhere.
#[cfg(windows)]
pub fn attach_parent() {
    use std::fs::OpenOptions;
    use std::os::windows::io::IntoRawHandle;

    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE,
        STD_OUTPUT_HANDLE, SetStdHandle,
    };

    // SAFETY: takes a number only; fails when the parent has no console
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }
    for (which, file, reads) in [
        (STD_INPUT_HANDLE, "CONIN$", true),
        (STD_OUTPUT_HANDLE, "CONOUT$", false),
        (STD_ERROR_HANDLE, "CONOUT$", false),
    ] {
        // SAFETY: takes a number only
        let handle = unsafe { GetStdHandle(which) };
        if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
            continue;
        }
        // without the console there is nobody to tell that it cannot be opened
        if let Ok(console) = OpenOptions::new().read(reads).write(!reads).open(file) {
            // SAFETY: the handle is a valid one, kept open for the rest of the process
            unsafe { SetStdHandle(which, console.into_raw_handle()) };
        }
    }
}

#[cfg(not(windows))]
pub fn attach_parent() {}

fn line_to(out: &mut impl Write, text: impl Display) {
    if let Err(error) = writeln!(out, "{text}")
        && error.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("cannot write to the console: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ClosedPipe;

    impl Write for ClosedPipe {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }

    #[test]
    fn a_closed_pipe_ends_the_output_without_a_panic() {
        line_to(&mut ClosedPipe, "text");
    }

    #[test]
    fn a_line_ends_with_a_line_break() {
        let mut out = Vec::new();
        line_to(&mut out, "one");
        assert_eq!(out, b"one\n");
    }
}
