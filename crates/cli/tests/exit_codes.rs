//! M1 test 7 (process level): exact exit codes 0, 1, 2 and zero-config
//! read-only behavior of the real binary.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Fx, code, json};

#[test]
fn clean_project_exits_0() {
    let fx = Fx::new();
    fx.write(fx.repo.join("AGENTS.md"), "Be concise.\n");
    let out = fx.run(&["check", "--agent", "codex", "--project", &fx.repo_arg()]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stdout));
    let out = fx.run(&["inspect", "--project", &fx.repo_arg()]);
    assert_eq!(code(&out), 0);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("est. tokens") && text.contains("~est."),
        "{text}"
    );
}

#[test]
fn findings_exit_1() {
    let fx = Fx::new();
    let key = format!("{}{}", "AKIA", "QWERTYUIOPASDFGH");
    fx.write(fx.repo.join("AGENTS.md"), &format!("aws {key}\n"));
    let out = fx.run(&["check", "--agent", "codex", "--format", "json"]);
    assert_eq!(code(&out), 1);
    let v = json(&out);
    assert_eq!(v["ok"], false);
    assert_eq!(v["findings"][0]["code"], "secret.aws_access_key");
    assert!(!String::from_utf8_lossy(&out.stdout).contains(&key));
}

#[test]
fn invalid_input_and_config_exit_2() {
    let fx = Fx::new();
    assert_eq!(code(&fx.run(&["inspect", "--bogus-flag"])), 2);
    assert_eq!(code(&fx.run(&["inspect", "--agent", "nope"])), 2);
    assert_eq!(code(&fx.run(&["check", "--project", "does/not/exist"])), 2);
    assert_eq!(
        code(&fx.run(&["inspect", "--include-unmanaged", "maybe"])),
        2
    );
    fx.write(
        fx.cfg.join("store/manifest.toml"),
        "schema_version = 1\n[[broken\n",
    );
    let out = fx.run(&["check"]);
    assert_eq!(code(&out), 2);
    assert!(String::from_utf8_lossy(&out.stderr).contains("manifest.toml"));
    fx.write(fx.cfg.join("store/manifest.toml"), "schema_version = 9\n");
    let out = fx.run(&["inspect"]);
    assert_eq!(code(&out), 2);
    assert!(String::from_utf8_lossy(&out.stderr).contains("unsupported schema_version 9"));
}

#[test]
fn read_only_commands_never_create_config() {
    let fx = Fx::new();
    fx.write(fx.repo.join("CLAUDE.md"), "rules\n");
    for args in [
        vec!["inspect"],
        vec!["inspect", "--format", "json"],
        vec!["inspect", "--list-adapters"],
        vec!["inspect", "--explain", "CLAUDE.md", "--agent", "claude"],
        vec!["check"],
    ] {
        let out = fx.run(&args);
        assert!(
            code(&out) <= 1,
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert!(!fx.cfg.exists());
}

#[test]
fn list_adapters_and_explain_json() {
    let fx = Fx::new();
    fx.write(
        fx.cfg.join("adapters.d/team.patch.toml"),
        "schema_version = 1\ntarget_agent = \"claude\"\nadd_project_files = [\"TEAM.md\"]\n",
    );
    let v = json(&fx.run(&["inspect", "--list-adapters", "--format", "json"]));
    let ids: Vec<&str> = v["adapters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["claude", "codex", "antigravity"]);
    assert_eq!(v["adapters"][0]["patches"][0], "team.patch.toml");
    assert_eq!(v["adapters"][1]["limits"]["project_total_max_bytes"], 32768);

    fx.write(fx.repo.join("TEAM.md"), "team\n");
    let v = json(&fx.run(&[
        "inspect",
        "--explain",
        "TEAM.md",
        "--agent",
        "claude",
        "--format",
        "json",
    ]));
    assert_eq!(v["status"], "loaded");
    assert_eq!(v["entry"]["origin"], "repo_committed");
}
