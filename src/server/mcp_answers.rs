//! The answers of the MCP tools, made compact from what the web API answers: an AI reads every
//! word it is sent, so fields the interface needs only for its own drawing are left out.

use serde_json::{Value, json};

use super::session::NOT_CONNECTED;

/// Items of one list an answer holds at most: points, devices, problems, alarms, held values. An
/// AI reads every word, and a plant has thousands; the others are named by count, to be asked one
/// by one.
pub const MOST_ITEMS: usize = 500;
/// Alarm messages `problems` answers, the latest.
const MOST_ALARM_MESSAGES: usize = 50;
/// Characters of one property value `object` answers: a device's object list as text is long.
const MOST_VALUE_CHARS: usize = 2000;
/// The object type of a device's own object, which is no point.
const DEVICE_TYPE: u64 = 8;

const POINT_FIELDS: [&str; 8] = [
    "object", "type", "instance", "name", "value", "units", "status", "error",
];

/// Each object of `value` (or `value` itself) with only the fields named, and of those only the
/// ones that say something: no nulls, empty texts or empty lists.
pub fn keep(value: &Value, fields: &[&str]) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|item| keep(item, fields)).collect()),
        Value::Object(object) => Value::Object(
            fields
                .iter()
                .filter_map(|field| Some((field.to_string(), object.get(*field)?.clone())))
                .filter(|(_, value)| says_something(value))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn says_something(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => true,
    }
}

/// Which end of a list an answer keeps when it is too long.
#[derive(Clone, Copy)]
pub enum Keep {
    First,
    Latest,
}

/// Puts at most `most` items of `list` under `key` of `answer`; when there are more, says so under
/// `truncated`: `{ key: { "shown", "total" } }`.
pub fn put_capped(answer: &mut Value, key: &str, list: &Value, most: usize, end: Keep) {
    let items = list.as_array().map(Vec::as_slice).unwrap_or_default();
    put_window(answer, key, items, 0, most, end);
}

/// As [`put_capped`], one page of the list: `offset` items counted from the end kept are left out.
/// Says how many there are under `total` and, when more follow, the offset of the next page under
/// `next_offset`.
pub fn put_page(
    answer: &mut Value,
    key: &str,
    items: &[Value],
    offset: usize,
    most: usize,
    end: Keep,
) {
    let shown = put_window(answer, key, items, offset, most, end);
    answer["total"] = items.len().into();
    if offset + shown < items.len() {
        answer["next_offset"] = (offset + shown).into();
    }
}

/// The items of a page, in the list's order; how many they are.
fn put_window(
    answer: &mut Value,
    key: &str,
    items: &[Value],
    offset: usize,
    most: usize,
    end: Keep,
) -> usize {
    let total = items.len();
    let skipped = offset.min(total);
    let shown = match end {
        Keep::First => &items[skipped..total.min(skipped + most)],
        Keep::Latest => last(&items[..total - skipped], most),
    };
    answer[key] = Value::Array(shown.to_vec());
    if shown.len() < total {
        answer["truncated"][key] = json!({ "shown": shown.len(), "total": total });
    }
    shown.len()
}

fn last(items: &[Value], most: usize) -> &[Value] {
    &items[items.len().saturating_sub(most)..]
}

/// An object's properties, each value at most [`MOST_VALUE_CHARS`] long; a longer one is cut and
/// says so under `truncated`: `{ "shown", "total" }` in characters.
pub fn properties(properties: &Value) -> Value {
    let mut answer = keep(properties, &["property", "value", "error"]);
    for property in answer.as_array_mut().into_iter().flatten() {
        let Some(text) = property["value"].as_str() else {
            continue;
        };
        let total = text.chars().count();
        if total > MOST_VALUE_CHARS {
            property["value"] = text
                .chars()
                .take(MOST_VALUE_CHARS)
                .collect::<String>()
                .into();
            property["truncated"] = json!({ "shown": MOST_VALUE_CHARS, "total": total });
        }
    }
    answer
}

/// A search as it ended (or still runs): the devices and what the search noted.
pub fn search(scan: &Value) -> Value {
    let mut answer = devices(scan);
    answer["notes"] = texts(&scan["notes"]);
    answer["routers"] = scan["routers"].clone();
    answer["refused"] = scan["refused"].clone();
    if scan["error"].is_string() {
        answer["error"] = scan["error"].clone();
    }
    answer
}

/// The devices of the site shown, from the scan as `GET /api/scan` answers it, at most
/// [`MOST_ITEMS`]. A filtered scan names in `total` how many devices the site has; `last_search`
/// says what the last search asked, and each device whether it was found by it or is new.
pub fn devices(scan: &Value) -> Value {
    let devices: Vec<Value> = scan["devices"]
        .as_array()
        .map(|devices| devices.iter().map(device).collect())
        .unwrap_or_default();
    let total = scan["total"].as_u64().unwrap_or(devices.len() as u64);
    let mut answer =
        json!({ "search": scan["state"], "connected": scan["connected"], "total": total });
    for name in ["last_search", "without_points"] {
        if !scan[name].is_null() {
            answer[name] = scan[name].clone();
        }
    }
    if scan["connected"] == false && !devices.is_empty() {
        answer["hint"] = NOT_CONNECTED.into();
    }
    put_capped(
        &mut answer,
        "devices",
        &Value::Array(devices),
        MOST_ITEMS,
        Keep::First,
    );
    answer
}

fn device(device: &Value) -> Value {
    let mut answer = keep(
        device,
        &[
            "instance", "address", "network", "mac", "station", "name", "vendor", "model", "error",
            "found", "new",
        ],
    );
    let objects = &device["objects"];
    answer["objects"] = objects["total"].clone();
    if let Some(gap) = list_gap(objects) {
        answer["object_list"] = gap.into();
    }
    if answers_no_requests(device) {
        answer["no_answer"] = "answered the search but no request for its object list".into();
    }
    answer
}

/// What is wrong with the device's object list, as the device list and Site problems say it.
fn list_gap(objects: &Value) -> Option<String> {
    let reason = objects["error"].as_str()?;
    Some(
        match (objects["read"].as_u64(), objects["total"].as_u64()) {
            (Some(read), Some(total)) if read > 0 => {
                format!("incomplete, {read} of {total} read: {reason}")
            }
            _ => format!("not read: {reason}"),
        },
    )
}

/// Whether the device answered Who-Is but nothing that was asked for its object list.
fn answers_no_requests(device: &Value) -> bool {
    device["found_by"] == "who_is" && device["objects"]["silent"] == true
}

fn texts(notes: &Value) -> Value {
    let texts: Vec<Value> = notes
        .as_array()
        .map(|notes| notes.iter().map(|note| note["text"].clone()).collect())
        .unwrap_or_default();
    Value::Array(texts)
}

/// Which points of a reading `read_device` answers; without a filter all of them.
#[derive(Default)]
pub struct PointFilter {
    pub object_type: Option<u32>,
    /// Part of the name, whatever the case.
    pub name: Option<String>,
    /// Status words of which a point has at least one; any point when empty.
    pub status: Vec<String>,
    /// Matching points left out before the first one answered.
    pub offset: usize,
}

impl PointFilter {
    fn matches(&self, point: &Value) -> bool {
        let text = |field: &str| point[field].as_str().unwrap_or_default();
        self.object_type
            .is_none_or(|object_type| point["type"] == object_type)
            && self
                .name
                .as_ref()
                .is_none_or(|part| text("name").to_lowercase().contains(&part.to_lowercase()))
            && (self.status.is_empty()
                || text("status")
                    .split(", ")
                    .any(|flag| self.status.iter().any(|wanted| wanted == flag)))
    }
}

/// A device's reading as it ended (or still runs): the points `filter` lets through, a page of at
/// most [`MOST_ITEMS`].
pub fn read_device(device: u32, read: &Value, filter: &PointFilter) -> Value {
    let mut answer = json!({
        "device": device,
        "state": read["state"],
        "notes": texts(&read["notes"]),
    });
    let points: Vec<Value> = read["points"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|point| filter.matches(point))
        .map(|point| keep(point, &POINT_FIELDS))
        .collect();
    put_page(
        &mut answer,
        "points",
        &points,
        filter.offset,
        MOST_ITEMS,
        Keep::First,
    );
    if read["error"].is_string() {
        answer["error"] = read["error"].clone();
    }
    if read["state"] == "running" {
        answer["note"] = "the reading still runs; call read_device again for the rest".into();
    }
    if let Some(next) = answer["next_offset"].as_u64() {
        answer["note"] = format!(
            "call read_device with offset {next} for the next points, or narrow them with type, name or status"
        )
        .into();
    }
    answer
}

/// Who holds a commandable value, from the object as `GET .../objects/{type}/{instance}` answers.
pub fn priorities(object: &Value) -> Value {
    let mut answer = keep(
        object,
        &[
            "object",
            "type",
            "instance",
            "name",
            "value",
            "status",
            "commandable",
            "relinquish_default",
            "error",
        ],
    );
    let set: Vec<Value> = object["priority_array"]
        .as_array()
        .map(|slots| {
            slots
                .iter()
                .filter(|slot| !slot["value"].is_null())
                .map(|slot| {
                    json!({
                        "priority": slot["priority"],
                        "value": slot["value"],
                        "held_by_bacnetio": slot["mine"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    answer["priorities"] = Value::Array(set);
    answer
}

/// The latest `count` records of a trend log, with how many there were.
pub fn trend(trend: &Value, count: usize) -> Value {
    let mut answer = keep(trend, &["columns", "gaps", "truncated"]);
    answer["records_read"] = trend["records"].as_array().map_or(0, Vec::len).into();
    let records = trend["records"].as_array().map(Vec::as_slice);
    answer["records"] = Value::Array(last(records.unwrap_or_default(), count).to_vec());
    answer
}

/// What Site problems shows (web/problems.js): from the scan, the points of every device read
/// (`GET /api/site/points`), the values held (`GET /api/held`) and the alarm messages received
/// (`GET /api/events`).
pub fn problems(scan: &Value, points: &Value, held: &Value, events: &Value) -> Value {
    let devices = scan["devices"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut found: Vec<(u8, Value)> = Vec::new();
    let mut lists = Vec::new();
    let mut unread = Vec::new();
    for device in devices {
        let instance = &device["instance"];
        if let Some(gap) = list_gap(&device["objects"]) {
            let mut row = keep(device, &["instance", "name"]);
            row["object_list"] = gap.into();
            row["no_answer"] = answers_no_requests(device).into();
            lists.push(row);
        }
        let key = instance.to_string();
        let Some(device_points) = points.get(&key).and_then(|read| read["points"].as_array())
        else {
            unread.push(instance.clone());
            continue;
        };
        for point in device_points {
            if point["type"] == DEVICE_TYPE {
                continue;
            }
            let is_held = held_here(held, instance, point);
            if let Some(severity) = severity(point, is_held) {
                let mut row = keep(point, &POINT_FIELDS);
                row["device"] = instance.clone();
                row["device_name"] = device["name"].clone();
                if is_held {
                    row["held_by_bacnetio"] = true.into();
                }
                found.push((severity, row));
            }
        }
    }
    found.sort_by_key(|(severity, _)| *severity);
    let found: Vec<Value> = found.into_iter().map(|(_, row)| row).collect();
    let mut answer = json!({ "devices": devices.len() });
    for (key, list, most, end) in [
        (
            "devices_not_read",
            Value::Array(unread),
            MOST_ITEMS,
            Keep::First,
        ),
        ("points", Value::Array(found), MOST_ITEMS, Keep::First),
        ("object_lists", Value::Array(lists), MOST_ITEMS, Keep::First),
        (
            "alarm_messages",
            events.clone(),
            MOST_ALARM_MESSAGES,
            Keep::Latest,
        ),
    ] {
        put_capped(&mut answer, key, &list, most, end);
    }
    answer
}

/// 0 for a fault or alarm, 1 for an override or a value held by bacnetio, 2 for out of service;
/// none for a point that is fine.
fn severity(point: &Value, held: bool) -> Option<u8> {
    let status = point["status"].as_str().unwrap_or_default();
    let flag = |word| status.contains(word);
    if flag("fault") || flag("alarm") || point["error"].is_string() {
        Some(0)
    } else if flag("overridden") || held {
        Some(1)
    } else if flag("out of service") {
        Some(2)
    } else {
        None
    }
}

fn held_here(held: &Value, device: &Value, point: &Value) -> bool {
    held.as_array().is_some_and(|entries| {
        entries.iter().any(|entry| {
            &entry["device"] == device
                && entry["type"] == point["type"]
                && entry["instance"] == point["instance"]
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_is_cut_and_says_how_long_it_was() {
        let list = json!([1, 2, 3, 4, 5]);
        let mut first = json!({});
        put_capped(&mut first, "items", &list, 2, Keep::First);
        assert_eq!(
            first,
            json!({ "items": [1, 2], "truncated": { "items": { "shown": 2, "total": 5 } } })
        );
        let mut latest = json!({});
        put_capped(&mut latest, "items", &list, 2, Keep::Latest);
        assert_eq!(latest["items"], json!([4, 5]));
        let mut whole = json!({});
        put_capped(&mut whole, "items", &list, 5, Keep::First);
        assert_eq!(whole, json!({ "items": [1, 2, 3, 4, 5] }));
    }

    #[test]
    fn a_page_counts_from_the_end_kept_and_names_the_next() {
        let list = [1, 2, 3, 4, 5].map(Value::from);
        let page = |offset, end| {
            let mut answer = json!({});
            put_page(&mut answer, "items", &list, offset, 2, end);
            (answer["items"].clone(), answer["next_offset"].clone())
        };
        assert_eq!(page(0, Keep::First), (json!([1, 2]), json!(2)));
        assert_eq!(page(4, Keep::First), (json!([5]), Value::Null));
        assert_eq!(page(0, Keep::Latest), (json!([4, 5]), json!(2)));
        assert_eq!(page(4, Keep::Latest), (json!([1]), Value::Null));
        assert_eq!(page(9, Keep::First), (json!([]), Value::Null));
    }

    #[test]
    fn read_device_pages_the_points_its_filters_let_through() {
        let points: Vec<Value> = (0..1200)
            .map(|instance| {
                let status = if instance % 2 == 0 { "fault, overridden" } else { "" };
                json!({ "type": instance % 3, "instance": instance, "name": format!("Room {instance}"), "status": status })
            })
            .collect();
        let read = json!({ "state": "done", "notes": [], "points": points });
        let all = read_device(1, &read, &PointFilter::default());
        assert_eq!(all["points"].as_array().unwrap().len(), MOST_ITEMS);
        assert_eq!(
            (&all["total"], &all["next_offset"]),
            (&json!(1200), &json!(500))
        );
        let filter = PointFilter {
            object_type: Some(0),
            name: Some("ROOM 11".to_string()),
            status: vec!["overridden".to_string()],
            offset: 1,
        };
        let some = read_device(1, &read, &filter);
        let instances: Vec<u64> = some["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|point| point["instance"].as_u64().unwrap())
            .collect();
        // of type 0, with "Room 11…" in the name and even: 114, 1104, 1110, …; the first is skipped
        assert_eq!(instances[0], 1104);
        assert_eq!(some["total"], instances.len() + 1);
        assert!(some["next_offset"].is_null());
    }

    #[test]
    fn a_long_property_value_is_cut() {
        let object_list = "(analog-input, 1), ".repeat(500);
        let answer = properties(&json!([
            { "property": "object-list", "value": object_list, "error": null },
            { "property": "object-name", "value": "AHU", "error": null },
        ]));
        assert_eq!(
            answer[0]["value"].as_str().unwrap().chars().count(),
            MOST_VALUE_CHARS
        );
        assert_eq!(
            answer[0]["truncated"],
            json!({ "shown": MOST_VALUE_CHARS, "total": object_list.chars().count() })
        );
        assert_eq!(
            answer[1],
            json!({ "property": "object-name", "value": "AHU" })
        );
    }

    #[test]
    fn keep_leaves_out_what_says_nothing() {
        let point =
            json!({ "name": "Supply", "value": "21 °C", "status": "", "error": null, "x": 1 });
        assert_eq!(
            keep(&point, &["name", "value", "status", "error"]),
            json!({ "name": "Supply", "value": "21 °C" })
        );
    }

    /// The same rows and order as Site problems: faults first, then overrides and values held,
    /// then out of service; the device's own object and points that are fine left out.
    #[test]
    fn problems_as_site_problems_shows_them() {
        let scan = json!({ "devices": [
            { "instance": 1, "name": "AHU", "objects": { "read": 0, "total": null, "error": "timeout", "silent": true }, "found_by": "who_is" },
            { "instance": 2, "name": "Room", "objects": {} },
        ]});
        let points = json!({ "1": { "points": [
            { "type": 8, "instance": 1, "status": "fault" },
            { "type": 0, "instance": 1, "name": "Out", "status": "out of service" },
            { "type": 1, "instance": 1, "name": "Held", "status": "" },
            { "type": 0, "instance": 2, "name": "Broken", "status": "fault" },
            { "type": 0, "instance": 3, "name": "Fine", "status": "" },
        ]}});
        let held = json!([{ "device": 1, "type": 1, "instance": 1 }]);
        let answer = problems(&scan, &points, &held, &json!([]));
        let names: Vec<&str> = answer["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Broken", "Held", "Out"]);
        assert_eq!(answer["points"][1]["held_by_bacnetio"], true);
        assert_eq!(answer["devices_not_read"], json!([2]));
        assert_eq!(
            answer["object_lists"][0]["object_list"],
            "not read: timeout"
        );
        assert_eq!(answer["object_lists"][0]["no_answer"], true);
    }
}
