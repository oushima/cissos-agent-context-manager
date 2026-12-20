//! M1 test 3: Antigravity resolver.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cissos_core::{EntryKind, LoadMode};
use common::{Fx, find, has};

fn ascii(n: usize) -> String {
    let mut s = "x".repeat(n - 1);
    s.push('\n');
    s
}

#[test]
fn per_file_cap_truncates_after_include_expansion() {
    let fx = Fx::new();
    let big = fx.write(fx.repo.join("GEMINI.md"), &ascii(25_000));
    let mut agents = "@[inc](docs/inc.md)\n".to_owned();
    agents.push_str(&ascii(20_000 - agents.len()));
    let agents_md = fx.write(fx.repo.join("AGENTS.md"), &agents);
    let inc = fx.write(fx.repo.join("docs/inc.md"), &ascii(5_000));

    let r = fx.inspect("antigravity", &fx.repo);

    let b = find(&r, &big);
    assert_eq!(b.load_mode, LoadMode::Truncated);
    assert_eq!((b.bytes, b.loaded_bytes), (25_000, 24_000));
    let a = find(&r, &agents_md);
    assert_eq!((a.load_mode, a.loaded_bytes), (LoadMode::AlwaysOn, 20_000));
    let i = find(&r, &inc);
    assert_eq!(i.kind, EntryKind::Include);
    assert_eq!((i.load_mode, i.loaded_bytes), (LoadMode::Truncated, 4_000));
    assert_eq!(r.per_file_max_bytes, Some(24_000));
}

#[test]
fn aggregate_token_budget_demotes_overflowing_rules() {
    let fx = Fx::new();
    // Five global rules of exactly 5,000 est. tokens each; the budget is 20,000.
    let rules: Vec<_> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|n| {
            fx.write(
                fx.home.join(format!(".gemini/config/rules/{n}.md")),
                &ascii(20_000),
            )
        })
        .collect();
    let r = fx.inspect("antigravity", &fx.repo);
    for p in &rules[..4] {
        let e = find(&r, p);
        assert_eq!((e.load_mode, e.est_tokens), (LoadMode::AlwaysOn, 5_000));
    }
    let e = find(&r, &rules[4]);
    assert_eq!(
        (e.load_mode, e.est_tokens, e.loaded_bytes),
        (LoadMode::DemotedToPointer, 0, 0)
    );
    assert_eq!(r.total_est_tokens, 20_000);
    assert_eq!(r.budget_est_tokens, Some(20_000));
}

#[test]
fn triggers_map_to_load_modes() {
    let fx = Fx::new();
    let always = fx.write(
        fx.repo.join(".agents/rules/always.md"),
        "---\ntrigger: always_on\n---\nA\n",
    );
    let glob = fx.write(
        fx.repo.join(".agents/rules/glob.md"),
        "---\ntrigger: glob\nglobs: \"*.rs, *.toml\"\n---\nG\n",
    );
    let model = fx.write(
        fx.repo.join(".agents/rules/model.md"),
        "---\ntrigger: model_decision\ndescription: when relevant\n---\nM\n",
    );
    let manual = fx.write(
        fx.repo.join(".agents/rules/manual.md"),
        "---\ntrigger: manual\n---\nX\n",
    );
    let plain = fx.write(fx.repo.join(".agents/rules/plain.md"), "no frontmatter\n");
    let legacy = fx.write(fx.repo.join(".agent/rules/legacy.md"), "legacy dir\n");

    let r = fx.inspect("antigravity", &fx.repo);

    assert_eq!(find(&r, &always).load_mode, LoadMode::AlwaysOn);
    let g = find(&r, &glob);
    assert_eq!(g.load_mode, LoadMode::ConditionalGlob);
    assert_eq!(g.globs, vec!["*.rs".to_owned(), "*.toml".to_owned()]);
    assert_eq!(find(&r, &model).load_mode, LoadMode::ConditionalLazy);
    assert_eq!(find(&r, &manual).load_mode, LoadMode::ConditionalLazy);
    assert_eq!(find(&r, &plain).load_mode, LoadMode::AlwaysOn);
    assert_eq!(find(&r, &legacy).load_mode, LoadMode::AlwaysOn);
}

#[test]
fn at_links_expand_and_dedup_by_canonical_path() {
    let fx = Fx::new();
    fx.write(
        fx.repo.join("GEMINI.md"),
        "See @[style](.agents/rules/style.md) and @[d](docs/d.md)\n",
    );
    let style = fx.write(fx.repo.join(".agents/rules/style.md"), "style rule\n");
    let doc = fx.write(fx.repo.join("docs/d.md"), "doc\n");

    let r = fx.inspect("antigravity", &fx.repo);

    let want = common::path_str(&style);
    let hits: Vec<_> = r.entries.iter().filter(|e| e.path == want).collect();
    assert_eq!(
        hits.len(),
        1,
        "loaded once even though both include and glob match"
    );
    assert_eq!(hits[0].kind, EntryKind::Include);
    assert_eq!(find(&r, &doc).include_depth, 1);
}

#[cfg(unix)]
#[test]
fn symlinked_global_files_are_deduplicated() {
    let fx = Fx::new();
    let real = fx.write(fx.home.join(".gemini/config/GEMINI.md"), "global gemini\n");
    std::os::unix::fs::symlink(&real, fx.home.join(".gemini/GEMINI.md")).unwrap();
    let r = fx.inspect("antigravity", &fx.repo);
    let canon = common::path_str(&real);
    let count = r
        .entries
        .iter()
        .filter(|e| e.canonical_path.as_deref() == Some(canon.as_str()))
        .count();
    assert_eq!(count, 1);
    assert!(!has(&r, &fx.home.join(".gemini/GEMINI.md")));
}
