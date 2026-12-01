//! `bacnetio mcp` (docs/concept-ai.md): the stdio transport of MCP that an AI program starts. It
//! forwards each JSON-RPC line on stdin to `POST /mcp` of the bacnetio already running and writes
//! each answer as one line to stdout; a notification gets none. It starts a bacnetio without a
//! window when none runs, so the user sees in the interface what the AI found.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, anyhow};
use serde_json::{Value, json};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};
use tokio::net::TcpStream;

use crate::server::{already_running, is_bacnetio};

/// How long a started bacnetio has to answer.
const START_WAIT: Duration = Duration::from_secs(15);
const START_POLL: Duration = Duration::from_millis(200);
/// JSON-RPC's code for an error of the server itself.
const SERVER_ERROR: i64 = -32000;
const PARSE_ERROR: i64 = -32700;

/// Forwards every line of `input` until it ends, the answers to `output`. `web_port` is where a
/// bacnetio is looked for and, if none runs, started.
pub async fn run(
    web_port: u16,
    data_dir: Option<PathBuf>,
    input: impl AsyncBufRead + Unpin,
    mut output: impl AsyncWrite + Unpin,
) -> anyhow::Result<()> {
    let mut lines = input.lines();
    let mut address = None;
    while let Some(line) = lines.next_line().await.context("cannot read stdin")? {
        if line.trim().is_empty() {
            continue;
        }
        let answer = forward(&line, web_port, data_dir.as_deref(), &mut address).await;
        if let Some(answer) = answer {
            output.write_all(answer.as_bytes()).await?;
            output.write_all(b"\n").await?;
            output.flush().await?;
        }
    }
    Ok(())
}

/// The answer line to one message, `None` for a notification.
async fn forward(
    line: &str,
    web_port: u16,
    data_dir: Option<&Path>,
    address: &mut Option<SocketAddr>,
) -> Option<String> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(error_line(
            Value::Null,
            PARSE_ERROR,
            "the message is not JSON",
        ));
    };
    let id = message.get("id").cloned();
    match relay(line, web_port, data_dir, address).await {
        Ok(answer) => answer,
        // a notification has nobody to tell
        Err(error) => id.map(|id| error_line(id, SERVER_ERROR, &format!("{error:#}"))),
    }
}

/// Sends the message to bacnetio; its answer as one line, `None` when it has none to give.
async fn relay(
    line: &str,
    web_port: u16,
    data_dir: Option<&Path>,
    address: &mut Option<SocketAddr>,
) -> anyhow::Result<Option<String>> {
    if address.is_none() {
        *address = Some(find_or_start(web_port, data_dir).await?);
    }
    let target = address.expect("set above");
    let (status, body) = match post(target, "/mcp", line).await {
        Ok(answer) => answer,
        Err(error) => {
            // bacnetio was closed meanwhile: look again on the next message
            *address = None;
            return Err(anyhow!(
                "cannot reach bacnetio at http://{target}/: {error:#}. Start bacnetio, or try again."
            ));
        }
    };
    if body.trim().is_empty() {
        return Ok(None);
    }
    if status != 200 {
        return Err(anyhow!(
            "bacnetio answered with status {status}: {}",
            body.trim()
        ));
    }
    let answer: Value = serde_json::from_str(&body).context("bacnetio's answer is not JSON")?;
    Ok(Some(answer.to_string()))
}

fn error_line(id: Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}

/// The running bacnetio: the one that serves the data folder, else the one on `web_port`; if none
/// answers, one is started and waited for.
async fn find_or_start(web_port: u16, data_dir: Option<&Path>) -> anyhow::Result<SocketAddr> {
    if let Some(address) = find(web_port, data_dir).await {
        return Ok(address);
    }
    eprintln!("bacnetio mcp: no bacnetio is running; starting one without a window ...");
    start(web_port, data_dir).context("cannot start bacnetio")?;
    let deadline = tokio::time::Instant::now() + START_WAIT;
    while tokio::time::Instant::now() < deadline {
        tokio::time::sleep(START_POLL).await;
        if let Some(address) = find(web_port, data_dir).await {
            return Ok(address);
        }
    }
    Err(anyhow!(
        "bacnetio was started but did not answer within {} seconds",
        START_WAIT.as_secs()
    ))
}

async fn find(web_port: u16, data_dir: Option<&Path>) -> Option<SocketAddr> {
    if let Some(dir) = data_dir
        && let Some(address) = already_running(dir).await
    {
        return Some(address);
    }
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, web_port));
    is_bacnetio(address).await.then_some(address)
}

/// Starts this program as a bacnetio without a window that goes on after the bridge ends.
fn start(web_port: u16, data_dir: Option<&Path>) -> std::io::Result<()> {
    let mut command = std::process::Command::new(std::env::current_exe()?);
    command
        .arg("--no-browser")
        .args(["--web-port", &web_port.to_string()]);
    if let Some(dir) = data_dir {
        command.arg("--data-dir").arg(dir);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    command.spawn().map(drop)
}

#[cfg(unix)]
fn detach(command: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    // its own process group: closing the AI program's terminal does not stop it
    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
}

/// One HTTP/1.1 POST with a JSON body to bacnetio: the status and the body of the answer. The
/// `Host` is the server's own address, which its guard (server/guard.rs) demands.
pub async fn post(address: SocketAddr, path: &str, body: &str) -> anyhow::Result<(u16, String)> {
    let mut stream = TcpStream::connect(address).await?;
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\n\
         Accept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        address.port(),
        body.len()
    );
    stream.write_all(request.as_bytes()).await?;
    let mut answer = Vec::new();
    BufReader::new(stream).read_to_end(&mut answer).await?;
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer
        .split_once("\r\n\r\n")
        .ok_or_else(|| anyhow!("no HTTP answer"))?;
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| anyhow!("no HTTP status"))?;
    Ok((status, body.to_string()))
}
