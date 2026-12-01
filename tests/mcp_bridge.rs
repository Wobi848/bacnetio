//! `bacnetio mcp` (docs/concept-ai.md): the built program as an AI program starts it, with piped
//! stdin and stdout, against a bacnetio it finds running and against none, which it starts.

use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use bacnetio::mcp_bridge::post;
use bacnetio::server::is_bacnetio;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child as AsyncChild, ChildStdin, ChildStdout, Command as AsyncCommand};

const PROGRAM: &str = env!("CARGO_BIN_EXE_bacnetio");

fn free_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn data_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("bacnetio-bridge-{name}-{}", std::process::id()));
    // left over from an aborted run
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// A bacnetio on `port`, ended with the test.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn wait_until_answers(address: SocketAddr) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !is_bacnetio(address).await {
        assert!(Instant::now() < deadline, "bacnetio does not answer");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn switch_ai_access_on(address: SocketAddr) {
    let (status, body) = post(address, "/api/ai-access", r#"{"on":true}"#)
        .await
        .unwrap();
    assert_eq!(status, 200, "{body}");
}

/// The bridge, with the lines it prints.
struct Bridge {
    child: AsyncChild,
    stdin: ChildStdin,
    lines: tokio::io::Lines<BufReader<ChildStdout>>,
}

impl Bridge {
    fn start(port: u16, dir: &PathBuf) -> Bridge {
        let mut child = AsyncCommand::new(PROGRAM)
            .args(["mcp", "--web-port", &port.to_string(), "--data-dir"])
            .arg(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        Bridge {
            child,
            stdin,
            lines,
        }
    }

    async fn send(&mut self, message: Value) {
        self.stdin
            .write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn line(&mut self) -> Value {
        let line = tokio::time::timeout(Duration::from_secs(30), self.lines.next_line())
            .await
            .expect("no answer")
            .unwrap()
            .expect("the bridge ended");
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("not a protocol line: {line}"))
    }

    async fn ask(&mut self, id: u32, method: &str, params: Value) -> Value {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;
        let answer = self.line().await;
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }
}

/// Ends the bacnetio the bridge started, which belongs to no test process.
fn stop_started(dir: &PathBuf, address: SocketAddr) {
    // the program has no stop command; find it by the port it listens on
    let _ = Command::new("pkill")
        .args(["-f", "--", &format!("--web-port {} ", address.port())])
        .status();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn the_bridge_forwards_to_the_running_bacnetio() {
    let port = free_port();
    let dir = data_dir("running");
    let server = Command::new(PROGRAM)
        .args([
            "--no-browser",
            "--web-port",
            &port.to_string(),
            "--data-dir",
        ])
        .arg(&dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let _server = Running(server);
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    wait_until_answers(address).await;
    switch_ai_access_on(address).await;

    let mut bridge = Bridge::start(port, &dir);
    let answer = bridge
        .ask(
            1,
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }),
        )
        .await;
    assert_eq!(
        answer["result"]["protocolVersion"], "2025-06-18",
        "{answer}"
    );
    // a notification gets no line: the next line is the answer to the next request
    bridge
        .send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await;
    let answer = bridge.ask(2, "tools/list", json!({})).await;
    let names: Vec<&str> = answer["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(
        names.contains(&"status") && names.contains(&"devices"),
        "{names:?}"
    );
    let answer = bridge
        .ask(
            3,
            "tools/call",
            json!({ "name": "status", "arguments": {} }),
        )
        .await;
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    let status: Value =
        serde_json::from_str(answer["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(status["version"], env!("CARGO_PKG_VERSION"), "{status}");

    drop(bridge.stdin);
    assert!(bridge.child.wait().await.unwrap().success());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_bridge_starts_a_bacnetio_when_none_runs() {
    let port = free_port();
    let dir = data_dir("started");
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    assert!(!is_bacnetio(address).await);

    let mut bridge = Bridge::start(port, &dir);
    let answer = bridge.ask(1, "tools/list", json!({})).await;
    // it answers, and as AI access is off, in words how to switch it on
    assert!(
        answer["error"].is_object() || answer["result"].is_object(),
        "{answer}"
    );
    assert!(is_bacnetio(address).await, "the bridge started no bacnetio");

    drop(bridge.stdin);
    assert!(bridge.child.wait().await.unwrap().success());
    // it keeps running after the bridge
    assert!(is_bacnetio(address).await);
    stop_started(&dir, address);
}
