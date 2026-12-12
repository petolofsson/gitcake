#[path = "../../tests/support/mod.rs"]
mod support;
use serde_json::Value;
use std::{path::Path, process::Command};

fn run(repo: &Path, args: &[&str], code: i32) -> String {
    let out = support::isolated(&mut Command::new(env!("CARGO_BIN_EXE_gitcake")), repo)
        .arg("--repo")
        .arg(repo)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
    String::from_utf8(if code == 0 { out.stdout } else { out.stderr }).unwrap()
}
fn json(repo: &Path, args: &[&str]) -> Value {
    serde_json::from_str(&run(repo, args, 0)).unwrap()
}
#[test]
fn cli_lifecycle_and_patch_semantics() {
    let tmp = support::fixture();
    let p = tmp.path();
    let out = run(
        p,
        &["create", "fix ☕", "--type", "bug", "--parent", "abc"],
        0,
    );
    let id = out.trim().strip_prefix("created ").unwrap();
    let show = || json(p, &["show", id, "--json"]);
    assert_eq!(show()["title"], "fix ☕");
    assert_eq!(show()["task_type"], "bug");
    run(
        p,
        &[
            "set",
            id,
            "--description",
            "notes",
            "--block",
            "--order",
            "2",
        ],
        0,
    );
    assert_eq!(show()["ai_flagged"], true);
    assert_eq!(show()["parent_id"], "abc");
    run(
        p,
        &["set", id, "--description", "", "--parent", "", "--unblock"],
        0,
    );
    assert!(show()["description"].is_null() && show()["parent_id"].is_null());
    run(p, &["start", id], 0);
    assert_eq!(show()["status"], "in-progress");
    run(p, &["done", id], 0);
    assert_eq!(
        json(p, &["list", "--json", "--status", "done"])[0]["id"],
        id
    );
    assert!(run(p, &["show", id], 0).contains("fix ☕"));
    run(p, &["assign", id, "--to", "bob"], 0);
    assert_eq!(show()["owner"], "bob");
    run(p, &["delete", id], 0);
    assert!(run(p, &["show", id], 1).contains("not found"));
}

#[test]
fn cli_rejects_bad_options_and_missing_remote() {
    let tmp = support::fixture();
    let p = tmp.path();
    assert!(run(p, &["set", "abc", "--block", "--unblock"], 1).contains("exclusive"));
    assert!(run(p, &["set", "abc"], 1).contains("one field"));
    assert!(run(p, &["create", "test", "--priority", "invalid"], 2).contains("invalid"));
    assert!(run(p, &["sync"], 1).contains("Git error"));
    assert_eq!(
        json(p, &["list", "--backlog", "--json"]),
        serde_json::json!([])
    );
}

#[test]
fn broken_markdown_does_not_corrupt_json_stdout() {
    let tmp = support::fixture();
    let p = tmp.path();
    run(p, &["create", "good"], 0);
    std::fs::write(p.join("tasks/bad.md"), "broken").unwrap();
    let out = support::isolated(&mut Command::new(env!("CARGO_BIN_EXE_gitcake")), p)
        .args(["list", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap()[0]["title"],
        "good"
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("bad.md"));
}
