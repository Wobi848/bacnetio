//! The tools an AI program calls through `/mcp` (docs/concept-ai.md). Each goes through the same
//! handler as the web API, so the same checks, limits and queue apply. None writes, releases,
//! acknowledges, restarts, sets a clock or changes communication: the three proposal tools, there
//! only while *The AI may propose writes* is on, keep a write or release for the person to confirm
//! in the page (docs/concept-ai-write.md, ai_proposals.rs).

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use bacnet_types::enums::ObjectType;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::mcp_answers::{self, Keep, MOST_ITEMS, PointFilter, keep, put_capped, put_page};
use super::session::{ScanStatus, Shared};
use super::{
    ApiError, ai_proposals, device_list, devices, list_runs, logs, reading, scanning, single_read,
    traffic, writing,
};
use crate::address::Link;
use crate::device_filter::FilterQuery;
use crate::object::PRIORITIES;
use crate::present::STATUS_WORDS;
use crate::scan::MAX_INSTANCE;

/// How long a call waits for a search or a reading to end before it answers with how far it got.
const LONGEST_WAIT: Duration = Duration::from_secs(120);
const WAIT_STEP: Duration = Duration::from_millis(200);
/// Trend records a call answers without `count`, and at most.
const TREND_RECORDS: u32 = 100;
const MOST_TREND_RECORDS: u32 = 1000;
/// Requests of the request log one call answers at most, and without `limit`.
const MOST_REQUESTS: usize = 200;
/// Entries of the write log a call answers, the latest.
const MOST_LOG_ENTRIES: usize = 100;
/// The highest BACnet object type number: the type is 10 bits of an object identifier.
const MAX_OBJECT_TYPE: u32 = 1023;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Status,
    Search,
    Devices,
    ReadDevice,
    Object,
    Priorities,
    Problems,
    Alarms,
    RequestLog,
    ReadProperty,
    Trend,
    Held,
    ProposeWrite,
    ProposeRelease,
    ProposalState,
}

const TOOLS: [Tool; 15] = [
    Tool::Status,
    Tool::Search,
    Tool::Devices,
    Tool::ReadDevice,
    Tool::Object,
    Tool::Priorities,
    Tool::Problems,
    Tool::Alarms,
    Tool::RequestLog,
    Tool::ReadProperty,
    Tool::Trend,
    Tool::Held,
    Tool::ProposeWrite,
    Tool::ProposeRelease,
    Tool::ProposalState,
];

impl Tool {
    pub fn named(name: &str) -> Option<Self> {
        TOOLS.into_iter().find(|tool| tool.name() == name)
    }

    /// One of the tools that propose a write for the person to confirm, or ask after one.
    pub fn proposes(self) -> bool {
        matches!(
            self,
            Tool::ProposeWrite | Tool::ProposeRelease | Tool::ProposalState
        )
    }

    fn name(self) -> &'static str {
        match self {
            Tool::Status => "status",
            Tool::Search => "search",
            Tool::Devices => "devices",
            Tool::ReadDevice => "read_device",
            Tool::Object => "object",
            Tool::Priorities => "priorities",
            Tool::Problems => "problems",
            Tool::Alarms => "alarms",
            Tool::RequestLog => "request_log",
            Tool::ReadProperty => "read_property",
            Tool::Trend => "trend",
            Tool::Held => "held",
            Tool::ProposeWrite => "propose_write",
            Tool::ProposeRelease => "propose_release",
            Tool::ProposalState => "proposal_state",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Tool::Status => {
                "bacnetio's version, the connection (BACnet/IP, MS/TP, BACnet/SC), the open site, whether its devices are connected and what is running."
            }
            Tool::Search => {
                "Searches the network for BACnet devices with the given settings and returns the devices and notes. Searches on the connection bacnetio has open: BACnet/IP with its adapter, port and BBMD, the joined MS/TP trunk or the BACnet/SC hub (subnet and address on BACnet/IP only). Opens and changes no connection; refused while none is open. Sends requests to the plant; refused while a search runs."
            }
            Tool::Devices => {
                "The devices of the open site: address (behind a router also network, MAC and station), name, vendor, model, object count, state of the object list. Takes the filters of bacnetio's device list (text, network, router, vendor, address, id_from, id_to, state, search), applied before the limit of 500; total is the number of devices of the site, last_search says what the last search asked and found, and found and new mark the devices of it. With connected false they are remembered or were found earlier and cannot be read until the person searches again."
            }
            Tool::ReadDevice => {
                "Reads one device and returns its points: name, object type and instance, value with unit, status flags. At most 500 points a call: narrow them with type, name or status, and page with offset (the answer gives total and next_offset). Sends requests to the device; with an offset above 0 it pages the points of the last reading without reading again. While a reading still runs, the points and so the offsets may shift between calls."
            }
            Tool::Object => "Every property of one object, read from the device.",
            Tool::Priorities => {
                "Who holds a commandable value: the present value, the set priorities with their values and the relinquish default."
            }
            Tool::Problems => {
                "What Site problems shows: faults, alarms, overrides, out of service, incomplete object lists, devices that do not answer, alarm messages received."
            }
            Tool::Alarms => "The active alarms and faults of one device.",
            Tool::RequestLog => {
                "With a device: its request log, the requests bacnetio sent it, the answer times and refusals. Without: the requests to all devices with their results and retries, the requests waiting now, each search's Who-Is with the I-Am it brought and the COV notifications per device and minute. The latest at most 200 a call; offset pages back to older ones (total and next_offset in the answer), problems keeps only failed ones."
            }
            Tool::ReadProperty => {
                "Reads one property of one object, with the answer time or the refusal."
            }
            Tool::Trend => "The records of a Trend Log object, the latest ones.",
            Tool::Held => {
                "Values this bacnetio wrote at a priority and has not released, and the write log."
            }
            Tool::ProposeWrite => {
                "Proposes to write the present value of one commandable object at a priority. Writes nothing: the person sees the proposal in bacnetio and writes it or declines it there. Answers with the proposal's id; ask proposal_state for the outcome. At most 5 wait at a time; one not decided within 10 minutes lapses."
            }
            Tool::ProposeRelease => {
                "Proposes to release one priority of one commandable object. Releases nothing: the person sees the proposal in bacnetio and releases it or declines it there. Answers with the proposal's id."
            }
            Tool::ProposalState => {
                "Whether a proposal was written, declined, has lapsed or failed, or still waits for the person."
            }
        }
    }

    fn input_schema(self) -> Value {
        match self {
            Tool::Status | Tool::Problems | Tool::Held => schema(json!({}), &[]),
            Tool::Devices => schema(
                json!({
                    "text": { "type": ["string", "integer"], "description": "Words that must all be in the name, vendor, model, device ID or address, whatever the case" },
                    "network": { "type": "array", "items": { "type": ["integer", "string"] }, "description": "Only devices on these network numbers, or \"local\" for those not behind a router; ranges as \"170-175\"" },
                    "router": { "type": "array", "items": { "type": "string" }, "description": "Only devices behind the routers with these addresses" },
                    "vendor": { "type": ["string", "integer"], "description": "Part of the vendor or model, whatever the case" },
                    "address": { "type": "string", "description": "One IP address, a range 192.168.10.10-192.168.10.50 or a subnet 192.168.10.0/24; a routed device has its router's" },
                    "id_from": device_id("Only devices with an ID from"),
                    "id_to": device_id("Only devices with an ID up to"),
                    "state": { "type": "array", "items": { "type": "string", "enum": ["answers", "silent", "read", "not_read", "alarm"] }, "description": "answers or silent (answered Who-Is but no request), read or not_read (the object list), alarm (a point read has the flag alarm or fault; devices whose points are not read cannot match). Both of a pair cancel out" },
                    "search": { "type": "array", "items": { "type": "string", "enum": ["found", "new"] }, "description": "Only devices the last search found, or those it found that were not in the site before" },
                }),
                &[],
            ),
            Tool::Search => schema(
                json!({
                    "subnet": { "type": "string", "description": "Ask every address of this subnet, e.g. 192.168.10.0/24" },
                    "address": { "type": "string", "description": "Ask only this IP or IP:PORT" },
                    "networks": { "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 65535 }, "description": "Only devices on these network numbers" },
                    "id_from": device_id("Only devices with an ID from"),
                    "id_to": device_id("Only devices with an ID up to"),
                    "object_lists": { "type": "boolean", "description": "Also read each device's object list during the search" },
                }),
                &[],
            ),
            Tool::Alarms => schema(json!({ "device": device_id("The device ID") }), &["device"]),
            Tool::ReadDevice => schema(
                json!({
                    "device": device_id("The device ID"),
                    "type": object_type("Only points of this object type"),
                    "name": { "type": "string", "description": "Only points whose name contains this text, whatever the case" },
                    "status": { "type": "array", "items": { "type": "string", "enum": STATUS_WORDS }, "description": "Only points with at least one of these status flags" },
                    "offset": offset("Matching points to leave out, the next_offset of the previous answer"),
                }),
                &["device"],
            ),
            Tool::RequestLog => schema(
                json!({
                    "device": device_id("The device ID; without it, all devices"),
                    "problems": { "type": "boolean", "description": "Only requests without an answer, refused or failed" },
                    "offset": offset("Latest entries to leave out, the next_offset of the previous answer"),
                    "limit": { "type": "integer", "minimum": 1, "maximum": MOST_REQUESTS, "description": "Entries at most, 200 without" },
                }),
                &[],
            ),
            Tool::Object | Tool::Priorities => schema(object_properties(), &OBJECT),
            Tool::ReadProperty => {
                let mut properties = object_properties();
                properties["property"] = json!({ "type": "string", "description": "Name or number: present-value, object-name, 85" });
                properties["array_index"] = json!({ "type": "integer", "minimum": 0, "description": "One element of an array property" });
                schema(properties, &["device", "type", "instance", "property"])
            }
            Tool::Trend => schema(
                json!({
                    "device": device_id("The device ID"),
                    "instance": instance("Instance of the Trend Log object"),
                    "count": { "type": "integer", "minimum": 1, "maximum": MOST_TREND_RECORDS, "description": "How many of the latest records, 100 without" },
                }),
                &["device", "instance"],
            ),
            Tool::ProposeWrite => {
                let mut properties = proposal_properties();
                properties["property"] =
                    json!({ "type": "string", "description": "Only present-value" });
                properties["value"] = json!({ "type": ["string", "number"], "description": "As typed in bacnetio: 21.5, active, inactive, or a state number 1, 2 …" });
                properties["reason"] = json!({ "type": "string", "description": "Why, in words for the person who decides" });
                schema(
                    properties,
                    &["device", "type", "instance", "value", "priority", "reason"],
                )
            }
            Tool::ProposeRelease => {
                let mut properties = proposal_properties();
                properties["reason"] = json!({ "type": "string", "description": "Why, in words for the person who decides" });
                schema(properties, &["device", "type", "instance", "priority"])
            }
            Tool::ProposalState => schema(
                json!({ "id": { "type": "integer", "minimum": 1, "description": "The id propose_write or propose_release answered" } }),
                &["id"],
            ),
        }
    }
}

const OBJECT: [&str; 3] = ["device", "type", "instance"];

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

fn device_id(description: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "maximum": MAX_INSTANCE, "description": description })
}

fn offset(description: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "description": description })
}

fn object_type(description: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "maximum": MAX_OBJECT_TYPE, "description": description })
}

fn instance(description: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "maximum": MAX_INSTANCE, "description": description })
}

/// An object and a priority, as a proposal names them.
fn proposal_properties() -> Value {
    let mut properties = object_properties();
    properties["priority"] = json!({ "type": "integer", "minimum": 1, "maximum": PRIORITIES, "description": "The priority, 1 (highest) to 16" });
    properties
}

fn object_properties() -> Value {
    json!({
        "device": device_id("The device ID"),
        "type": object_type("BACnet object type number: 0 analog input, 1 analog output, 2 analog value, 3 binary input, 4 binary output, 5 binary value, 13 multi-state input, 14 multi-state output, 19 multi-state value, 20 trend log"),
        "instance": instance("Object instance"),
    })
}

/// Every tool with its input schema, as `tools/list` answers; the proposal tools only while the
/// AI `may_propose`.
pub fn list(may_propose: bool) -> Vec<Value> {
    TOOLS
        .into_iter()
        .filter(|tool| may_propose || !tool.proposes())
        .map(|tool| {
            json!({
                "name": tool.name(),
                "description": tool.description(),
                "inputSchema": tool.input_schema(),
                // a proposal changes nothing in the plant, but it is no reading either
                "annotations": { "readOnlyHint": !tool.proposes(), "destructiveHint": false },
            })
        })
        .collect()
}

/// Why a call gives no result: arguments that do not fit or a refusal by bacnetio or the device.
/// Either is a tool result marked as error, so that the AI reads why and can correct itself.
pub struct Failure(pub String);

impl From<ApiError> for Failure {
    fn from(error: ApiError) -> Self {
        Failure(error.message)
    }
}

pub async fn call(shared: &Shared, tool: Tool, arguments: &Value) -> Result<Value, Failure> {
    let state = || State(Arc::clone(shared));
    only_known(tool, arguments)?;
    match tool {
        Tool::Status => Ok(status(shared).await),
        Tool::Search => {
            // on the connection bacnetio has: the AI must not choose a BBMD to register with, as
            // that writes an entry into the BBMD's table
            let request = parsed::<scanning::ScanRequest>(arguments)?;
            scanning::search_open(Arc::clone(shared), request).await?;
            wait_while(|| matches!(*crate::locked(&shared.scan), ScanStatus::Running(_))).await;
            Ok(mcp_answers::search(&scan(shared).await))
        }
        Tool::Devices => {
            let (mut scan, shown) =
                device_list::filtered(shared, &filter_query(arguments)?).await?;
            scan["devices"] = shown["devices"].clone();
            scan["total"] = shown["total"].clone();
            scan["without_points"] = shown["without_points"].clone();
            Ok(mcp_answers::devices(&scan))
        }
        Tool::ReadDevice => {
            let device = device(arguments)?;
            let filter = point_filter(arguments)?;
            // a further page is of the reading the first one came from, not of a new one
            let last = to_json(reading::progress(state(), Path(device)).await.0);
            let further =
                filter.offset > 0 && (last["state"] == "done" || last["state"] == "running");
            if !further {
                let _started = reading::start(state(), Path(device)).await?;
            }
            wait_while(|| reading::runs(shared, device)).await;
            let read = to_json(reading::progress(state(), Path(device)).await.0);
            Ok(mcp_answers::read_device(device, &read, &filter))
        }
        Tool::Object => {
            let properties = devices::properties(state(), Path(object(arguments)?)).await?;
            Ok(json!({ "properties": mcp_answers::properties(&to_json(properties.0)) }))
        }
        Tool::Priorities => {
            let view = devices::object(state(), Path(object(arguments)?)).await?;
            Ok(mcp_answers::priorities(&to_json(view.0)))
        }
        Tool::Problems => Ok(problems(shared).await),
        Tool::Alarms => {
            let device = device(arguments)?;
            let alarms = devices::alarms(state(), Path(device)).await?;
            let alarms = keep(
                &to_json(alarms.0),
                &[
                    "object",
                    "type",
                    "instance",
                    "name",
                    "state",
                    "unacknowledged",
                ],
            );
            let mut answer = json!({ "device": device });
            put_capped(&mut answer, "alarms", &alarms, MOST_ITEMS, Keep::First);
            Ok(answer)
        }
        Tool::RequestLog => request_log(shared, arguments).await,
        Tool::ReadProperty => {
            let (device, _, _) = object(arguments)?;
            let request: single_read::ReadPropertyRequest = parsed(arguments)?;
            let answer = single_read::read_property(state(), Path(device), Json(request)).await?;
            Ok(to_json(answer.0))
        }
        Tool::Trend => {
            let device = device(arguments)?;
            let instance = number(arguments, "instance", MAX_INSTANCE)?;
            let count = optional_number(arguments, "count", MOST_TREND_RECORDS)?
                .unwrap_or(TREND_RECORDS)
                .max(1);
            let trend_log = ObjectType::TREND_LOG.to_raw();
            let trend = logs::trend(state(), Path((device, trend_log, instance))).await?;
            Ok(mcp_answers::trend(&to_json(trend.0), count as usize))
        }
        Tool::Held => {
            let mut answer = json!({});
            let held = to_json(writing::held(state()).await.0);
            put_capped(&mut answer, "held", &held, MOST_ITEMS, Keep::First);
            let log = to_json(writing::log(state()).await.0);
            put_capped(&mut answer, "log", &log, MOST_LOG_ENTRIES, Keep::Latest);
            Ok(answer)
        }
        Tool::ProposeWrite => ai_proposals::propose_write(shared, arguments).await,
        Tool::ProposeRelease => ai_proposals::propose_release(shared, arguments).await,
        Tool::ProposalState => ai_proposals::proposal_state(shared, arguments),
    }
}

/// A page of one device's request log, or of the activity of all devices with the requests waiting
/// now.
async fn request_log(state: &Shared, arguments: &Value) -> Result<Value, Failure> {
    let page: LogPage = parsed(arguments)?;
    let offset = optional_number(arguments, "offset", u32::MAX)?.unwrap_or(0) as usize;
    let limit = match optional_number(arguments, "limit", MOST_REQUESTS as u32)? {
        None => MOST_REQUESTS,
        Some(0) => {
            return Err(Failure(format!(
                "limit is a whole number from 1 to {MOST_REQUESTS}"
            )));
        }
        Some(limit) => limit as usize,
    };
    let (mut answer, key, log) = match optional_number(arguments, "device", MAX_INSTANCE)? {
        Some(device) => {
            let mut read = to_json(
                reading::progress(State(Arc::clone(state)), Path(device))
                    .await
                    .0,
            );
            (
                json!({ "device": device }),
                "requests",
                read["requests"].take(),
            )
        }
        None => {
            let mut traffic = to_json(traffic::since(state, 0));
            let answer =
                json!({ "waiting": traffic["waiting"], "last_minute": traffic["last_minute"] });
            (answer, "entries", traffic["entries"].take())
        }
    };
    let mut entries = match log {
        Value::Array(entries) => entries,
        _ => Vec::new(),
    };
    if page.problems == Some(true) {
        // a line of the activity says so itself, one of a request log by its failure
        entries.retain(|entry| entry["problem"] == true || entry["failed"].is_string());
    }
    put_page(&mut answer, key, &entries, offset, limit, Keep::Latest);
    Ok(answer)
}

#[derive(Deserialize)]
struct LogPage {
    problems: Option<bool>,
}

#[derive(Deserialize)]
struct PointArguments {
    name: Option<String>,
    status: Option<Vec<String>>,
}

fn point_filter(arguments: &Value) -> Result<PointFilter, Failure> {
    let given: PointArguments = parsed(arguments)?;
    let status = given.status.unwrap_or_default();
    if let Some(unknown) = status
        .iter()
        .find(|word| !STATUS_WORDS.contains(&word.as_str()))
    {
        return Err(Failure(format!(
            "status is of {}, not {unknown}",
            STATUS_WORDS.join(", ")
        )));
    }
    Ok(PointFilter {
        object_type: optional_number(arguments, "type", MAX_OBJECT_TYPE)?,
        name: given.name,
        status,
        offset: optional_number(arguments, "offset", u32::MAX)?.unwrap_or(0) as usize,
    })
}

async fn status(state: &Shared) -> Value {
    let info = super::info().await.0;
    let connection =
        state
            .open_client()
            .await
            .map(|client| match crate::connection::link(&client) {
                Link::Ip => "BACnet/IP",
                Link::Mstp => "MS/TP",
                Link::Sc => "BACnet/SC",
            });
    let site = crate::locked(&state.site)
        .as_ref()
        .map(|site| json!({ "name": site.name, "title": site.title }));
    let scan = scan(state).await;
    let devices: Vec<u32> = crate::locked(&state.reads).keys().copied().collect();
    let reading: Vec<u32> = devices
        .into_iter()
        .filter(|device| reading::runs(state, *device))
        .collect();
    let list_run = to_json(list_runs::progress(State(Arc::clone(state))).await.0);
    json!({
        "version": info["version"],
        "mstp": info["mstp"],
        "sc": info["sc"],
        "connection": connection,
        "connected": scan["connected"],
        "site": site,
        "search": scan["state"],
        "remembered_site": scan.get("remembered_ms").is_some(),
        "devices": scan["devices"].as_array().map_or(0, Vec::len),
        "reading_devices": reading,
        "object_list_run": list_run["state"],
        "held_values": crate::locked(&state.journal).held().len(),
    })
}

async fn problems(state: &Shared) -> Value {
    let scan = scan(state).await;
    let points = Value::Object(super::site::points(State(Arc::clone(state))).await.0);
    let held = to_json(writing::held(State(Arc::clone(state))).await.0);
    let events = to_json(super::commands::events(State(Arc::clone(state))).await.0);
    mcp_answers::problems(&scan, &points, &held, &events)
}

async fn scan(state: &Shared) -> Value {
    scanning::scan_state(State(Arc::clone(state))).await.0
}

/// Waits while `running` says so, at most [`LONGEST_WAIT`]; the answer then tells how far it got.
async fn wait_while(running: impl Fn() -> bool) {
    let deadline = tokio::time::Instant::now() + LONGEST_WAIT;
    while running() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(WAIT_STEP).await;
    }
}

fn to_json(view: impl Serialize) -> Value {
    serde_json::to_value(view).expect("the API's answers are JSON")
}

/// The arguments of the tool `devices` as the filter's query: arrays as lists of words.
fn filter_query(arguments: &Value) -> Result<FilterQuery, Failure> {
    let text = |name: &str| match &arguments[name] {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        Value::Number(number) => Ok(Some(number.to_string())),
        Value::Array(items) => Ok(Some(
            items
                .iter()
                .map(|item| match item {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(","),
        )),
        _ => Err(Failure(format!("{name} is not a text, a number or a list"))),
    };
    Ok(FilterQuery {
        text: text("text")?,
        network: text("network")?,
        router: text("router")?,
        vendor: text("vendor")?,
        address: text("address")?,
        id_from: text("id_from")?,
        id_to: text("id_to")?,
        state: text("state")?,
        search: text("search")?,
    })
}

fn parsed<T: DeserializeOwned>(arguments: &Value) -> Result<T, Failure> {
    serde_json::from_value(arguments.clone()).map_err(|error| Failure(error.to_string()))
}

/// Refuses an argument the tool's input schema does not name, so that nothing reaches the web
/// API's handler that the tool does not offer (a search's adapter, port or BBMD).
fn only_known(tool: Tool, arguments: &Value) -> Result<(), Failure> {
    let schema = tool.input_schema();
    let known = &schema["properties"];
    let unknown: Vec<&str> = arguments
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, _)| name.as_str())
        .filter(|name| known.get(name).is_none())
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    Err(Failure(format!(
        "{} takes no argument {}",
        tool.name(),
        unknown.join(", ")
    )))
}

fn device(arguments: &Value) -> Result<u32, Failure> {
    number(arguments, "device", MAX_INSTANCE)
}

pub(super) fn object(arguments: &Value) -> Result<(u32, u32, u32), Failure> {
    Ok((
        device(arguments)?,
        number(arguments, "type", MAX_OBJECT_TYPE)?,
        number(arguments, "instance", MAX_INSTANCE)?,
    ))
}

pub(super) fn number(arguments: &Value, name: &str, most: u32) -> Result<u32, Failure> {
    optional_number(arguments, name, most)?.ok_or_else(|| Failure(format!("{name} is missing")))
}

fn optional_number(arguments: &Value, name: &str, most: u32) -> Result<Option<u32>, Failure> {
    let Some(given) = arguments.get(name).filter(|given| !given.is_null()) else {
        return Ok(None);
    };
    given
        .as_u64()
        .filter(|number| *number <= u64::from(most))
        .map(|number| Some(number as u32))
        .ok_or_else(|| Failure(format!("{name} is a whole number from 0 to {most}")))
}
