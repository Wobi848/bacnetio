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
