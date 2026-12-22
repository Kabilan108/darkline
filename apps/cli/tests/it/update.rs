//! `update`: its flags and output schema, its answer when the release service can't be reached,
//! and that neither `mcp` nor `batch` ever runs it (a security check: what a document or a prompt
//! asks for must never replace the program).

use crate::common::*;
use std::process::Command;

#[test]
fn update_checks_and_is_never_a_tool_or_a_job() {
    let help = ok(&["update", "--help"]);
    assert!(help.contains("--check") && help.contains("--channel"), "{help}");
    let commands = json(&["commands"]);
    let update = commands["commands"].as_array().unwrap().iter().find(|c| c["name"] == "update").expect("update is listed");
    assert_eq!(update["outputs"], serde_json::json!(["reader.update/1"]));
    let schema = json(&["schema", "update"]);
    for field in ["current", "latest", "channel", "up_to_date", "updated"] {
        assert!(schema["properties"][field].is_object(), "{field} in {schema}");
    }

    // No release service there (loopback, refused at once): a structured error, nothing replaced.
    let dir = tmp("update-offline");
    let o = Command::new(bin()).args(["update", "--check", "--json"]).env("READER_RELEASE_BASE_URL", "https://127.0.0.1:9").env("TMPDIR", &dir).env("TEMP", &dir).env("TMP", &dir).output().unwrap();
    assert_eq!(o.status.code(), Some(6), "{}", String::from_utf8_lossy(&o.stderr));
    let stderr = String::from_utf8(o.stderr).unwrap();
    let error: serde_json::Value = serde_json::from_str(stderr.lines().last().unwrap()).unwrap();
    assert_eq!(error["schema"], "reader.error/1");
    assert_eq!(error["error"]["code"], "network");
    assert!(o.stdout.is_empty());
    // Its download folder goes with it.
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

    // Not over MCP: neither listed nor callable.
    let msgs = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"update","arguments":{}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"update","arguments":{"check":true}}}"#,
    ]
    .join("\n");
    let o = run_stdin(&["mcp", "--root", dir.to_str().unwrap()], format!("{msgs}\n").as_bytes());
    let replies: Vec<serde_json::Value> = String::from_utf8(o.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let by_id = |id: i64| replies.iter().find(|r| r["id"] == id).unwrap().clone();
    let tools = by_id(2)["result"]["tools"].as_array().unwrap().clone();
    assert!(!tools.is_empty() && !tools.iter().any(|t| t["name"] == "update"));
    for id in [3, 4] {
        let r = by_id(id);
        assert!(r["result"]["isError"] == true || r["error"].is_object(), "{r}");
        assert!(r.to_string().contains("no tool called `update`"), "{r}");
    }

    // Not as a batch job.
    let o = run_stdin(&["batch"], b"{\"id\": 1, \"args\": [\"update\", \"--check\"]}\n");
    let result: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_ne!(result["exit"], 0, "{result}");
    assert!(result.to_string().contains("run it directly"), "{result}");
}