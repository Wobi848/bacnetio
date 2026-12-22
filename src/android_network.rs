//! Android sends from the network it prefers, whatever adapter was chosen: with mobile data on, a
//! plant's Wi-Fi without internet would never see a request. The app writes which of Android's
//! networks each own address belongs to into the file [`FILE_VARIABLE`] names, a line "ADDRESS
//! HANDLE" each (NetworkHandles.kt); the BACnet sockets are put into the network of their adapter.

use std::net::Ipv4Addr;
use std::os::fd::RawFd;
use std::time::Duration;

const FILE_VARIABLE: &str = "BACNETIO_NETWORKS";
const FOLLOW_EVERY: Duration = Duration::from_secs(2);
/// `NETWORK_UNSPECIFIED` of android/multinetwork.h: the network Android prefers.
const PREFERRED: u64 = 0;

#[link(name = "android")]
unsafe extern "C" {
    fn android_setprocnetwork(network: u64) -> libc::c_int;
    fn android_setsocknetwork(network: u64, socket: libc::c_int) -> libc::c_int;
}

/// While it lives, new sockets of the whole program open in the adapter's network.
pub struct InNetwork(u64);

impl InNetwork {
    /// `None` when the app names no network for the address, or Android refuses it, as under a VPN
    /// that lets nothing pass it: the sockets then open in the network Android prefers.
    pub fn of(interface: Ipv4Addr) -> Option<InNetwork> {
        let network = crate::hub_networks::handle_of(&networks(), interface)?;
        // SAFETY: takes a plain number and checks it
        if unsafe { android_setprocnetwork(network) } != 0 {
            let error = std::io::Error::last_os_error();
            crate::messages::notice!("cannot use the network of {interface}: {error}");
            return None;
        }
        Some(InNetwork(network))
    }

    /// Puts the sockets opened meanwhile into the network by hand: where an ARM app is translated
    /// (an x86 Chromebook, the emulator), new sockets do not follow the program's network.
    pub fn take_sockets(&self) {
        move_sockets(self.0);
    }
}

impl Drop for InNetwork {
    fn drop(&mut self) {
        // SAFETY: as above
        unsafe { android_setprocnetwork(PREFERRED) };
    }
}

/// Wi-Fi that was lost and came back is a new network to Android, and a socket of the old one is
/// deaf: puts the open sockets into the new one, so that a recording goes on. `interface` is the
/// address of the open connection's adapter.
pub async fn follow(interface: impl AsyncFn() -> Option<Ipv4Addr>) {
    let mut seen = networks();
    loop {
        tokio::time::sleep(FOLLOW_EVERY).await;
        let now = networks();
        if now == seen {
            continue;
        }
        if let Some(interface) = interface().await
            && let Some(network) = crate::hub_networks::handle_of(&now, interface)
        {
            move_sockets(network);
        }
        seen = now;
    }
}

/// The app's list; empty when bacnetio was not started by it.
pub fn networks() -> String {
    std::env::var_os(FILE_VARIABLE)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default()
}

/// Only BACnet uses UDP here: the web server and the update check are TCP, and names are looked up
/// by Android.
fn move_sockets(network: u64) {
    let Ok(open) = std::fs::read_dir("/proc/self/fd") else {
        return;
    };
    let sockets = open
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<RawFd>().ok())
        .filter(|&file| is_udp(file));
    for socket in sockets {
        if let Err(error) = put_socket_into(network, socket) {
            crate::messages::notice!("cannot follow the adapter into its new network: {error}");
        }
    }
}

/// A file closed meanwhile is an error. On a translated ARM core this acts where
/// `android_setprocnetwork` does not.
pub fn put_socket_into(network: u64, socket: RawFd) -> std::io::Result<()> {
    // SAFETY: takes plain numbers and checks them
    if unsafe { android_setsocknetwork(network, socket) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn is_udp(file: RawFd) -> bool {
    let option = |name: libc::c_int| {
        let mut value: libc::c_int = 0;
        let mut length = size_of::<libc::c_int>() as libc::socklen_t;
        // SAFETY: `value` and `length` live through the call and say their own size
        let result = unsafe {
            libc::getsockopt(
                file,
                libc::SOL_SOCKET,
                name,
                (&raw mut value).cast(),
                &raw mut length,
            )
        };
        (result == 0).then_some(value)
    };
    option(libc::SO_TYPE) == Some(libc::SOCK_DGRAM)
        && option(libc::SO_DOMAIN) == Some(libc::AF_INET)
}
