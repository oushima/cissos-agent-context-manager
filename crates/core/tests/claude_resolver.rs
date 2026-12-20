//! M1 test 1: Claude resolver.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cissos_core::{EntryKind, LoadMode, Origin, Scope};
use common::{Fx, find, has, position, warned};

#[test]
fn ancestor_walk_order_local_files_and_origins() {
    let fx = Fx::new();
    let global = fx.write(fx.home.join(".claude/CLAUDE.md"), "global claude rules\n");
    let ancestor = fx.write(fx.home.join("Code/CLAUDE.md"), "ancestor rules\n");
    let root = fx.write(fx.repo.join("CLAUDE.md"), "root rules\n");
    let dot = fx.write(fx.repo.join(".claude/CLAUDE.md"), "dot-claude rules\n");
    let local = fx.write(fx.repo.join("CLAUDE.local.md"), "my local notes\n");
    let pkg = fx.write(fx.repo.join("pkg/CLAUDE.md"), "package rules\n");
    let deep = fx.write(fx.repo.join("pkg/deep/CLAUDE.md"), "deep rules\n");
    let skipped = fx.write(fx.repo.join("pkg/node_modules/x/CLAUDE.md"), "dependency\n");

    let r = fx.inspect("claude", &fx.repo.join("pkg"));

    let order: Vec<usize> = [&global, &ancestor, &root, &dot, &local, &pkg]
        .iter()
        .map(|p| position(&r, p))
        .collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(
        order, sorted,
        "broadest → narrowest, CLAUDE.local.md after CLAUDE.md"
    );

    assert_eq!(find(&r, &global).scope, Scope::Global);
    assert_eq!(find(&r, &global).origin, Origin::UnmanagedSurprise);
    assert_eq!(find(&r, &ancestor).origin, Origin::UnmanagedSurprise);
    assert_eq!(find(&r, &root).origin, Origin::RepoCommitted);
    assert_eq!(find(&r, &local).origin, Origin::RepoLocal);
    assert_eq!(find(&r, &pkg).load_mode, LoadMode::AlwaysOn);
    assert_eq!(find(&r, &deep).load_mode, LoadMode::ConditionalLazy);
    assert_eq!(find(&r, &deep).loaded_bytes, 0);
    assert!(!has(&r, &skipped), "node_modules is hard-skipped");
}

#[test]
fn conditional_rules_use_paths_frontmatter_and_gitignore_marks_local() {
    let fx = Fx::new();
    let always = fx.write(fx.repo.join(".claude/rules/always.md"), "Always applies.\n");
    let rust = fx.write(
        fx.repo.join(".claude/rules/lang/rust.md"),
        "---\npaths:\n  - \"src/**/*.rs\"\n---\nRust rules.\n",
    );
    let private = fx.write(fx.repo.join(".claude/rules/private.md"), "private\n");
    fx.write(fx.repo.join(".gitignore"), ".claude/rules/private.md\n");
    let user_rule = fx.write(fx.home.join(".claude/rules/user.md"), "user-level rule\n");

    let r = fx.inspect("claude", &fx.repo);

    assert_eq!(find(&r, &always).load_mode, LoadMode::AlwaysOn);
    let rust_e = find(&r, &rust);
    assert_eq!(rust_e.load_mode, LoadMode::ConditionalGlob);
    assert_eq!(rust_e.globs, vec!["src/**/*.rs".to_owned()]);
    assert_eq!(find(&r, &private).origin, Origin::RepoLocal);
    assert_eq!(find(&r, &always).origin, Origin::RepoCommitted);
    assert_eq!(find(&r, &user_rule).scope, Scope::Global);
}

#[test]
fn imports_resolve_up_to_five_hops_skip_code_and_stop_cycles() {
    let fx = Fx::new();
    let root = fx.write(
        fx.repo.join("CLAUDE.md"),
        "Root. @docs/h1.md\n```\n@docs/fenced.md\n```\nInline `@docs/inline.md` span.\n",
    );
    fx.write(fx.repo.join("docs/fenced.md"), "fenced\n");
    fx.write(fx.repo.join("docs/inline.md"), "inline\n");
    fx.write(fx.repo.join("docs/h1.md"), "h1 @h2.md\n");
    fx.write(fx.repo.join("docs/h2.md"), "h2 @h3.md\n@../CLAUDE.md\n");
    fx.write(fx.repo.join("docs/h3.md"), "h3 @h4.md\n");
    fx.write(fx.repo.join("docs/h4.md"), "h4 @h5.md\n");
    fx.write(fx.repo.join("docs/h5.md"), "h5 @h6.md\n");
    fx.write(fx.repo.join("docs/h6.md"), "h6 too deep\n");

    let r = fx.inspect("claude", &fx.repo);

    let root_idx = position(&r, &root);
    for depth in 1..=5u32 {
        let p = fx.repo.join(format!("docs/h{depth}.md"));
        let e = find(&r, &p);
        assert_eq!(e.kind, EntryKind::Include);
        assert_eq!(e.include_depth, depth);
        assert_eq!(e.load_mode, LoadMode::AlwaysOn);
        assert!(position(&r, &p) > root_idx);
    }
    assert!(
        !has(&r, &fx.repo.join("docs/h6.md")),
        "6th hop exceeds the 5-hop limit"
    );
    assert!(
        !has(&r, &fx.repo.join("docs/fenced.md")),
        "ignored inside fenced code"
    );
    assert!(
        !has(&r, &fx.repo.join("docs/inline.md")),
        "ignored inside inline code"
    );
    assert!(warned(&r, "include.depth_limit"));
    assert!(warned(&r, "include.cycle"));
    let h1 = find(&r, &fx.repo.join("docs/h1.md"));
    assert_eq!(
        h1.included_by.as_deref(),
        Some(common::path_str(&root).as_str())
    );
}

#[test]
fn global_import_of_shared_file_with_escaped_space() {
    let fx = Fx::new();
    let shared = fx.write(fx.home.join("Shared Docs/core.md"), "shared core\n");
    fx.write(
        fx.home.join(".claude/CLAUDE.md"),
        "@~/Shared\\ Docs/core.md\n",
    );
    let r = fx.inspect("claude", &fx.repo);
    let e = find(&r, &shared);
    assert_eq!(e.kind, EntryKind::Include);
    assert_eq!(e.scope, Scope::Global);
}
