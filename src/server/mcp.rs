//! The MCP endpoint `POST /mcp` (docs/concept-ai.md): JSON-RPC 2.0 over the Model Context
//! Protocol's Streamable HTTP transport, every answer as one `application/json` body. An AI program
//! lists bacnetio's tools and calls them; the tools only read (mcp_tools.rs).

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use super::mcp_tools::{self, Failure};
use super::session::Shared;

/// The protocol versions bacnetio speaks; the first one where the client asks for another.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// What every call answers while the switch is off.
const SWITCHED_OFF: &str = "AI access is off; switch it on in bacnetio under Settings → AI access.";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// A JSON-RPC error: its code and the words for it.
struct RpcError {
    code: i64,
    message: String,
}

pub async fn endpoint(State(state): State<Shared>, body: Bytes) -> Response {
    let Ok(message) = serde_json::from_slice::<Value>(&body) else {
        return failure(Value::Null, PARSE_ERROR, "the body is not JSON");
    };
    let id = message.get("id").cloned();
    if message.get("jsonrpc") != Some(&json!("2.0")) || !message.is_object() {
        return failure(
            id.unwrap_or(Value::Null),
            INVALID_REQUEST,
            "not a JSON-RPC 2.0 message",
        );
    }
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // an answer to a request of ours: bacnetio sends none, so there is nothing to take
        return StatusCode::ACCEPTED.into_response();
    };
    // a notification (no id) gets no answer, whatever it says
    let Some(id) = id else {
        return StatusCode::ACCEPTED.into_response();
    };
    let params = message.get("params").cloned().unwrap_or(json!({}));
    match answer(&state, method, &params).await {
        Ok(result) => Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response(),
        Err(error) => failure(id, error.code, &error.message),
    }
}

async fn answer(state: &Shared, method: &str, params: &Value) -> Result<Value, RpcError> {
    match method {
        "initialize" => Ok(initialize(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": mcp_tools::list() })),
        "tools/call" => call(state, params).await,
        _ => Err(RpcError {
            code: METHOD_NOT_FOUND,
            message: format!("no method {method}"),
        }),
    }
}

fn initialize(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked
        .filter(|asked| VERSIONS.contains(asked))
        .unwrap_or(VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "bacnetio", "version": env!("CARGO_PKG_VERSION") },
        "instructions": "bacnetio reads BACnet devices. Every tool only reads; none writes to the plant.",
    })
}

async fn call(state: &Shared, params: &Value) -> Result<Value, RpcError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_params("name the tool to call"))?;
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    if !arguments.is_object() {
        return Err(invalid_params("arguments is an object"));
    }
    let tool =
        mcp_tools::Tool::named(name).ok_or_else(|| invalid_params(format!("no tool {name}")))?;
    if !state.ai.is_on() {
        return Ok(tool_result(SWITCHED_OFF.to_string(), true));
    }
    let _reading = state
        .ai
        .begin(name, arguments.get("device").and_then(as_u32));
    match mcp_tools::call(state, tool, &arguments).await {
        Ok(result) => Ok(tool_result(result.to_string(), false)),
        Err(Failure::Refused(reason)) => Ok(tool_result(reason, true)),
        Err(Failure::Arguments(reason)) => Err(invalid_params(reason)),
    }
}

fn invalid_params(message: impl ToString) -> RpcError {
    RpcError {
        code: INVALID_PARAMS,
        message: message.to_string(),
    }
}

fn as_u32(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|number| u32::try_from(number).ok())
}

/// A tool's answer as MCP content: one text, the compact JSON or the reason it failed.
fn tool_result(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

fn failure(id: Value, code: i64, message: &str) -> Response {
    Json(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    }))
    .into_response()
}
