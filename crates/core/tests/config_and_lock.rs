//! Zero-config behavior, config validation, and lock-based sync states.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cissos_core::hash::sha256_text_lf;
use cissos_core::{CoreError, Origin, Session, SyncState};
use common::{Fx, find, path_str};

#[test]
fn zero_config_creates_no_files() {
    let fx = Fx::new();
    fx.write(fx.repo.join("AGENTS.md"), "rules\n");
    let r = fx.inspect("codex", &fx.repo);
    assert_eq!(r.entries.len(), 1);
    let _ = fx.check("all", &fx.repo);
    let _ = fx.session().list_adapters();
    assert!(
        !fx.cfg.exists(),
        "read-only commands must not create the config dir"
    );
}

#[test]
fn malformed_or_unsupported_config_is_exit_code_2() {
    let fx = Fx::new();
    let manifest = fx.write(
        fx.cfg.join("store/manifest.toml"),
        "schema_version = 1\n[defaults\n",
    );
    let err = Session::load(fx.env()).unwrap_err();
    assert_eq!(err.exit_code(), 2);

    fx.write(&manifest, "schema_version = 2\n");
    assert!(matches!(
        Session::load(fx.env()).unwrap_err(),
        CoreError::UnsupportedSchema { found: 2, .. }
    ));

    fx.write(
        &manifest,
        "schema_version = 1\n[defaults]\nagents = [\"nope\"]\n",
    );
    assert_eq!(Session::load(fx.env()).unwrap_err().exit_code(), 2);

    std::fs::remove_file(&manifest).unwrap();
    fx.write(
        fx.cfg.join("machine.toml"),
        "schema_version = 1\nsurprise = true\n",
    );
    assert_eq!(Session::load(fx.env()).unwrap_err().exit_code(), 2);

    fx.write(
        fx.cfg.join("machine.toml"),
        "schema_version = 1\nactive_profile = \"work\"\n",
    );
    fx.write(
        fx.cfg.join("lock.json"),
        "{\"schema_version\": 1, \"entries\": 5}",
    );
    assert_eq!(Session::load(fx.env()).unwrap_err().exit_code(), 2);
}

#[test]
fn custom_store_path_and_valid_manifest_load() {
    let fx = Fx::new();
    let store = fx.home.join("my-store");
    fx.write(
        fx.cfg.join("machine.toml"),
        "schema_version = 1\nstore_path = \"~/my-store\"\nworkspace_roots = [\"~/Code\"]\n[git]\ngpg_sign = false\n",
    );
    fx.write(
        store.join("manifest.toml"),
        "schema_version = 1\n[defaults]\nagents = [\"codex\"]\nprofile = \"personal\"\n[profiles.personal]\ninclude_rules = [\"*\"]\n[budgets]\nwarn_total_est_tokens = 15000\n",
    );
    let s = fx.session();
    assert_eq!(s.config().store_path, store);
    let ids = s
        .selected_agents(&cissos_core::AgentSelection::All)
        .unwrap();
    assert_eq!(
        ids.iter()
            .map(cissos_core::AgentId::as_str)
            .collect::<Vec<_>>(),
        ["codex"]
    );
}

fn write_lock(fx: &Fx, entries: &str) {
    fx.write(
        fx.cfg.join("lock.json"),
        &format!("{{\"schema_version\": 1, \"generated_at\": \"2026-01-01T00:00:00Z\", \"entries\": {{{entries}}}}}"),
    );
}

#[test]
fn lock_entries_drive_verified_drifted_and_missing() {
    let fx = Fx::new();
    let target = fx.write(fx.repo.join("AGENTS.md"), "managed rules\n");
    let missing = fx.repo.join("svc/AGENTS.md");
    let sha = sha256_text_lf("managed rules\r\n");
    write_lock(
        &fx,
        &format!(
            "\"{}\": {{\"agent\": \"codex\", \"kind\": \"file_compiled\", \"source_ids\": [\"r\"], \"content_sha256\": \"{sha}\"}}, \"{}\": {{\"agent\": \"codex\", \"kind\": \"file_1to1\", \"content_sha256\": \"{sha}\"}}",
            path_str(&target),
            path_str(&missing)
        ),
    );
    let r = fx.inspect("codex", &fx.repo);
    let e = find(&r, &target);
    assert_eq!(
        (e.origin, e.sync_state),
        (Origin::CentralManaged, SyncState::Verified)
    );
    let m = find(&r, &missing);
    assert_eq!(
        (m.origin, m.sync_state, m.bytes),
        (Origin::CentralManaged, SyncState::Missing, 0)
    );

    fx.write(&target, "edited by hand\n");
    let r = fx.inspect("codex", &fx.repo);
    assert_eq!(find(&r, &target).sync_state, SyncState::Drifted);
}

#[test]
fn fenced_block_hash_ignores_text_outside_the_fence() {
    let fx = Fx::new();
    let payload = "rule one\nrule two";
    let body = format!(
        "my notes\n<!-- cissos:begin id=\"global-rules\" -->\n{payload}\n<!-- cissos:end id=\"global-rules\" -->\n"
    );
    let target = fx.write(fx.home.join(".claude/CLAUDE.md"), &body);
    let sha = cissos_core::hash::sha256_bytes(payload.as_bytes());
    write_lock(
        &fx,
        &format!(
            "\"{}\": {{\"agent\": \"claude\", \"kind\": \"fenced_block\", \"content_sha256\": \"{sha}\", \"fence_id\": \"global-rules\"}}",
            path_str(&target)
        ),
    );
    assert_eq!(
        find(&fx.inspect("claude", &fx.repo), &target).sync_state,
        SyncState::Verified
    );

    fx.write(&target, &format!("edited outside\n{body}more user text\n"));
    assert_eq!(
        find(&fx.inspect("claude", &fx.repo), &target).sync_state,
        SyncState::Verified
    );

    fx.write(&target, &body.replace("rule two", "rule 2"));
    assert_eq!(
        find(&fx.inspect("claude", &fx.repo), &target).sync_state,
        SyncState::Drifted
    );
}

#[test]
fn explain_reports_precedence_include_chain_and_budget() {
    let fx = Fx::new();
    fx.write(
        fx.home.join(".codex/config.toml"),
        "project_doc_max_bytes = 10\n",
    );
    let over = fx.write(fx.repo.join("AGENTS.override.md"), &"o".repeat(25));
    let agents = fx.write(fx.repo.join("AGENTS.md"), "plain\n");
    let s = fx.session();
    let project = cissos_core::ProjectPath::from_cli(&fx.repo).unwrap();
    let codex: cissos_core::AgentId = "codex".parse().unwrap();

    let ex = s
        .explain(&cissos_core::ExplainRequest::new(
            project.clone(),
            codex.clone(),
            "AGENTS.md",
        ))
        .unwrap();
    assert_eq!(ex.status, "shadowed");
    assert_eq!(ex.precedence.len(), 2);
    assert_eq!(ex.precedence[0].path, path_str(&over));
    assert_eq!(ex.precedence[1].path, path_str(&agents));

    let ex = s
        .explain(&cissos_core::ExplainRequest::new(
            project.clone(),
            codex.clone(),
            &over,
        ))
        .unwrap();
    assert_eq!(ex.status, "truncated");
    let b = ex.budget.unwrap();
    assert_eq!(
        (b.limit, b.used_before, b.entry_size, b.loaded),
        (10, 0, 25, 10)
    );

    let ex = s
        .explain(&cissos_core::ExplainRequest::new(
            project,
            codex,
            "nowhere/x.md",
        ))
        .unwrap();
    assert_eq!(ex.status, "not_discovered");
    assert!(ex.entry.is_none());
}
