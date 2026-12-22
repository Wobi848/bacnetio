//! Added to bacnet-transport 0.15.0 by android/build-core.sh (see android/bacnet-transport-dial/dial.patch).
//!
//! Lets the program say in which network one SC dial looks up the hub's name and opens its TCP
//! sockets: Android sends everything over the network it prefers, and a hub in the plant's own
//! Wi-Fi without internet is not reached that way. The dial runs `scope`; `tcp_connect` asks
//! [`lookup`] and [`connect`], which go on as before where no dial is given. TLS, the check of the
//! hub's name and the WebSocket come after the socket and are not touched.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use tokio::net::TcpStream;

/// How the dial of one connection finds and reaches its hub.
pub trait Dial: Send + Sync {
    /// The addresses of "host:port" (an IPv6 literal in brackets).
    fn lookup<'a>(&'a self, host_port: &'a str) -> BoxFuture<'a, io::Result<Vec<SocketAddr>>>;
    /// A connected socket to `address`.
    fn connect(&self, address: SocketAddr) -> BoxFuture<'static, io::Result<TcpStream>>;
}

tokio::task_local! {
    static DIAL: Arc<dyn Dial>;
}

/// Runs `future` with `dial` as the way its connections are opened; it holds for this future only,
/// so two dials at once do not mix.
pub async fn scope<F: Future>(dial: Arc<dyn Dial>, future: F) -> F::Output {
    DIAL.scope(dial, future).await
}

fn current() -> Option<Arc<dyn Dial>> {
    DIAL.try_with(Arc::clone).ok()
}

pub(crate) async fn lookup(host_port: &str) -> io::Result<Vec<SocketAddr>> {
    match current() {
        Some(dial) => dial.lookup(host_port).await,
        None => Ok(tokio::net::lookup_host(host_port).await?.collect()),
    }
}

pub(crate) async fn connect(address: SocketAddr) -> io::Result<TcpStream> {
    match current() {
        Some(dial) => dial.connect(address).await,
        None => TcpStream::connect(address).await,
    }
}
