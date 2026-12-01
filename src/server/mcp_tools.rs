//! The tools an AI program calls through `/mcp` (docs/concept-ai.md). Each goes through the same
//! handler as the web API, so the same checks, limits and queue apply. All of them only read:
//! none writes, releases, acknowledges, restarts, sets a clock or changes communication.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use bacnet_types::enums::ObjectType;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::mcp_answers::{self, keep, latest};
use super::session::{ScanStatus, Shared};
use super::{ApiError, devices, list_runs, logs, reading, scanning, single_read, writing};
use crate::address::Link;
use crate::scan::MAX_INSTANCE;

/// How long a call waits for a search or a reading to end before it answers with how far it got.
const LONGEST_WAIT: Duration = Duration::from_secs(120);
const WAIT_STEP: Duration = Duration::from_millis(200);
/// Trend records a call answers without `count`, and at most.
const TREND_RECORDS: u32 = 100;
const MOST_TREND_RECORDS: u32 = 1000;
/// Requests of the request log a call answers, the latest.
const MOST_REQUESTS: usize = 200;
/// Entries of the write log a call answers, the latest.
const MOST_LOG_ENTRIES: usize = 100;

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
}

const TOOLS: [Tool; 12] = [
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
];

impl Tool {
    pub fn named(name: &str) -> Option<Self> {
        TOOLS.into_iter().find(|tool| tool.name() == name)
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
        }
    }

    fn description(self) -> &'static str {
        match self {
            Tool::Status => {
                "bacnetio's version, the connection (BACnet/IP, MS/TP, BACnet/SC), the open site and what is running."
            }
            Tool::Search => {
                "Searches the network for BACnet devices with the given settings and returns the devices and notes. Sends requests to the plant; refused while a search runs."
            }
            Tool::Devices => {
                "The devices of the open site: address, name, vendor, model, object count, state of the object list."
            }
            Tool::ReadDevice => {
                "Reads one device and returns its points: name, object type and instance, value with unit, status flags. Sends requests to the device."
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
                "The device's request log: the requests bacnetio sent it, the answer times and refusals."
            }
            Tool::ReadProperty => {
                "Reads one property of one object, with the answer time or the refusal."
            }
            Tool::Trend => "The records of a Trend Log object, the latest ones.",
            Tool::Held => {
                "Values this bacnetio wrote at a priority and has not released, and the write log."
            }
        }
    }

    fn input_schema(self) -> Value {
        match self {
            Tool::Status | Tool::Devices | Tool::Problems | Tool::Held => schema(json!({}), &[]),
            Tool::Search => schema(
                json!({
                    "interface": { "type": "string", "description": "IPv4 address of the adapter; the default one without" },
                    "port": { "type": "integer", "minimum": 1, "maximum": 65535, "description": "UDP port, 47808 without" },
                    "bbmd": { "type": "string", "description": "Register with this BBMD: IP or IP:PORT" },
                    "subnet": { "type": "string", "description": "Ask every address of this subnet, e.g. 192.168.10.0/24" },
                    "address": { "type": "string", "description": "Ask only this IP or IP:PORT" },
                    "networks": { "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 65535 }, "description": "Only devices on these network numbers" },
                    "id_from": device_id("Only devices with an ID from"),
                    "id_to": device_id("Only devices with an ID up to"),
                    "object_lists": { "type": "boolean", "description": "Also read each device's object list during the search" },
                }),
                &[],
            ),
            Tool::ReadDevice | Tool::Alarms | Tool::RequestLog => {
                schema(json!({ "device": device_id("The device ID") }), &["device"])
            }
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
                    "instance": { "type": "integer", "minimum": 0, "description": "Instance of the Trend Log object" },
                    "count": { "type": "integer", "minimum": 1, "maximum": MOST_TREND_RECORDS, "description": "How many of the latest records, 100 without" },
                }),
                &["device", "instance"],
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

fn object_properties() -> Value {
    json!({
        "device": device_id("The device ID"),
        "type": { "type": "integer", "minimum": 0, "maximum": 1023, "description": "BACnet object type number: 0 analog input, 1 analog output, 2 analog value, 3 binary input, 4 binary output, 5 binary value, 13 multi-state input, 14 multi-state output, 19 multi-state value, 20 trend log" },
        "instance": { "type": "integer", "minimum": 0, "description": "Object instance" },
    })
}

/// Every tool with its input schema, as `tools/list` answers.
pub fn list() -> Vec<Value> {
    TOOLS
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name(),
                "description": tool.description(),
                "inputSchema": tool.input_schema(),
                "annotations": { "readOnlyHint": true },
            })
        })
        .collect()
}

/// Why a call gives no result: arguments that do not fit (a JSON-RPC error), or a refusal by
/// bacnetio or the device (a tool result marked as error, so that the AI reads why).
pub enum Failure {
    Arguments(String),
    Refused(String),
}

impl From<ApiError> for Failure {
    fn from(error: ApiError) -> Self {
        if error.status == StatusCode::BAD_REQUEST {
            Failure::Arguments(error.message)
        } else {
            Failure::Refused(error.message)
        }
    }
}

pub async fn call(shared: &Shared, tool: Tool, arguments: &Value) -> Result<Value, Failure> {
    let state = || State(Arc::clone(shared));
    match tool {
        Tool::Status => Ok(status(shared).await),
        Tool::Search => {
            let request: scanning::ScanRequest = parsed(arguments)?;
            scanning::start_scan(state(), Json(request)).await?;
            wait_while(|| matches!(*crate::locked(&shared.scan), ScanStatus::Running(_))).await;
            Ok(mcp_answers::search(&scan(shared).await))
        }
        Tool::Devices => Ok(mcp_answers::devices(&scan(shared).await)),
        Tool::ReadDevice => {
            let device = device(arguments)?;
            let _started = reading::start(state(), Path(device)).await?;
            wait_while(|| reading::runs(shared, device)).await;
            let read = to_json(reading::progress(state(), Path(device)).await.0);
            Ok(mcp_answers::read_device(device, &read))
        }
        Tool::Object => {
            let properties = devices::properties(state(), Path(object(arguments)?)).await?;
            Ok(keep(
                &to_json(properties.0),
                &["property", "value", "error"],
            ))
        }
        Tool::Priorities => {
            let view = devices::object(state(), Path(object(arguments)?)).await?;
            Ok(mcp_answers::priorities(&to_json(view.0)))
        }
        Tool::Problems => Ok(problems(shared).await),
        Tool::Alarms => {
            let alarms = devices::alarms(state(), Path(device(arguments)?)).await?;
            Ok(keep(
                &to_json(alarms.0),
                &[
                    "object",
                    "type",
                    "instance",
                    "name",
                    "state",
                    "unacknowledged",
                ],
            ))
        }
        Tool::RequestLog => {
            let device = device(arguments)?;
            let read = to_json(reading::progress(state(), Path(device)).await.0);
            Ok(json!({ "device": device, "requests": latest(&read["requests"], MOST_REQUESTS) }))
        }
        Tool::ReadProperty => {
            let device = device(arguments)?;
            let request: single_read::ReadPropertyRequest = parsed(arguments)?;
            let answer = single_read::read_property(state(), Path(device), Json(request)).await?;
            Ok(to_json(answer.0))
        }
        Tool::Trend => {
            let device = device(arguments)?;
            let instance = number(arguments, "instance", u32::MAX)?;
            let count = optional_number(arguments, "count", MOST_TREND_RECORDS)?
                .unwrap_or(TREND_RECORDS)
                .max(1);
            let trend_log = ObjectType::TREND_LOG.to_raw();
            let trend = logs::trend(state(), Path((device, trend_log, instance))).await?;
            Ok(mcp_answers::trend(&to_json(trend.0), count as usize))
        }
        Tool::Held => Ok(json!({
            "held": to_json(writing::held(state()).await.0),
            "log": latest(&to_json(writing::log(state()).await.0), MOST_LOG_ENTRIES),
        })),
    }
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

fn parsed<T: DeserializeOwned>(arguments: &Value) -> Result<T, Failure> {
    serde_json::from_value(arguments.clone()).map_err(|error| Failure::Arguments(error.to_string()))
}

fn device(arguments: &Value) -> Result<u32, Failure> {
    number(arguments, "device", MAX_INSTANCE)
}

fn object(arguments: &Value) -> Result<(u32, u32, u32), Failure> {
    Ok((
        device(arguments)?,
        number(arguments, "type", u32::MAX)?,
        number(arguments, "instance", u32::MAX)?,
    ))
}

fn number(arguments: &Value, name: &str, most: u32) -> Result<u32, Failure> {
    optional_number(arguments, name, most)?
        .ok_or_else(|| Failure::Arguments(format!("{name} is missing")))
}

fn optional_number(arguments: &Value, name: &str, most: u32) -> Result<Option<u32>, Failure> {
    let Some(given) = arguments.get(name).filter(|given| !given.is_null()) else {
        return Ok(None);
    };
    given
        .as_u64()
        .filter(|number| *number <= u64::from(most))
        .map(|number| Some(number as u32))
        .ok_or_else(|| Failure::Arguments(format!("{name} is a whole number from 0 to {most}")))
}
