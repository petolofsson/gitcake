#[path = "../../tests/support/mod.rs"]
mod support;
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

struct Client {
    child: Child,
    replies: mpsc::Receiver<String>,
    id: usize,
}

impl Drop for Client {
    fn drop(&mut self) {
        // EOF allows the server to flush its output and LLVM profile on exit.
        drop(self.child.stdin.take());
        for _ in 0..200 {
            if let Ok(Some(status)) = self.child.try_wait() {
                if !std::thread::panicking() {
                    assert!(status.success(), "MCP server exited with {status}");
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill(); // May have exited while we waited.
        let _ = self.child.wait(); // Best effort cleanup on timeout.
        if !std::thread::panicking() {
            panic!("MCP server failed to stop on EOF");
        }
    }
}

impl Client {
    fn connect(dir: &std::path::Path) -> Self {
        let mut child =
            support::isolated(&mut Command::new(env!("CARGO_BIN_EXE_gitcake-mcp")), dir)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        let (tx, replies) = mpsc::channel();
        std::thread::spawn(move || {
            for line in reader.lines() {
                if tx.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        let mut client = Self {
            child,
            replies,
            id: 0,
        };
        let reply = client.request(
            "initialize",
            json!({
                "protocolVersion":"2025-03-26",
                "capabilities":{},
                "clientInfo":{"name":"fixture","version":"1"}
            }),
        );
        assert!(
            reply["result"]["capabilities"]["tools"].is_object(),
            "{reply}"
        );
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        client
    }
    fn send(&mut self, msg: Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{msg}").unwrap();
    }
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params}));
        let line = self.replies.recv_timeout(Duration::from_secs(10)).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], self.id, "{reply}");
        reply
    }
    fn call(&mut self, name: &str, args: Value) -> Value {
        self.request("tools/call", json!({"name":name,"arguments":args}))
    }
    fn ok(&mut self, name: &str, args: Value) -> String {
        let r = self.call(name, args);
        assert!(
            r["error"].is_null() && r["result"]["isError"] != true,
            "{r}"
        );
        r["result"]["content"][0]["text"].as_str().unwrap().into()
    }
    fn data(&mut self, name: &str, args: Value) -> Value {
        serde_json::from_str(&self.ok(name, args)).unwrap()
    }
}

#[test]
fn real_mcp_session() {
    let tmp = support::fixture();
    let mut c = Client::connect(tmp.path());
    let tools = c.request("tools/list", json!({}));
    assert!(tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "edit_slice"));
    let task = c.data("create_slice", json!({"title":"example","priority":"low"}));
    assert_eq!(task["owner"], "alice");
    let id = &task["id"];
    let args = json!({"id":id});
    let updated = c.data(
        "edit_slice",
        json!({"id":id,"ai_flagged":true,"description":"hello"}),
    );
    assert_eq!(updated["ai_flagged"], true);
    c.ok("start_slice", args.clone());
    assert_eq!(
        c.data("list_slices", json!({"status":"in-progress"}))[0]["id"],
        *id
    );
    c.ok("done_slice", args.clone());
    c.ok("assign_slice", json!({"id":id,"username":"bob"}));
    assert!(c.ok("list_users", json!({})).contains("bob"));
    assert_eq!(c.data("get_slice", args)["status"], "done");
}

#[test]
fn invalid_requests_leave_server_usable() {
    let tmp = support::fixture();
    let mut c = Client::connect(tmp.path());
    for (name, args) in [
        ("create_slice", json!({"title":"x","priority":"bad"})),
        ("list_slices", json!({"status":"bad"})),
        ("get_slice", json!({"id":"missing"})),
        ("sync", json!({})),
    ] {
        let r = c.call(name, args);
        assert!(
            r["error"].is_object() || r["result"]["isError"] == true,
            "{r}"
        );
    }
    assert_eq!(c.data("list_slices", json!({})), json!([]));
}

#[test]
fn invalid_config_fails_before_serving_and_preserves_input() {
    let dir = support::fixture();
    let config = support::config_file(dir.path());
    std::fs::write(&config, "invalid = [").unwrap();
    let out = support::isolated(
        &mut Command::new(env!("CARGO_BIN_EXE_gitcake-mcp")),
        dir.path(),
    )
    .stdin(Stdio::null())
    .output()
    .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("config.toml"));
    assert_eq!(std::fs::read_to_string(config).unwrap(), "invalid = [");
}
