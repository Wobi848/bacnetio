//! The dial of a BACnet/SC hub in one of Android's networks (docs/concept-sc.md), for a hub in the
//! plant's own Wi-Fi that the preferred network does not reach. The name is looked up in that
//! network and the socket is put into it before it connects, both for this dial only: nothing
//! here uses `android_setprocnetwork`, so two dials at once, or a BACnet/IP socket opened
//! meanwhile, do not mix. The crate's TLS, name check and WebSocket come after the socket, as
//! for any dial (android/bacnet-transport-dial/).

use std::ffi::CString;
use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::os::fd::AsRawFd;
use std::pin::Pin;
use std::sync::Arc;

use bacnet_transport::network_dial::{Dial, scope};
use tokio::net::{TcpSocket, TcpStream};

use crate::android_network::put_socket_into;
use crate::hub_networks::split_host_port;

#[link(name = "android")]
unsafe extern "C" {
    /// Android 10 (API 29), the app's lowest.
    fn android_getaddrinfofornetwork(
        network: u64,
        node: *const libc::c_char,
        service: *const libc::c_char,
        hints: *const libc::addrinfo,
        result: *mut *mut libc::addrinfo,
    ) -> libc::c_int;
}

/// Runs `dial`, the connection to a hub, with its name looked up and its sockets opened in the
/// network `network`.
pub async fn in_network<F: Future>(network: u64, dial: F) -> F::Output {
    scope(Arc::new(InNetwork(network)), dial).await
}

struct InNetwork(u64);

impl Dial for InNetwork {
    fn lookup<'a>(
        &'a self,
        host_port: &'a str,
    ) -> Pin<Box<dyn Future<Output = io::Result<Vec<SocketAddr>>> + Send + 'a>> {
        let (network, host_port) = (self.0, host_port.to_string());
        Box::pin(async move {
            // getaddrinfo blocks
            tokio::task::spawn_blocking(move || lookup_in(network, &host_port))
                .await
                .map_err(io::Error::other)?
        })
    }

    fn connect(
        &self,
        address: SocketAddr,
    ) -> Pin<Box<dyn Future<Output = io::Result<TcpStream>> + Send + 'static>> {
        let network = self.0;
        Box::pin(async move {
            let socket = if address.is_ipv4() {
                TcpSocket::new_v4()?
            } else {
                TcpSocket::new_v6()?
            };
            put_socket_into(network, socket.as_raw_fd())?;
            socket.connect(address).await
        })
    }
}

fn lookup_in(network: u64, host_port: &str) -> io::Result<Vec<SocketAddr>> {
    let (host, port) = split_host_port(host_port).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{host_port} is no host:port"),
        )
    })?;
    if let Ok(literal) = host.parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(literal, port)]);
    }
    let invalid = |_| io::Error::new(io::ErrorKind::InvalidInput, "a name with a zero byte");
    let node = CString::new(host).map_err(invalid)?;
    let service = CString::new(port.to_string()).map_err(invalid)?;
    // SAFETY: an all-zero addrinfo is the empty set of hints
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    hints.ai_family = libc::AF_UNSPEC;
    hints.ai_socktype = libc::SOCK_STREAM;
    let mut found: *mut libc::addrinfo = std::ptr::null_mut();
    // SAFETY: the strings and hints live through the call, `found` is filled or left null
    let code = unsafe {
        android_getaddrinfofornetwork(network, node.as_ptr(), service.as_ptr(), &hints, &mut found)
    };
    if code != 0 {
        return Err(io::Error::other(format!(
            "the name {host} is not known in this network (resolver code {code})"
        )));
    }
    let mut addresses = Vec::new();
    let mut entry = found;
    // SAFETY: the list is the resolver's, ends with null and is freed once after the walk
    unsafe {
        while let Some(info) = entry.as_ref() {
            addresses.extend(socket_address(info, port));
            entry = info.ai_next;
        }
        libc::freeaddrinfo(found);
    }
    Ok(addresses)
}

/// # Safety
/// `info.ai_addr` points to a socket address of the family `info.ai_family` says.
unsafe fn socket_address(info: &libc::addrinfo, port: u16) -> Option<SocketAddr> {
    // SAFETY: as the caller promises
    unsafe {
        match info.ai_family {
            libc::AF_INET => {
                let address = &*info.ai_addr.cast::<libc::sockaddr_in>();
                let ip = Ipv4Addr::from(u32::from_be(address.sin_addr.s_addr));
                Some(SocketAddr::new(ip.into(), port))
            }
            libc::AF_INET6 => {
                let address = &*info.ai_addr.cast::<libc::sockaddr_in6>();
                Some(SocketAddr::new(
                    Ipv6Addr::from(address.sin6_addr.s6_addr).into(),
                    port,
                ))
            }
            _ => None,
        }
    }
}
