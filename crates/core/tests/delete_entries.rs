//! Integration tests for safe context entry deletion (dry-run, per-provider
//! symlink removal, shared-path protection, backups, and protected entries).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cissos_core::{AgentId, DeleteEntryTarget, DeleteItemStatus, ProjectPath};
use common::Fx;

#[cfg(unix)]
#[test]
fn symlink_only_delete_keeps_shared_target_intact() {
    let fx = Fx::new();
    let shared_dir = fx.home.join(".agents/skills/demo");
    fx.write(
        shared_dir.join("SKILL.md"),
        "---\nname: demo\ndescription: shared skill\n---\nbody\n",
    );
    let claude_skills = fx.home.join(".claude/skills");
    std::fs::create_dir_all(&claude_skills).unwrap();
    let claude_link = claude_skills.join("demo");
    std::os::unix::fs::symlink(&shared_dir, &claude_link).unwrap();

    let session = fx.session();
    let project = ProjectPath::from_cli(&fx.repo).unwrap();
    let claude: AgentId = "claude".parse().unwrap();

    // Dry run reports symlink-only without deleting it.
    let preview = session
        .delete_context_entries(
            &project,
            &[DeleteEntryTarget {
                path: claude_link.join("SKILL.md").to_string_lossy().into_owned(),
                agents: vec![claude.clone()],
            }],
            true,
            false,
        )
        .unwrap();
    assert!(preview.dry_run);
    assert_eq!(preview.deleted_count, 1);
    assert_eq!(preview.items[0].target_kind, "symlink");
    assert!(!preview.items[0].shared_with_unselected);
    assert!(claude_link.exists());
    assert!(shared_dir.exists());

    // Real delete removes ONLY Claude's symlink; shared skill remains for Codex/Antigravity.
    let res = session
        .delete_context_entries(
            &project,
            &[DeleteEntryTarget {
                path: claude_link.join("SKILL.md").to_string_lossy().into_owned(),
                agents: vec![claude],
            }],
            false,
            false,
        )
        .unwrap();
    assert_eq!(res.deleted_count, 1);
    assert!(res.backup_dir.is_some());
    assert!(std::fs::symlink_metadata(&claude_link).is_err());
    assert!(shared_dir.join("SKILL.md").exists());
}

#[test]
fn shared_non_symlink_requires_all_providers_or_allow_shared() {
    let fx = Fx::new();
    let shared_dir = fx.home.join(".agents/skills/shared-skill");
    let keep_dir = fx.home.join(".agents/skills/keep-skill");
    fx.write(
        shared_dir.join("SKILL.md"),
        "---\nname: shared-skill\ndescription: used by codex and antigravity\n---\nbody\n",
    );
    fx.write(
        shared_dir.join("references/note.txt"),
        "preserve in backup\n",
    );
    fx.write(
        keep_dir.join("SKILL.md"),
        "---\nname: keep-skill\ndescription: sibling\n---\nkeep\n",
    );

    let session = fx.session();
    let project = ProjectPath::from_cli(&fx.repo).unwrap();
    let codex: AgentId = "codex".parse().unwrap();
    let manifest = shared_dir.join("SKILL.md").to_string_lossy().into_owned();

    // Selecting only codex without allow_shared is blocked.
    let blocked = session
        .delete_context_entries(
            &project,
            &[DeleteEntryTarget {
                path: manifest.clone(),
                agents: vec![codex.clone()],
            }],
            true,
            false,
        )
        .unwrap();
    assert_eq!(blocked.blocked_count, 1);
    assert_eq!(blocked.deleted_count, 0);
    assert!(blocked.items[0].shared_with_unselected);
    assert_eq!(blocked.items[0].status, DeleteItemStatus::Blocked);
    assert!(shared_dir.exists());

    // Passing allow_shared = true backs up the entire skill folder and removes it.
    let done = session
        .delete_context_entries(
            &project,
            &[DeleteEntryTarget {
                path: manifest,
                agents: vec![codex],
            }],
            false,
            true,
        )
        .unwrap();
    assert_eq!(done.deleted_count, 1);
    assert!(!shared_dir.exists());
    assert!(keep_dir.join("SKILL.md").exists());
    let backup = std::path::PathBuf::from(done.backup_dir.expect("backup dir created"));
    assert!(backup.join("000-shared-skill/SKILL.md").exists());
    assert!(backup.join("000-shared-skill/references/note.txt").exists());
}

#[test]
fn blocks_protected_and_non_allowlisted_entries() {
    let fx = Fx::new();
    let builtin = fx.home.join(".codex/skills/.system/openai-docs");
    fx.write(
        builtin.join("SKILL.md"),
        "---\nname: openai-docs\ndescription: builtin\n---\nbody\n",
    );
    let outside = fx.home.join("unrelated.txt");
    fx.write(&outside, "do not touch\n");

    let session = fx.session();
    let project = ProjectPath::from_cli(&fx.repo).unwrap();

    let rep = session
        .delete_context_entries(
            &project,
            &[
                DeleteEntryTarget {
                    path: builtin.join("SKILL.md").to_string_lossy().into_owned(),
                    agents: Vec::new(),
                },
                DeleteEntryTarget {
                    path: outside.to_string_lossy().into_owned(),
                    agents: Vec::new(),
                },
            ],
            false,
            true,
        )
        .unwrap();
    assert_eq!(rep.deleted_count, 0);
    assert_eq!(rep.blocked_count, 2);
    assert!(builtin.join("SKILL.md").exists());
    assert!(outside.exists());
}

#[test]
fn bulk_deletes_multiple_rules_and_saves_history() {
    let fx = Fx::new();
    let rule_a = fx.repo.join("AGENTS.md");
    let rule_b = fx.home.join(".claude/CLAUDE.md");
    fx.write(&rule_a, "# Project rule\n");
    fx.write(&rule_b, "# Claude global rule\n");

    let session = fx.session();
    let project = ProjectPath::from_cli(&fx.repo).unwrap();

    let rep = session
        .delete_context_entries(
            &project,
            &[
                DeleteEntryTarget {
                    path: rule_a.to_string_lossy().into_owned(),
                    agents: Vec::new(),
                },
                DeleteEntryTarget {
                    path: rule_b.to_string_lossy().into_owned(),
                    agents: Vec::new(),
                },
            ],
            false,
            false,
        )
        .unwrap();
    assert_eq!(rep.deleted_count, 2);
    assert!(!rule_a.exists());
    assert!(!rule_b.exists());
    assert!(rep.items.iter().all(|i| i.snapshot_id.is_some()));
    assert!(rep.backup_dir.is_some());
}
