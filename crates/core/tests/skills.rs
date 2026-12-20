//! M1 test 4: skill discovery (metadata-only, malformed frontmatter).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cissos_core::{EntryKind, LoadMode, Scope};
use common::{Fx, find, has, warned};

#[test]
fn skill_frontmatter_is_metadata_only_and_malformed_yaml_warns() {
    let fx = Fx::new();
    let fm = "---\nname: demo-skill\ndescription: Does demo things\ndisable-model-invocation: true\n---\n";
    let good = fx.write(
        fx.home.join(".claude/skills/demo/SKILL.md"),
        &format!("{fm}# Body that is not loaded\n{}\n", "body ".repeat(200)),
    );
    let bad = fx.write(
        fx.home.join(".claude/skills/broken/SKILL.md"),
        "---\nname: [unclosed\n---\nbody\n",
    );
    let bare = fx.write(
        fx.home.join(".claude/skills/bare/SKILL.md"),
        "# no frontmatter\n",
    );
    fx.write(
        fx.home.join(".claude/skills/not-a-skill/README.md"),
        "no manifest\n",
    );
    let hidden = fx.write(
        fx.home.join(".claude/skills/.trash/old/SKILL.md"),
        "---\nname: old\n---\n",
    );
    let project = fx.write(
        fx.repo.join(".claude/skills/proj/SKILL.md"),
        "---\nname: proj\ndescription: project skill\n---\n",
    );

    let r = fx.inspect("claude", &fx.repo);

    let g = find(&r, &good);
    assert_eq!(
        (g.kind, g.load_mode, g.scope),
        (EntryKind::Skill, LoadMode::MetadataOnly, Scope::Global)
    );
    let meta = g.skill.as_ref().unwrap();
    assert_eq!(meta.name, "demo-skill");
    assert_eq!(meta.description.as_deref(), Some("Does demo things"));
    assert!(meta.disable_model_invocation);
    assert_eq!(
        g.loaded_bytes,
        fm.len() as u64,
        "only frontmatter is loaded"
    );
    assert!(g.est_tokens > 0 && g.bytes > g.loaded_bytes);

    let b = find(&r, &bad);
    assert_eq!(b.load_mode, LoadMode::MetadataOnly);
    assert_eq!(
        b.skill.as_ref().unwrap().name,
        "broken",
        "falls back to directory name"
    );
    assert!(warned(&r, "frontmatter.malformed"));

    assert_eq!(find(&r, &bare).skill.as_ref().unwrap().name, "bare");
    assert!(warned(&r, "skill.missing_frontmatter"));
    assert!(!has(&r, &hidden));
    assert_eq!(find(&r, &project).scope, Scope::Project);
}

#[test]
fn codex_discovers_system_and_shared_skills() {
    let fx = Fx::new();
    let sys = fx.write(
        fx.home.join(".codex/skills/.system/creator/SKILL.md"),
        "---\nname: creator\n---\n",
    );
    let shared = fx.write(
        fx.home.join(".agents/skills/shared/SKILL.md"),
        "---\nname: shared\n---\n",
    );
    let project = fx.write(
        fx.repo.join(".agents/skills/local/SKILL.md"),
        "---\nname: local\n---\n",
    );
    let r = fx.inspect("codex", &fx.repo);
    assert!(has(&r, &sys));
    assert!(has(&r, &shared));
    assert_eq!(find(&r, &project).scope, Scope::Project);
}

#[cfg(unix)]
#[test]
fn symlinked_skill_dirs_resolve_once() {
    let fx = Fx::new();
    let real = fx.write(
        fx.home.join(".codex/skills/tool/SKILL.md"),
        "---\nname: tool\n---\n",
    );
    std::fs::create_dir_all(fx.home.join(".agents/skills")).unwrap();
    std::os::unix::fs::symlink(real.parent().unwrap(), fx.home.join(".agents/skills/tool"))
        .unwrap();
    let r = fx.inspect("codex", &fx.repo);
    let skills: Vec<_> = r
        .entries
        .iter()
        .filter(|e| e.kind == EntryKind::Skill)
        .collect();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].path, common::path_str(&real));
}

#[test]
fn japanese_rule_files_get_cjk_weighted_estimates() {
    let fx = Fx::new();
    let ja = fx.write(fx.repo.join("AGENTS.md"), "日本語のルールです。");
    let en = fx.write(fx.repo.join("sub/AGENTS.md"), "ascii rules here");
    let r = fx.inspect("codex", &fx.repo.join("sub"));
    let j = find(&r, &ja);
    assert_eq!((j.bytes, j.est_tokens), (30, 10));
    let e = find(&r, &en);
    assert_eq!((e.bytes, e.est_tokens), (16, 4));
}
