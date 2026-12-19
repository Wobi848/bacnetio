//! The connection of a command (`scan`, `read`, `write`, `release`) is closed on every way out: on
//! success, on an error and on Ctrl+C. On an MS/TP trunk bacnetio is a station of the token ring
//! while it runs; a process that just ends leaves the ring without a word.

use std::time::Duration;

use bacnetio::connection::Connection;

/// The exit code of a command that Ctrl+C interrupted, as shells give it.
pub const INTERRUPTED_EXIT_CODE: i32 = 130;

/// How long closing may take; a trunk or a socket that does not let go must not hold the command.
const CLOSE_WITHIN: Duration = Duration::from_secs(5);

/// A command that Ctrl+C ended. The text is what the person is told.
#[derive(Debug)]
pub struct Interrupted(pub String);

impl Interrupted {
    pub fn plainly() -> Self {
        Interrupted("Interrupted.".to_string())
    }
}

impl std::fmt::Display for Interrupted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Interrupted {}

/// Connects, runs `work` with the connection and closes it, whatever becomes of the work. Ctrl+C
/// ends the work with [`Interrupted`]; a second Ctrl+C ends the program at once.
pub async fn run<T>(
    connecting: impl Future<Output = anyhow::Result<Connection>>,
    work: impl AsyncFnOnce(&Connection) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    run_until(connecting, work, first_ctrl_c()).await
}

async fn run_until<T>(
    connecting: impl Future<Output = anyhow::Result<Connection>>,
    work: impl AsyncFnOnce(&Connection) -> anyhow::Result<T>,
    stop: impl Future<Output = ()>,
) -> anyhow::Result<T> {
    tokio::pin!(stop);
    let connection = tokio::select! {
        connection = connecting => connection?,
        () = &mut stop => return Err(Interrupted::plainly().into()),
    };
    let outcome = tokio::select! {
        outcome = work(&connection) => outcome,
        () = &mut stop => Err(Interrupted::plainly().into()),
    };
    // the work is gone, so no request of it holds the client any longer
    let closed =
        match tokio::time::timeout(CLOSE_WITHIN, connection.close_when_idle(CLOSE_WITHIN)).await {
            Ok(closed) => closed,
            Err(_) => Err(anyhow::anyhow!("the connection did not close in time")),
        };
    match (outcome, closed) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(error)) => Err(error),
        (Err(error), Ok(())) => Err(error),
        (Err(error), Err(not_closed)) => {
            bacnetio::messages::write_notice(format!("Warning: {not_closed:#}"));
            Err(error)
        }
    }
}

/// Waits for Ctrl+C; from then on a second one ends the program at once, while it closes.
async fn first_ctrl_c() {
    if tokio::signal::ctrl_c().await.is_err() {
        // without a handler Ctrl+C ends the program as it always did
        std::future::pending::<()>().await;
    }
    tokio::spawn(async {
        if tokio::signal::ctrl_c().await.is_ok() {
            std::process::exit(INTERRUPTED_EXIT_CODE);
        }
    });
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};

    use bacnetio::connection::{self, Endpoint};
    use bacnetio::waiting::Timings;

    use super::*;

    async fn connect(port: u16) -> anyhow::Result<Connection> {
        let endpoint = Endpoint {
            interface: Ipv4Addr::LOCALHOST,
            broadcast: Ipv4Addr::LOCALHOST,
            port,
            bbmd: None,
        };
        connection::open(&endpoint, Timings::default()).await
    }

    /// Whether the UDP port is free again, as it is once the connection is closed.
    fn free(port: u16) -> bool {
        UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)).is_ok()
    }

    #[tokio::test]
    async fn the_connection_is_closed_after_the_work() {
        let result = run_until(connect(48_970), async |_| Ok(7), std::future::pending()).await;
        assert_eq!(result.unwrap(), 7);
        assert!(free(48_970));
    }

    #[tokio::test]
    async fn the_connection_is_closed_after_an_error_and_the_error_stays() {
        let result: anyhow::Result<()> = run_until(
            connect(48_971),
            async |_| anyhow::bail!("no such device"),
            std::future::pending(),
        )
        .await;
        assert_eq!(result.unwrap_err().to_string(), "no such device");
        assert!(free(48_971));
    }

    #[tokio::test]
    async fn an_interrupt_ends_the_work_and_closes_the_connection() {
        let (interrupt, interrupted) = tokio::sync::oneshot::channel::<()>();
        let result: anyhow::Result<()> = run_until(
            connect(48_972),
            async |_| {
                // Ctrl+C while the work waits for a device
                interrupt.send(()).unwrap();
                std::future::pending().await
            },
            async {
                let _ = interrupted.await;
            },
        )
        .await;
        assert!(result.unwrap_err().is::<Interrupted>());
        assert!(free(48_972));
    }
}
