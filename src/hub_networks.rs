//! Which networks a connection to a BACnet/SC hub tries, and in which order (docs/concept-sc.md).
//! Android sends over the network it prefers, so a hub in the plant's own Wi-Fi without internet is
//! not found that way: after the preferred network fails at the TCP stage or by time, the dial goes
//! on in each other network the app names (android_network.rs). Off Android the app names none, and
//! the preferred network is the only way. The plain choices live here, so that they are tested
//! without a phone.

use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::time::Duration;

/// What a dial says when no name can be looked up (the crate's wording, `ScDialStage::HostLookup`).
pub const LOOKUP_FAILURE: &str = "host-lookup failure";
/// What a dial says when no socket can be opened to any address of the hub.
pub const TCP_FAILURE: &str = "tcp-dial failure";

/// A way to the hub: over the network Android prefers, or in the network of one own address. The
/// address is what is remembered, not the network's handle: after Wi-Fi was lost and came back,
/// the same address has a new handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Preferred,
    Address(Ipv4Addr),
}

/// One try: the way, and the network handle it has now (none for the preferred network).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    pub way: Way,
    pub handle: Option<u64>,
}

/// The way that reached the hub last, for the next dial and every reconnect.
#[derive(Default)]
pub struct Remembered(Mutex<Option<Way>>);

impl Remembered {
    pub fn get(&self) -> Option<Way> {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn set(&self, way: Way) {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(way);
    }
}

/// The app's list of own addresses and the handle of the network each belongs to, a line "ADDRESS
/// HANDLE" each (NetworkHandles.kt); a line that is none of this is skipped.
pub fn parse_networks(text: &str) -> Vec<(Ipv4Addr, u64)> {
    text.lines()
        .filter_map(|line| {
            let (address, handle) = line.split_once(' ')?;
            Some((address.parse().ok()?, handle.parse().ok()?))
        })
        .collect()
}

/// The handle of the network `address` is in; the first line wins.
pub fn handle_of(networks: &str, address: Ipv4Addr) -> Option<u64> {
    parse_networks(networks)
        .into_iter()
        .find_map(|(own, handle)| (own == address).then_some(handle))
}

/// The networks in the app's list now, read anew for every dial: Wi-Fi that came back has a new
/// handle. Empty off Android.
#[cfg(target_os = "android")]
pub fn own_networks() -> Vec<(Ipv4Addr, u64)> {
    parse_networks(&crate::android_network::networks())
}

#[cfg(not(target_os = "android"))]
pub fn own_networks() -> Vec<(Ipv4Addr, u64)> {
    Vec::new()
}

/// The tries in order: the way that worked last (if it is still there), the preferred network, then
/// each other network of the list. Addresses in one network count once.
pub fn order(last: Option<Way>, own: &[(Ipv4Addr, u64)]) -> Vec<Attempt> {
    let mut attempts = vec![Attempt {
        way: Way::Preferred,
        handle: None,
    }];
    attempts.extend(own.iter().map(|&(address, handle)| Attempt {
        way: Way::Address(address),
        handle: Some(handle),
    }));
    if let Some(index) = attempts
        .iter()
        .position(|attempt| Some(attempt.way) == last)
    {
        attempts[..=index].rotate_right(1);
    }
    let mut seen = Vec::new();
    attempts.retain(|attempt| match attempt.handle {
        Some(handle) if seen.contains(&handle) => false,
        Some(handle) => {
            seen.push(handle);
            true
        }
        None => true,
    });
    attempts
}

/// How long the next try may take: an equal part of what is left for it and those after it, so
/// that all tries together fit in the time one dial has, and the last one gets what remains.
pub fn share(remaining: Duration, tries_left: usize) -> Duration {
    remaining / u32::try_from(tries_left.max(1)).unwrap_or(u32::MAX)
}

/// Whether a failed try says nothing about the hub, only that it was not reached in this network
/// (no name, no socket), so that the next network is worth a try. A refusal after the socket was
/// open (TLS, the certificate, the hub's answer) is the hub's, and the same in every network.
pub fn leads_on(failure: &str) -> bool {
    failure.contains(LOOKUP_FAILURE) || failure.contains(TCP_FAILURE)
}

/// Splits "host:port" (an IPv6 literal in brackets) the way the crate's dial hands it over.
#[cfg(any(target_os = "android", test))]
pub fn split_host_port(host_port: &str) -> Option<(&str, u16)> {
    let (host, port) = host_port.rsplit_once(':')?;
    let host = host
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(host);
    Some((host, port.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(last: u8) -> Ipv4Addr {
        Ipv4Addr::new(192, 168, 1, last)
    }

    fn ways(attempts: &[Attempt]) -> Vec<Way> {
        attempts.iter().map(|attempt| attempt.way).collect()
    }

    #[test]
    fn the_preferred_network_comes_first_then_the_others_in_the_apps_order() {
        let own = [(address(5), 100), (address(6), 200)];
        assert_eq!(
            ways(&order(None, &own)),
            [
                Way::Preferred,
                Way::Address(address(5)),
                Way::Address(address(6))
            ]
        );
    }

    #[test]
    fn without_networks_of_the_app_only_the_preferred_one_is_tried() {
        assert_eq!(
            order(None, &[]),
            [Attempt {
                way: Way::Preferred,
                handle: None
            }]
        );
    }

    #[test]
    fn the_way_that_worked_comes_first_and_the_rest_keeps_its_order() {
        let own = [(address(5), 100), (address(6), 200)];
        assert_eq!(
            ways(&order(Some(Way::Address(address(6))), &own)),
            [
                Way::Address(address(6)),
                Way::Preferred,
                Way::Address(address(5))
            ]
        );
        assert_eq!(
            ways(&order(Some(Way::Preferred), &own)),
            [
                Way::Preferred,
                Way::Address(address(5)),
                Way::Address(address(6))
            ]
        );
    }

    #[test]
    fn a_way_that_is_gone_is_not_tried() {
        let own = [(address(5), 100)];
        assert_eq!(
            ways(&order(Some(Way::Address(address(9))), &own)),
            [Way::Preferred, Way::Address(address(5))]
        );
    }

    #[test]
    fn the_handle_comes_from_the_list_by_address_every_time() {
        let before = [(address(5), 100)];
        let after = [(address(5), 345)];
        let last = Some(Way::Address(address(5)));
        assert_eq!(order(last, &before)[0].handle, Some(100));
        assert_eq!(order(last, &after)[0].handle, Some(345));
    }

    #[test]
    fn two_addresses_in_one_network_make_one_try() {
        let own = [(address(5), 100), (address(6), 100)];
        assert_eq!(
            ways(&order(None, &own)),
            [Way::Preferred, Way::Address(address(5))]
        );
        assert_eq!(
            ways(&order(Some(Way::Address(address(6))), &own)),
            [Way::Address(address(6)), Way::Preferred]
        );
    }

    #[test]
    fn the_list_is_read_by_line_and_a_bad_line_is_skipped() {
        let text = "192.168.1.5 100\nnot an address 7\n10.0.0.2 x\n10.0.0.2 300\n\n";
        assert_eq!(
            parse_networks(text),
            [(address(5), 100), (Ipv4Addr::new(10, 0, 0, 2), 300)]
        );
        assert_eq!(handle_of(text, address(5)), Some(100));
        assert_eq!(handle_of(text, address(7)), None);
        assert_eq!(handle_of("", address(5)), None);
    }

    #[test]
    fn the_time_is_shared_so_that_all_tries_fit_and_the_last_gets_the_rest() {
        let whole = Duration::from_secs(10);
        assert_eq!(share(whole, 1), whole);
        assert_eq!(share(whole, 2), Duration::from_secs(5));
        let after_a_quick_failure = Duration::from_secs(9);
        assert_eq!(share(after_a_quick_failure, 2), Duration::from_millis(4500));
        assert_eq!(share(whole, 0), whole);
    }

    #[test]
    fn only_a_failure_before_the_socket_leads_on() {
        assert!(leads_on(
            "tcp-dial failure: WebSocket TCP dial to hub:443 failed: refused"
        ));
        assert!(leads_on(
            "host-lookup failure: WebSocket host lookup failed"
        ));
        assert!(!leads_on("invalid peer certificate: UnknownIssuer"));
        assert!(!leads_on("received fatal alert: BadCertificate"));
        assert!(!leads_on("certificate not valid for name \"hub\""));
    }

    #[test]
    fn host_and_port_are_split_with_brackets_taken_off() {
        assert_eq!(
            split_host_port("hub.plant.example:443"),
            Some(("hub.plant.example", 443))
        );
        assert_eq!(split_host_port("[fe80::1]:443"), Some(("fe80::1", 443)));
        assert_eq!(split_host_port("hub.plant.example"), None);
        assert_eq!(split_host_port("hub:port"), None);
    }

    #[test]
    fn what_worked_is_remembered() {
        let remembered = Remembered::default();
        assert_eq!(remembered.get(), None);
        remembered.set(Way::Address(address(5)));
        assert_eq!(remembered.get(), Some(Way::Address(address(5))));
    }
}
