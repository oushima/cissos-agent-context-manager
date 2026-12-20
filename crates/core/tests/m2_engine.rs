//! Milestone 2 mandatory test suite: fenced blocks, skill bundles,
//! anti-clobber, adopt round-trip, decoupled Git sync, and lock contention.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::process::Command;

use cissos_core::{AgentSelection, ApplyOptions, CoreError, PlanAction, StateLock, SyncState};
use common::{Fx, find};

fn write_central_rule(fx: &Fx, id: &str, body: &str) {
    fx.write(
        fx.cfg.join(format!("store/rules/{id}.md")),
        &format!(
            "---\nid: {id}\ndescription: {id} rule\nscope: global\nload_mode: always_on\npriority: 100\n---\n{body}"
        ),
    );
}

#[test]
fn fenced_blocks_preserve_outside_detect_drift_and_reject_corrupt() {
    let fx = Fx::new();
    let claude_md = fx.write(fx.home.join(".claude/CLAUDE.md"), "my personal note\n");
    write_central_rule(&fx, "rust", "Use Result.\n");

    let s = fx.session();
    let claude: AgentSelection = "claude".parse().unwrap();
    let report = s.apply(None, &claude, ApplyOptions::default()).unwrap();
    assert_eq!(report.written.len(), 1);

    let after = std::fs::read_to_string(&claude_md).unwrap();
    assert!(after.starts_with("my personal note\n\n<!-- cissos:begin id=\"global-rules\" -->\n"));
    assert!(after.contains("Use Result."));
    assert!(after.ends_with("<!-- cissos:end id=\"global-rules\" -->\n"));

    // Editing outside the fence stays Verified.
    fx.write(&claude_md, &format!("{after}\nadded by /memory\n"));
    let inspected = fx.inspect("claude", &fx.repo);
    assert_eq!(find(&inspected, &claude_md).sync_state, SyncState::Verified);

    // Editing inside the fence triggers Drifted and halts apply (exit 3).
    let drifted = std::fs::read_to_string(&claude_md)
        .unwrap()
        .replace("Use Result.", "Use unwrap.");
    fx.write(&claude_md, &drifted);
    let inspected = fx.inspect("claude", &fx.repo);
    assert_eq!(find(&inspected, &claude_md).sync_state, SyncState::Drifted);

    let err = s.apply(None, &claude, ApplyOptions::default()).unwrap_err();
    assert!(matches!(err, CoreError::Drift { .. }));
    assert_eq!(err.exit_code(), 3);

    // Unclosed fence marker halts with exit code 3 even with force.
    fx.write(
        &claude_md,
        "<!-- cissos:begin id=\"global-rules\" -->\nunclosed\n",
    );
    let err = s
        .apply(
            None,
            &claude,
            ApplyOptions {
                force: true,
                allow_symlink: false,
            },
        )
        .unwrap_err();
    assert!(matches!(err, CoreError::Fence { .. }));
    assert_eq!(err.exit_code(), 3);
}

#[test]
fn skill_bundles_normalize_manifest_preserve_binary_exec_prune_and_reject_symlink() {
    let fx = Fx::new();
    let skill_dir = fx.cfg.join("store/skills/demo");
    fx.write(
        skill_dir.join("SKILL.md"),
        "---\r\nname: demo\r\ndescription: demo skill\r\n---\r\nBody\r\n",
    );
    let script = fx.write(skill_dir.join("scripts/run.sh"), "#!/bin/sh\necho hi\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let bin_bytes: Vec<u8> = vec![
        0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 0x00, 0xff,
    ];
    std::fs::create_dir_all(skill_dir.join("assets")).unwrap();
    std::fs::write(skill_dir.join("assets/icon.bin"), &bin_bytes).unwrap();
    let extra = fx.write(skill_dir.join("references/old.txt"), "remove me\n");

    let s = fx.session();
    let codex: AgentSelection = "codex".parse().unwrap();
    s.apply(None, &codex, ApplyOptions::default()).unwrap();

    let dst = fx.home.join(".agents/skills/demo");
    let dst_md = std::fs::read_to_string(dst.join("SKILL.md")).unwrap();
    assert!(!dst_md.contains('\r'), "SKILL.md must be LF-normalized");
    assert_eq!(
        std::fs::read(dst.join("assets/icon.bin")).unwrap(),
        bin_bytes,
        "binary asset copied verbatim"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dst.join("scripts/run.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "POSIX +x bit preserved");
    }
    assert!(dst.join("references/old.txt").exists());

    // Delete sibling in store -> pruned on next apply.
    std::fs::remove_file(extra).unwrap();
    s.apply(None, &codex, ApplyOptions::default()).unwrap();
    assert!(
        !dst.join("references/old.txt").exists(),
        "deleted sibling pruned"
    );

    // Symlink inside central skill bundle is rejected with exit code 3.
    #[cfg(unix)]
    {
        let outside = fx.write(fx.tmp.path().join("outside.txt"), "secret\n");
        std::os::unix::fs::symlink(outside, skill_dir.join("leak.txt")).unwrap();
        let err = s.apply(None, &codex, ApplyOptions::default()).unwrap_err();
        assert_eq!(err.exit_code(), 3);
    }
}

#[test]
fn anti_clobber_refuses_symlinks_drift_and_keeps_drifted_orphans() {
    let fx = Fx::new();
    fx.write(
        fx.cfg.join("store/manifest.toml"),
        "schema_version = 1\n[defaults]\nagents = [\"codex\", \"antigravity\"]\nprofile = \"personal\"\n[profiles.personal]\ninclude_rules = [\"*\"]\n[profiles.work]\ninclude_rules = [\"keep\"]\n",
    );
    write_central_rule(&fx, "keep", "Keep me.\n");
    write_central_rule(&fx, "drop", "Drop me.\n");

    let s = fx.session();
    let ag: AgentSelection = "antigravity".parse().unwrap();
    s.apply(None, &ag, ApplyOptions::default()).unwrap();

    let drop_target = fx.home.join(".gemini/config/rules/drop.md");
    assert!(drop_target.exists());
    // Drift the orphan before switching profiles: it must NOT be pruned.
    fx.write(&drop_target, "user edited orphan\n");
    let work: cissos_core::ProfileId = "work".parse().unwrap();
    let plan = s.plan(Some(&work), &ag, ApplyOptions::default()).unwrap();
    assert!(plan.items.iter().any(|i| i.action == PlanAction::Blocked));
    let err = s
        .apply(Some(&work), &ag, ApplyOptions::default())
        .unwrap_err();
    assert_eq!(err.exit_code(), 3);
    assert!(drop_target.exists(), "drifted orphan must be kept");

    // Existing symlink target is refused with exit code 3.
    #[cfg(unix)]
    {
        let codex_target = fx.home.join(".codex/AGENTS.md");
        let real = fx.write(fx.tmp.path().join("real.md"), "real\n");
        std::fs::create_dir_all(codex_target.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(real, &codex_target).unwrap();
        let err = s
            .apply(None, &"codex".parse().unwrap(), ApplyOptions::default())
            .unwrap_err();
        assert_eq!(err.exit_code(), 3);
    }
}

#[test]
fn adopt_dry_run_is_readonly_and_apply_creates_backup_and_verifies() {
    let fx = Fx::new();
    let codex_global = fx.write(fx.home.join(".codex/AGENTS.md"), "My codex rules.\n");
    fx.write(
        fx.home.join(".codex/skills/helper/SKILL.md"),
        "---\nname: helper\ndescription: helps\n---\nDo helpful things.\n",
    );

    let s = fx.session();
    let codex: AgentSelection = "codex".parse().unwrap();
    let dry = s.adopt(&codex, None, false).unwrap();
    assert!(!dry.applied);
    assert!(dry.backup_dir.is_none());
    assert_eq!(dry.items.len(), 2);
    assert!(
        !fx.cfg.exists(),
        "dry-run must not create config dir or store"
    );

    let applied = s.adopt(&codex, None, true).unwrap();
    assert!(applied.applied);
    let backup = std::path::PathBuf::from(applied.backup_dir.unwrap());
    assert!(backup.join("codex/AGENTS.md").exists());
    assert!(fx.cfg.join("store/rules/codex-global.md").exists());
    assert!(fx.cfg.join("store/skills/helper/SKILL.md").exists());
    assert!(fx.cfg.join("lock.json").exists());

    let inspected = fx.inspect("codex", &fx.repo);
    assert_eq!(
        find(&inspected, &codex_global).sync_state,
        SyncState::Verified
    );
}

fn git_cmd(dir: &std::path::Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn decoupled_git_sync_pushes_blocks_secrets_and_handles_conflicts() {
    let fx = Fx::new();
    let remote = fx.tmp.path().join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git_cmd(&remote, &["init", "--bare", "-b", "main"]);

    let store = fx.cfg.join("store");
    std::fs::create_dir_all(&store).unwrap();
    git_cmd(&store, &["init", "-b", "main"]);
    git_cmd(&store, &["config", "user.name", "Test"]);
    git_cmd(&store, &["config", "user.email", "test@example.invalid"]);
    git_cmd(
        &store,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    write_central_rule(&fx, "base", "Line 1\n");

    let s = fx.session();
    let res = s.sync(false, Some("initial")).unwrap();
    assert!(res.committed && res.pushed);
    assert_eq!(res.status.label, "synced");

    // Secret in staged rule blocks commit with exit code 3.
    let token = format!("{}{}", "AKIA", "ABCDEFGHIJKLMNOP");
    write_central_rule(&fx, "bad", &format!("key = {token}\n"));
    let err = s.sync(false, Some("should fail")).unwrap_err();
    assert!(matches!(err, CoreError::SecretGate { .. }));
    assert_eq!(err.exit_code(), 3);
    std::fs::remove_file(store.join("rules/bad.md")).unwrap();

    // Clone into a second working copy and push a conflicting edit to base.md.
    let peer = fx.tmp.path().join("peer");
    git_cmd(
        fx.tmp.path(),
        &["clone", remote.to_str().unwrap(), peer.to_str().unwrap()],
    );
    let peer_rule = peer.join("rules/base.md");
    let peer_text = std::fs::read_to_string(&peer_rule)
        .unwrap()
        .replace("Line 1", "Peer line");
    std::fs::write(&peer_rule, peer_text).unwrap();
    git_cmd(&peer, &["add", "-A"]);
    git_cmd(&peer, &["commit", "-m", "peer change"]);
    git_cmd(&peer, &["push", "origin", "main"]);

    // Make a conflicting local edit in the central store.
    write_central_rule(&fx, "base", "Local line\n");
    let err = s.sync(false, Some("local change")).unwrap_err();
    assert_eq!(err.exit_code(), 3);
    match err {
        CoreError::GitConflict { branch } => {
            assert!(
                branch.starts_with("conflict/"),
                "unexpected branch {branch}"
            );
            // Verify rebase was cleanly aborted and conflict branch preserves local commit.
            assert!(!store.join(".git/rebase-merge").exists());
            let show = Command::new("git")
                .current_dir(&store)
                .args(["show", &format!("{branch}:rules/base.md")])
                .output()
                .unwrap();
            assert!(String::from_utf8_lossy(&show.stdout).contains("Local line"));
        }
        other => unreachable!("expected GitConflict, got {other:?}"),
    }
}

#[test]
fn lock_contention_halts_with_exit_code_3() {
    let fx = Fx::new();
    let _held = StateLock::exclusive(&fx.cfg).unwrap();
    let err = cissos_core::lockfile::StateLock::exclusive_with_timeout(
        &fx.cfg,
        std::time::Duration::from_millis(80),
    )
    .unwrap_err();
    assert_eq!(err.exit_code(), 3);
}
