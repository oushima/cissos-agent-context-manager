//! M1 test 7 (engine level): parity, budgets, case collisions, fences, and
//! the secret / local-path scanner. Secret-shaped values are assembled at
//! runtime so the repository itself never contains one.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cissos_core::Severity;
use common::{Fx, path_str};

fn codes(report: &cissos_core::CheckReport) -> Vec<&str> {
    report.findings.iter().map(|f| f.code.as_str()).collect()
}

#[test]
fn identical_global_rules_pass_parity_and_divergence_fails() {
    let fx = Fx::new();
    let shared = "Use idiomatic Rust.\nPrefer borrowing.\n";
    fx.write(fx.home.join(".claude/CLAUDE.md"), shared);
    fx.write(fx.home.join(".codex/AGENTS.md"), shared);
    let ag = fx.write(
        fx.home.join(".gemini/config/rules/rust.md"),
        &format!("---\ntrigger: always_on\n---\n{shared}"),
    );
    let ok = fx.check("all", &fx.repo);
    assert!(ok.ok, "{:#?}", ok.findings);
    assert_eq!(ok.summary.errors, 0);

    fx.write(&ag, "---\ntrigger: always_on\n---\nSomething else.\n");
    let bad = fx.check("all", &fx.repo);
    assert!(!bad.ok);
    assert!(codes(&bad).contains(&"parity.global_rule_missing"));
}

#[test]
fn secrets_and_home_paths_are_errors_with_redacted_messages() {
    let fx = Fx::new();
    let token = format!("{}{}", "ghp_", "Z".repeat(36));
    let home_path = format!("/{}/{}/notes.md", "Users", "someone");
    let text = format!(
        "line one\ntoken: {token}\nsee {home_path}\n<!-- cissos:ignore-secret -->\nallowed {home_path}\n"
    );
    let file = fx.write(fx.repo.join("AGENTS.md"), &text);
    let report = fx.check("codex", &fx.repo);
    assert!(!report.ok);
    let gh = report
        .findings
        .iter()
        .find(|f| f.code == "secret.github_token")
        .unwrap();
    assert_eq!((gh.severity, gh.line), (Severity::Error, Some(2)));
    assert_eq!(gh.path.as_deref(), Some(path_str(&file).as_str()));
    assert!(
        !gh.message.contains(&token),
        "secret value must be redacted"
    );
    let home: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.code == "path.local_home")
        .collect();
    assert_eq!(home.len(), 1, "pragma suppresses the next line");
    assert_eq!(home[0].line, Some(3));
    assert!(home[0].message.contains("${HOME}"));
}

#[test]
fn allow_patterns_and_disabled_home_rule_in_manifest() {
    let fx = Fx::new();
    fx.write(
        fx.cfg.join("store/manifest.toml"),
        "schema_version = 1\n[secrets]\nblock_local_home_paths = false\nallow_patterns = [\"^AKIAEXAMPLE\"]\n",
    );
    let text = format!("/{}/dev/x\n{}{}\n", "home", "AKIAEXAMPLE", "ABCDEFGHI");
    fx.write(fx.repo.join("AGENTS.md"), &text);
    assert!(fx.check("codex", &fx.repo).ok);
}

#[test]
fn skill_names_colliding_by_case_are_errors() {
    let fx = Fx::new();
    fx.write(
        fx.home.join(".claude/skills/Deploy/SKILL.md"),
        "---\nname: Deploy\n---\n",
    );
    fx.write(
        fx.repo.join(".claude/skills/deploy/SKILL.md"),
        "---\nname: deploy\n---\n",
    );
    let report = fx.check("claude", &fx.repo);
    let f = report
        .findings
        .iter()
        .find(|f| f.code == "case_collision")
        .unwrap();
    assert_eq!(f.severity, Severity::Error);
    assert!(f.message.contains("Deploy") && f.message.contains("deploy"));
}

#[test]
fn rule_files_colliding_by_case_are_errors_on_case_sensitive_fs() {
    let fx = Fx::new();
    let upper = fx.write(fx.repo.join(".claude/rules/Rules.md"), "upper\n");
    let lower = fx.repo.join(".claude/rules/rules.md");
    std::fs::write(&lower, "lower\n").unwrap();
    if std::fs::read_to_string(&upper).unwrap() == "lower\n" {
        // Case-insensitive file system: both names are the same file, which is
        // exactly the collision the check guards against. Covered by the unit
        // test on `find_case_collisions`.
        return;
    }
    let report = fx.check("claude", &fx.repo);
    assert!(codes(&report).contains(&"case_collision"));
}

#[test]
fn truncation_is_an_error_unless_disabled_and_strict_fails_on_warnings() {
    let fx = Fx::new();
    fx.write(
        fx.home.join(".codex/config.toml"),
        "project_doc_max_bytes = 4\n",
    );
    fx.write(fx.repo.join("AGENTS.md"), "longer than four bytes\n");
    let report = fx.check("codex", &fx.repo);
    let t = report
        .findings
        .iter()
        .find(|f| f.code == "budget.truncated")
        .unwrap();
    assert_eq!(t.severity, Severity::Error);

    fx.write(
        fx.cfg.join("store/manifest.toml"),
        "schema_version = 1\n[budgets]\nfail_on_truncation = false\n",
    );
    let report = fx.check("codex", &fx.repo);
    assert!(report.ok);
    assert_eq!(report.summary.warnings, 1);

    let req = cissos_core::CheckRequest::new(cissos_core::ProjectPath::from_cli(&fx.repo).unwrap())
        .agents("codex".parse().unwrap())
        .strict(true);
    assert!(!fx.session().check(&req).unwrap().ok);
}

#[test]
fn corrupt_fences_are_reported() {
    let fx = Fx::new();
    fx.write(
        fx.repo.join("AGENTS.md"),
        "<!-- cissos:begin id=\"g\" -->\nunclosed\n",
    );
    let report = fx.check("codex", &fx.repo);
    let f = report
        .findings
        .iter()
        .find(|f| f.code == "fence.corrupt")
        .unwrap();
    assert_eq!(f.line, Some(1));
}

#[test]
fn fenced_block_payload_satisfies_cross_agent_global_parity() {
    let fx = Fx::new();
    let shared = "Use idiomatic Rust.\nPrefer borrowing.\n";
    fx.write(
        fx.cfg.join("store/manifest.toml"),
        "schema_version = 1\n[parity]\nenabled = true\nrequire_same_global_rules = true\nignore_rule_ids = [\"CLAUDE\"]\n",
    );
    fx.write(
        fx.home.join(".claude/CLAUDE.md"),
        &format!(
            "# Personal header note\n\n<!-- cissos:begin id=\"global-rules\" -->\n{shared}<!-- cissos:end id=\"global-rules\" -->\n"
        ),
    );
    fx.write(fx.home.join(".codex/AGENTS.md"), shared);
    fx.write(
        fx.home.join(".gemini/config/rules/shared-global.md"),
        &format!("---\ntrigger: always_on\n---\n{shared}"),
    );

    let report = fx.check("all", &fx.repo);
    assert!(report.ok, "{:#?}", report.findings);
    assert_eq!(report.summary.errors, 0);
}
