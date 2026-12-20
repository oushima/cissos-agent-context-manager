//! M1 test 2: Codex resolver.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cissos_core::{LoadMode, Scope};
use common::{Fx, find, position};

#[test]
fn override_shadows_agents_md_globally_and_per_directory() {
    let fx = Fx::new();
    let g_override = fx.write(
        fx.home.join(".codex/AGENTS.override.md"),
        "global override\n",
    );
    let g_agents = fx.write(fx.home.join(".codex/AGENTS.md"), "global agents\n");
    let root = fx.write(fx.repo.join("AGENTS.md"), "root agents\n");
    let svc_override = fx.write(fx.repo.join("svc/AGENTS.override.md"), "svc override\n");
    let svc_agents = fx.write(fx.repo.join("svc/AGENTS.md"), "svc agents\n");

    let r = fx.inspect("codex", &fx.repo.join("svc"));

    assert_eq!(find(&r, &g_override).load_mode, LoadMode::AlwaysOn);
    let shadowed = find(&r, &g_agents);
    assert_eq!(shadowed.load_mode, LoadMode::Shadowed);
    assert_eq!((shadowed.loaded_bytes, shadowed.est_tokens), (0, 0));
    assert!(shadowed.reason.contains("shadowed by"));
    assert_eq!(find(&r, &svc_override).load_mode, LoadMode::AlwaysOn);
    assert_eq!(find(&r, &svc_agents).load_mode, LoadMode::Shadowed);
    assert!(
        position(&r, &root) < position(&r, &svc_override),
        "root_to_cwd order"
    );
    assert!(
        position(&r, &g_override) < position(&r, &root),
        "global first"
    );
    assert_eq!(r.budget_bytes, Some(32768));
}

#[test]
fn project_doc_max_bytes_truncates_at_exact_boundary_and_exempts_global() {
    let fx = Fx::new();
    fx.write(
        fx.home.join(".codex/config.toml"),
        "project_doc_max_bytes = 100\n",
    );
    let global = fx.write(fx.home.join(".codex/AGENTS.md"), &"g".repeat(500));
    let root = fx.write(fx.repo.join("AGENTS.md"), &"r".repeat(60));
    let svc = fx.write(fx.repo.join("svc/AGENTS.md"), &"s".repeat(40));

    // 60 + 40 == 100: exactly at the budget, nothing truncated.
    let r = fx.inspect("codex", &fx.repo.join("svc"));
    assert_eq!(r.budget_bytes, Some(100));
    assert_eq!(r.truncated_count, 0);
    assert_eq!(find(&r, &svc).loaded_bytes, 40);
    let g = find(&r, &global);
    assert_eq!((g.load_mode, g.loaded_bytes), (LoadMode::AlwaysOn, 500));
    assert_eq!(g.scope, Scope::Global);

    // One byte over: the narrowest file loses exactly one byte.
    fx.write(&svc, &"s".repeat(41));
    let r = fx.inspect("codex", &fx.repo.join("svc"));
    let s = find(&r, &svc);
    assert_eq!(s.load_mode, LoadMode::Truncated);
    assert_eq!((s.bytes, s.loaded_bytes), (41, 40));
    assert_eq!(s.est_tokens, 10);
    assert_eq!(find(&r, &root).load_mode, LoadMode::AlwaysOn);
    assert_eq!(r.truncated_count, 1);

    // A later file past an exhausted budget loads 0 bytes.
    fx.write(&root, &"r".repeat(100));
    let r = fx.inspect("codex", &fx.repo.join("svc"));
    let s = find(&r, &svc);
    assert_eq!(
        (s.load_mode, s.loaded_bytes, s.est_tokens),
        (LoadMode::Truncated, 0, 0)
    );
}

#[test]
fn fallback_filenames_from_config_toml() {
    let fx = Fx::new();
    fx.write(
        fx.home.join(".codex/config.toml"),
        "project_doc_fallback_filenames = [\"TEAM.md\"]\n",
    );
    let lib_team = fx.write(fx.repo.join("lib/TEAM.md"), "team rules\n");
    let root_agents = fx.write(fx.repo.join("AGENTS.md"), "root\n");
    let root_team = fx.write(fx.repo.join("TEAM.md"), "root team\n");

    let r = fx.inspect("codex", &fx.repo.join("lib"));

    assert_eq!(find(&r, &lib_team).load_mode, LoadMode::AlwaysOn);
    assert_eq!(find(&r, &root_agents).load_mode, LoadMode::AlwaysOn);
    assert_eq!(find(&r, &root_team).load_mode, LoadMode::Shadowed);
}

#[test]
fn walk_stays_inside_git_root_and_ignores_parent_files() {
    let fx = Fx::new();
    let outside = fx.write(fx.home.join("Code/AGENTS.md"), "outside repo\n");
    fx.write(fx.repo.join("AGENTS.md"), "root\n");
    let r = fx.inspect("codex", &fx.repo);
    assert!(!common::has(&r, &outside));
}
