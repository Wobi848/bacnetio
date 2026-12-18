//! The filter of the device list (docs/concept-device-list.md): one implementation for the page,
//! the web API and the MCP tool. It works on devices as `GET /api/scan` answers them, knows no HTTP
//! and sends nothing to the plant.

use std::collections::HashSet;
use std::net::Ipv4Addr;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::interfaces::Subnet;
use crate::scan::{MAX_INSTANCE, parse_networks};

/// What the filter is asked, as the texts of the query string; empty or missing means no filter.
#[derive(Deserialize, Default, Clone, Debug)]
pub struct FilterQuery {
    /// Words that must all be in name, vendor, model, device ID or address.
    pub text: Option<String>,
    /// `42,170-175`, and `local` for the devices that are not routed.
    pub network: Option<String>,
    /// Addresses of routers; the devices behind them match.
    pub router: Option<String>,
    /// Part of vendor or model.
    pub vendor: Option<String>,
    /// One address, `a-b` or `a.b.c.d/n`.
    pub address: Option<String>,
    pub id_from: Option<String>,
    pub id_to: Option<String>,
    /// `answers`, `silent`, `read`, `not_read`, `alarm`.
    pub state: Option<String>,
    /// `found`, `new`.
    pub search: Option<String>,
}

enum Networks {
    Any,
    Some { local: bool, numbers: Vec<u16> },
}

enum Addresses {
    Any,
    Between(Ipv4Addr, Ipv4Addr),
}

#[derive(Default, Clone, Copy, PartialEq)]
struct Pair {
    first: bool,
    second: bool,
}

impl Pair {
    /// Both ticked cancel out, as does neither.
    fn limits(self) -> Option<bool> {
        (self.first != self.second).then_some(self.first)
    }
}

/// A checked filter.
pub struct DeviceFilter {
    words: Vec<String>,
    networks: Networks,
    routers: Vec<String>,
    vendor: String,
    addresses: Addresses,
    id_from: u32,
    id_to: u32,
    answers: Pair,
    read: Pair,
    alarm: bool,
    found: Pair,
    searches: Vec<String>,
}

/// What the filter needs to know besides the devices: the last search and the points read.
#[derive(Default)]
pub struct Knowledge {
    pub found: HashSet<u32>,
    pub new: HashSet<u32>,
    /// Devices with a point read that is in alarm or in fault.
    pub alarming: HashSet<u32>,
    /// Devices of which points have been read at all.
    pub with_points: HashSet<u32>,
}

impl Knowledge {
    /// The IDs of the last search as `GET /api/scan` has them.
    pub fn of_last_search(last_search: &Value) -> (HashSet<u32>, HashSet<u32>) {
        let ids = |name: &str| {
            last_search[name]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|id| u32::try_from(id.as_u64()?).ok())
                .collect()
        };
        (ids("found"), ids("new"))
    }
}

fn words(text: &Option<String>) -> Vec<String> {
    text.as_deref()
        .unwrap_or_default()
        .split(',')
        .map(|word| word.trim().to_lowercase())
        .filter(|word| !word.is_empty())
        .collect()
}

fn ticks<'a>(
    text: &Option<String>,
    allowed: &[&'a str],
    what: &str,
) -> Result<Vec<&'a str>, String> {
    words(text)
        .iter()
        .map(|word| {
            allowed
                .iter()
                .copied()
                .find(|known| known == word)
                .ok_or_else(|| format!("{word} is no {what}: {}", allowed.join(", ")))
        })
        .collect()
}

fn device_id(text: &Option<String>) -> Result<Option<u32>, String> {
    let Some(text) = text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    else {
        return Ok(None);
    };
    text.parse::<u32>()
        .ok()
        .filter(|id| *id <= MAX_INSTANCE)
        .map(Some)
        .ok_or_else(|| format!("{text} is no device ID: 0 to {MAX_INSTANCE}"))
}

fn networks(text: &Option<String>) -> Result<Networks, String> {
    let parts = words(text);
    if parts.is_empty() {
        return Ok(Networks::Any);
    }
    let local = parts.iter().any(|part| part == "local");
    let numbers = parts
        .iter()
        .filter(|part| *part != "local")
        .map(|part| parse_networks(part))
        .collect::<Result<Vec<_>, _>>()?
        .concat();
    Ok(Networks::Some { local, numbers })
}

fn ipv4(text: &str) -> Result<Ipv4Addr, String> {
    text.trim()
        .parse()
        .map_err(|_| format!("{} is no IP address", text.trim()))
}

/// One address, a range `a-b` or a subnet `a.b.c.d/n`.
fn addresses(text: &Option<String>) -> Result<Addresses, String> {
    let Some(text) = text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    else {
        return Ok(Addresses::Any);
    };
    if text.contains('/') {
        let subnet = Subnet::parse(text)?;
        let mask = u32::MAX
            .checked_shl(32 - u32::from(subnet.prefix_len))
            .unwrap_or(0);
        let first = u32::from(subnet.address) & mask;
        return Ok(Addresses::Between(
            Ipv4Addr::from(first),
            Ipv4Addr::from(first | !mask),
        ));
    }
    let (from, to) = text.split_once('-').unwrap_or((text, text));
    let (from, to) = (ipv4(from)?, ipv4(to)?);
    if from > to {
        return Err(format!(
            "{text} is no range: the first address is the lower"
        ));
    }
    Ok(Addresses::Between(from, to))
}

impl DeviceFilter {
    /// The filter asked for, checked: a value that cannot be read is refused with the value in
    /// words.
    pub fn parse(query: &FilterQuery) -> Result<DeviceFilter, String> {
        let states = ticks(
            &query.state,
            &["answers", "silent", "read", "not_read", "alarm"],
            "state",
        )?;
        let has = |name| states.contains(&name);
        let searches = ticks(&query.search, &["found", "new"], "last search")?;
        let (id_from, id_to) = (device_id(&query.id_from)?, device_id(&query.id_to)?);
        let (id_from, id_to) = (id_from.unwrap_or(0), id_to.unwrap_or(MAX_INSTANCE));
        if id_from > id_to {
            return Err(format!(
                "the device IDs from {id_from} to {id_to} are no range: the first is the lower"
            ));
        }
        Ok(DeviceFilter {
            words: query
                .text
                .as_deref()
                .unwrap_or_default()
                .to_lowercase()
                .split_whitespace()
                .map(str::to_string)
                .collect(),
            networks: networks(&query.network)?,
            routers: words(&query.router),
            vendor: query
                .vendor
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_lowercase(),
            addresses: addresses(&query.address)?,
            id_from,
            id_to,
            answers: Pair {
                first: has("answers"),
                second: has("silent"),
            },
            read: Pair {
                first: has("read"),
                second: has("not_read"),
            },
            alarm: has("alarm"),
            found: Pair {
                first: searches.contains(&"found"),
                second: searches.contains(&"new"),
            },
            searches: searches.iter().map(|word| (*word).to_string()).collect(),
        })
    }

    /// Whether the filter asks for the alarm state, which only devices with points read can meet.
    pub fn asks_alarm(&self) -> bool {
        self.alarm
    }

    /// Whether the device passes. Different filters are *and*, ticks of one filter are *or*.
    pub fn matches(&self, device: &Value, known: &Knowledge) -> bool {
        let Some(id) = device["instance"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
        else {
            return false;
        };
        self.matches_text(device)
            && self.matches_place(device)
            && (self.id_from..=self.id_to).contains(&id)
            && self.matches_state(device, id, known)
            && self.matches_search(id, known)
    }

    fn matches_text(&self, device: &Value) -> bool {
        let field = |name: &str| match &device[name] {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        };
        let maker = format!("{} {}", field("vendor"), field("model")).to_lowercase();
        if !self.vendor.is_empty() && !maker.contains(&self.vendor) {
            return false;
        }
        let text = [
            field("name"),
            field("vendor"),
            field("model"),
            field("instance"),
            field("address"),
            field("station"),
        ]
        .join(" ")
        .to_lowercase();
        self.words.iter().all(|word| text.contains(word))
    }

    fn matches_place(&self, device: &Value) -> bool {
        let network = device["network"].as_u64();
        let address = device["address"].as_str().unwrap_or_default();
        let network_fits = match &self.networks {
            Networks::Any => true,
            Networks::Some { local, numbers } => match network {
                None => *local,
                Some(number) => numbers.iter().any(|wanted| u64::from(*wanted) == number),
            },
        };
        let router_fits = self.routers.is_empty()
            || (network.is_some()
                && self
                    .routers
                    .iter()
                    .any(|router| router == &address.to_lowercase()));
        let address_fits = match self.addresses {
            Addresses::Any => true,
            Addresses::Between(from, to) => ip_of(address).is_some_and(|ip| from <= ip && ip <= to),
        };
        network_fits && router_fits && address_fits
    }

    fn matches_state(&self, device: &Value, id: u32, known: &Knowledge) -> bool {
        let objects = &device["objects"];
        let silent = (device["found_by"] == "who_is" && objects["silent"] == true)
            || (device["error"].is_string()
                && device["name"].is_null()
                && device["vendor"].is_null()
                && device["model"].is_null());
        let read = objects["done"] == true;
        self.answers
            .limits()
            .is_none_or(|answers| answers != silent)
            && self.read.limits().is_none_or(|wanted| wanted == read)
            && (!self.alarm || known.alarming.contains(&id))
    }

    fn matches_search(&self, id: u32, known: &Knowledge) -> bool {
        if self.searches.is_empty() {
            return true;
        }
        let found = known.found.contains(&id);
        let new = known.new.contains(&id);
        match self.found.limits() {
            // found alone, or new alone
            Some(true) => found,
            Some(false) => new,
            None => found || new,
        }
    }
}

/// The IPv4 address of an address text such as `10.0.0.5` or `10.0.0.5:47809`.
fn ip_of(address: &str) -> Option<Ipv4Addr> {
    address.split(':').next()?.parse().ok()
}

/// The devices of `scan` that pass, each with `found` and `new` where the last search says so, and
/// how many devices the site has.
pub fn apply(filter: &DeviceFilter, scan: &Value, alarms: &Value) -> Value {
    let all = scan["devices"].as_array().cloned().unwrap_or_default();
    let (found, new) = Knowledge::of_last_search(&scan["last_search"]);
    let (alarming, with_points) = points_known(alarms);
    let known = Knowledge {
        found,
        new,
        alarming,
        with_points,
    };
    let mut answer = json!({ "total": all.len() });
    if filter.asks_alarm() {
        let unread = all
            .iter()
            .filter(|device| {
                device["instance"]
                    .as_u64()
                    .and_then(|id| u32::try_from(id).ok())
                    .is_none_or(|id| !known.with_points.contains(&id))
            })
            .count();
        answer["without_points"] = unread.into();
    }
    let shown: Vec<Value> = all
        .into_iter()
        .filter(|device| filter.matches(device, &known))
        .map(|mut device| {
            let id = device["instance"]
                .as_u64()
                .and_then(|id| u32::try_from(id).ok());
            if id.is_some_and(|id| known.found.contains(&id)) {
                device["found"] = true.into();
            }
            if id.is_some_and(|id| known.new.contains(&id)) {
                device["new"] = true.into();
            }
            device
        })
        .collect();
    answer["devices"] = shown.into();
    answer
}

/// The devices with an alarming point and those with points read, from `GET /api/site/points`.
fn points_known(points: &Value) -> (HashSet<u32>, HashSet<u32>) {
    let mut alarming = HashSet::new();
    let mut with_points = HashSet::new();
    for (device, entry) in points.as_object().into_iter().flatten() {
        let Ok(device) = device.parse::<u32>() else {
            continue;
        };
        with_points.insert(device);
        let flagged = entry["points"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|point| {
                let status = point["status"].as_str().unwrap_or_default();
                status.contains("alarm") || status.contains("fault")
            });
        if flagged {
            alarming.insert(device);
        }
    }
    (alarming, with_points)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(text: &str) -> FilterQuery {
        serde_urlencoded_like(text)
    }

    /// `name=value&name=value` as a query, without a dependency for a test.
    fn serde_urlencoded_like(text: &str) -> FilterQuery {
        let map: serde_json::Map<String, Value> = text
            .split('&')
            .filter(|pair| !pair.is_empty())
            .filter_map(|pair| pair.split_once('='))
            .map(|(name, value)| (name.to_string(), Value::String(value.to_string())))
            .collect();
        serde_json::from_value(Value::Object(map)).unwrap()
    }

    fn scan() -> Value {
        json!({
            "devices": [
                { "instance": 1, "address": "10.0.0.5", "name": "Plant", "vendor": "Acme", "model": "X1",
                  "found_by": "who_is", "objects": { "done": true, "silent": false } },
                { "instance": 4201, "address": "10.0.0.9", "network": 42, "mac": "0C", "station": "MAC 12",
                  "name": "AHU-01", "vendor": "Beta", "model": "PXC", "found_by": "who_is",
                  "objects": { "done": false, "silent": true } },
                { "instance": 4202, "address": "10.0.0.9", "network": 42, "mac": "0D", "station": "MAC 13",
                  "name": "AHU-02", "vendor": "Beta", "model": "PXC", "found_by": "who_is",
                  "objects": { "done": true, "silent": false } },
                { "instance": 17000, "address": "10.0.1.20", "network": 170, "station": "MAC 1",
                  "error": "no answer", "found_by": "who_is", "objects": { "done": false, "silent": false } },
            ],
            "last_search": { "found": [4201, 4202], "new": [4201] },
        })
    }

    fn points() -> Value {
        json!({
            "1": { "points": [{ "status": "" }, { "status": "fault, overridden" }] },
            "4202": { "points": [{ "status": "overridden" }] },
        })
    }

    fn shown(text: &str) -> Vec<u64> {
        let filter = DeviceFilter::parse(&query(text)).unwrap();
        apply(&filter, &scan(), &points())["devices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|device| device["instance"].as_u64().unwrap())
            .collect()
    }

    #[test]
    fn no_filter_shows_every_device() {
        assert_eq!(shown(""), [1, 4201, 4202, 17000]);
    }

    #[test]
    fn the_text_needs_every_word_in_name_vendor_model_id_or_address() {
        assert_eq!(shown("text=ahu pxc"), [4201, 4202]);
        assert_eq!(shown("text=beta 02"), [4202]);
        assert_eq!(shown("text=10.0.0.5"), [1]);
        // the station of a routed device is searched, its network number is not
        assert_eq!(shown("text=MAC 13"), [4202]);
        assert_eq!(shown("text=170"), [17000]);
    }

    #[test]
    fn networks_and_routers_divide_the_routed_devices() {
        assert_eq!(shown("network=42"), [4201, 4202]);
        assert_eq!(shown("network=42,170-175"), [4201, 4202, 17000]);
        assert_eq!(shown("network=local"), [1]);
        assert_eq!(shown("network=local,170"), [1, 17000]);
        assert_eq!(shown("router=10.0.1.20"), [17000]);
        // a device that is not routed has no router
        assert_eq!(shown("router=10.0.0.5"), Vec::<u64>::new());
    }

    #[test]
    fn vendor_address_and_id_range() {
        assert_eq!(shown("vendor=PXC"), [4201, 4202]);
        assert_eq!(shown("address=10.0.0.5"), [1]);
        assert_eq!(shown("address=10.0.0.6-10.0.0.9"), [4201, 4202]);
        assert_eq!(shown("address=10.0.0.0/24"), [1, 4201, 4202]);
        assert_eq!(shown("id_from=4201"), [4201, 4202, 17000]);
        assert_eq!(shown("id_from=4201&id_to=4201"), [4201]);
        assert_eq!(shown("id_to=4201"), [1, 4201]);
    }

    #[test]
    fn state_ticks_are_or_within_a_pair_and_and_between() {
        assert_eq!(shown("state=silent"), [4201, 17000]);
        assert_eq!(shown("state=answers"), [1, 4202]);
        assert_eq!(shown("state=answers,silent"), [1, 4201, 4202, 17000]);
        assert_eq!(shown("state=read"), [1, 4202]);
        assert_eq!(shown("state=not_read"), [4201, 17000]);
        assert_eq!(shown("state=read,not_read"), [1, 4201, 4202, 17000]);
        assert_eq!(shown("state=read&network=42"), [4202]);
        assert_eq!(shown("state=silent,not_read"), [4201, 17000]);
        assert_eq!(shown("state=silent,read"), Vec::<u64>::new());
    }

    #[test]
    fn alarm_needs_points_read_and_says_how_many_have_none() {
        assert_eq!(shown("state=alarm"), [1]);
        let filter = DeviceFilter::parse(&query("state=alarm")).unwrap();
        assert_eq!(apply(&filter, &scan(), &points())["without_points"], 2);
        let none = DeviceFilter::parse(&query("")).unwrap();
        assert!(
            apply(&none, &scan(), &points())
                .get("without_points")
                .is_none()
        );
    }

    #[test]
    fn the_last_search_has_found_and_new() {
        assert_eq!(shown("search=found"), [4201, 4202]);
        assert_eq!(shown("search=new"), [4201]);
        assert_eq!(shown("search=found,new"), [4201, 4202]);
        let filter = DeviceFilter::parse(&query("")).unwrap();
        let answer = apply(&filter, &scan(), &points());
        assert_eq!(answer["total"], 4);
        assert_eq!(answer["devices"][1]["new"], true);
        assert_eq!(answer["devices"][2]["found"], true);
        assert!(answer["devices"][0].get("found").is_none());
    }

    #[test]
    fn a_value_that_cannot_be_read_is_refused_in_words() {
        for (text, said) in [
            ("network=abc", "abc is no network number"),
            ("address=10.0.0", "is no IP address"),
            ("address=10.0.0.9-10.0.0.1", "no range"),
            ("address=10.0.0.0/40", "is not a subnet"),
            ("id_from=x", "x is no device ID"),
            ("id_to=4194304", "is no device ID"),
            ("id_from=9&id_to=2", "no range"),
            ("state=sleeping", "sleeping is no state"),
            ("search=old", "old is no last search"),
        ] {
            let error = DeviceFilter::parse(&query(text)).err().unwrap_or_default();
            assert!(error.contains(said), "{text}: {error}");
        }
    }
}
