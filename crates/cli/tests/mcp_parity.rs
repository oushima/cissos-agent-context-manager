//! M1 test 8: CLI ↔ MCP parity over the real stdio transport, and stdout
//! hygiene (only JSON-RPC frames).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use common::{Fx, code, json};
use serde_json::{Value, json};

struct McpClient {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    seen: Vec<String>,
}

impl McpClient {
    fn spawn(fx: &Fx) -> Self {
        let mut child = fx
            .cmd()
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            stdin,
            lines: rx,
            seen: Vec::new(),
        }
    }

    fn send(&mut self, msg: &Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{msg}").unwrap();
        stdin.flush().unwrap();
    }

    fn response(&mut self, id: u64) -> Value {
        loop {
            let line = self
                .lines
                .recv_timeout(Duration::from_secs(30))
                .expect("timed out waiting for an MCP response");
            self.seen.push(line.clone());
            let v: Value = serde_json::from_str(&line).expect("stdout line is not JSON");
            if v["id"] == id {
                return v;
            }
        }
    }

    fn call(&mut self, id: u64, name: &str, args: &Value) -> Value {
        self.send(&json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}}));
        let resp = self.response(id);
        assert_ne!(resp["result"]["isError"], true, "{resp}");
        let text = resp["result"]["content"][0]["text"]
            .as_str()
            .expect("text content");
        serde_json::from_str(text).unwrap()
    }

    fn finish(mut self) -> Vec<String> {
        drop(self.stdin.take());
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            if self.child.try_wait().unwrap().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        while let Ok(line) = self.lines.recv_timeout(Duration::from_millis(200)) {
            self.seen.push(line);
        }
        self.seen
    }
}

fn fixture() -> Fx {
    let fx = Fx::new();
    fx.write(fx.home.join(".claude/CLAUDE.md"), "Shared rule.\n");
    fx.write(fx.home.join(".codex/AGENTS.md"), "Shared rule.\n");
    fx.write(fx.repo.join("AGENTS.md"), "Project rules @[x](docs/x.md)\n");
    fx.write(fx.repo.join("docs/x.md"), "included\n");
    fx.write(fx.repo.join("CLAUDE.md"), "@AGENTS.md\n");
    fx.write(
        fx.home.join(".agents/skills/demo/SKILL.md"),
        "---\nname: demo\ndescription: demo skill\n---\nbody\n",
    );
    let home_path = format!("/{}/{}/x", "Users", "someone");
    fx.write(
        fx.repo.join(".agents/rules/local.md"),
        &format!("see {home_path}\n"),
    );
    fx
}

#[test]
fn mcp_tools_match_cli_json_exactly_and_stdout_is_pure_jsonrpc() {
    let fx = fixture();
    let repo = fx.repo_arg();

    let cli_inspect = json(&fx.run(&[
        "inspect",
        "--format",
        "json",
        "--compact",
        "--project",
        &repo,
    ]));
    let cli_check_out = fx.run(&["check", "--format", "json", "--project", &repo]);
    assert_eq!(code(&cli_check_out), 1, "fixture has a home-path finding");
    let cli_check = json(&cli_check_out);

    let mut mcp = McpClient::spawn(&fx);
    mcp.send(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"parity-test","version":"0"}}}));
    let init = mcp.response(1);
    assert_eq!(init["result"]["serverInfo"]["name"], "cissos");
    mcp.send(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}));

    mcp.send(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
    let list = mcp.response(2);
    let tools = list["result"]["tools"].as_array().unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "adopt_rules",
            "apply_changes",
            "archive_chat",
            "check_context",
            "configure_sync_remote",
            "create_profile",
            "delete_all_chats",
            "delete_backups",
            "delete_chat",
            "delete_context_entries",
            "diff_entry",
            "explain_entry",
            "get_chat",
            "get_chat_prefs",
            "inspect_context",
            "list_adapters",
            "list_backups",
            "list_chat_providers",
            "list_chats",
            "list_context_history",
            "list_profiles",
            "list_projects",
            "plan_changes",
            "preview_markdown",
            "pull_entry",
            "read_backup_file",
            "read_context_file",
            "read_context_snapshot",
            "read_store_file",
            "restore_context_snapshot",
            "run_chat_prompt",
            "set_chat_prefs",
            "set_entry_source",
            "sync_status",
            "sync_store",
            "write_context_file",
            "write_store_file",
        ]
    );
    let read_only = [
        "check_context",
        "diff_entry",
        "explain_entry",
        "get_chat",
        "get_chat_prefs",
        "inspect_context",
        "list_adapters",
        "list_backups",
        "list_chat_providers",
        "list_chats",
        "list_context_history",
        "list_profiles",
        "list_projects",
        "plan_changes",
        "preview_markdown",
        "read_backup_file",
        "read_context_file",
        "read_context_snapshot",
        "read_store_file",
        "sync_status",
    ];
    for t in tools {
        let name = t["name"].as_str().unwrap();
        if read_only.contains(&name) {
            assert_eq!(
                t["annotations"]["readOnlyHint"], true,
                "expected readOnlyHint=true for {name}"
            );
            assert_eq!(
                t["annotations"]["destructiveHint"], false,
                "expected destructiveHint=false for {name}"
            );
            assert_eq!(
                t["annotations"]["idempotentHint"], true,
                "expected idempotentHint=true for {name}"
            );
        } else {
            assert_eq!(
                t["annotations"]["readOnlyHint"], false,
                "expected readOnlyHint=false for {name}"
            );
        }
    }

    let mcp_inspect = mcp.call(3, "inspect_context", &json!({"project_path": repo}));
    let mcp_check = mcp.call(4, "check_context", &json!({"project_path": repo}));
    let mcp_adapters = mcp.call(5, "list_adapters", &json!({}));
    let explain = mcp.call(
        6,
        "explain_entry",
        &json!({"project_path": repo, "agent": "codex", "target_path": "AGENTS.md"}),
    );

    mcp.send(
        &json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{
        "name":"inspect_context","arguments":{"project_path":"relative/path"}}}),
    );
    let rejected = mcp.response(7);
    assert!(
        rejected.get("error").is_some(),
        "relative project_path must be rejected: {rejected}"
    );

    let lines = mcp.finish();

    assert_eq!(mcp_inspect, cli_inspect, "inspect parity");
    assert_eq!(mcp_check, cli_check, "check parity");
    assert_eq!(mcp_check["summary"], cli_check["summary"]);
    let cli_adapters = json(&fx.run(&["inspect", "--list-adapters", "--format", "json"]));
    assert_eq!(mcp_adapters, cli_adapters, "list_adapters parity");
    assert_eq!(explain["status"], "loaded");

    assert_ne!(lines, Vec::<String>::new());
    for line in &lines {
        let v: Value = serde_json::from_str(line)
            .unwrap_or_else(|e| unreachable!("non-JSON on stdout ({e}): {line}"));
        assert_eq!(v["jsonrpc"], "2.0", "not a JSON-RPC frame: {line}");
    }
}

#[test]
fn mcp_respects_max_entries_and_compact_projection() {
    let fx = fixture();
    let mut mcp = McpClient::spawn(&fx);
    mcp.send(
        &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
    );
    mcp.response(1);
    mcp.send(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    let v = mcp.call(
        2,
        "inspect_context",
        &json!({"project_path": fx.repo_arg(), "agent": "codex", "max_entries": 1}),
    );
    mcp.finish();
    let agent = &v["agents"][0];
    assert_eq!(agent["entries"].as_array().unwrap().len(), 1);
    assert!(agent["entries_omitted"].as_u64().unwrap() >= 1);
    assert!(
        agent["entries"][0].get("content_sha256").is_none(),
        "compact output omits hashes"
    );
}
