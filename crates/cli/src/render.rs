//! Human-readable text rendering of core DTOs (presentation only).

use std::fmt::Write as _;
use std::path::Path;

use cissos_core::report::{AdapterListReport, ExplainReport};
use cissos_core::{
    AdoptReport, ApplyReport, CheckReport, Env, InspectReport, PlanReport, Severity, SyncResult,
    SyncStatus,
};

/// `12345` → `12,345`.
pub(crate) fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn snake<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn show(env: &Env, path: &str) -> String {
    env.display_path(Path::new(path))
}

pub(crate) fn inspect(report: &InspectReport, env: &Env) -> String {
    let mut s = String::new();
    let fp = report
        .project
        .repo_fingerprint
        .as_deref()
        .map(|f| format!("  ({f})"))
        .unwrap_or_default();
    let _ = writeln!(s, "Cissos — Agent Context Manager");
    let _ = writeln!(s, "Project  {}{fp}", show(env, &report.project.path));
    for agent in &report.agents {
        let budget = agent
            .budget_bytes
            .map(|b| format!("  ·  budget {} B", thousands(b)))
            .unwrap_or_default();
        let _ = writeln!(
            s,
            "\n{}  ·  {} entries  ·  {} B loaded  ·  ~{} est. tokens{budget}",
            agent.display_name,
            agent.entry_count,
            thousands(agent.total_bytes),
            thousands(agent.total_est_tokens),
        );
        if agent.entries.is_empty() {
            let _ = writeln!(s, "  (no context files found)");
        } else {
            let _ = writeln!(
                s,
                "  {:<18} {:<18} {:<17} {:>9} {:>8}  PATH",
                "LOAD", "ORIGIN", "SYNC", "BYTES", "~est."
            );
        }
        for e in &agent.entries {
            let indent = "  ".repeat(usize::try_from(e.include_depth).unwrap_or(0));
            let _ = writeln!(
                s,
                "  {:<18} {:<18} {:<17} {:>9} {:>8}  {indent}{}",
                snake(&e.load_mode),
                snake(&e.origin),
                snake(&e.sync_state),
                thousands(e.bytes),
                thousands(e.est_tokens),
                show(env, &e.path),
            );
        }
        if agent.entries_omitted > 0 {
            let _ = writeln!(s, "  … {} more entries omitted", agent.entries_omitted);
        }
        for w in &agent.warnings {
            let _ = writeln!(s, "  warning: {w}");
        }
    }
    s
}

pub(crate) fn check(report: &CheckReport, env: &Env) -> String {
    let mut s = String::new();
    for f in &report.findings {
        let sev = match f.severity {
            Severity::Error => "error",
            _ => "warning",
        };
        let loc = match (&f.path, f.line) {
            (Some(p), Some(l)) => format!("  {}:{l}", show(env, p)),
            (Some(p), None) => format!("  {}", show(env, p)),
            _ => String::new(),
        };
        let agent = f
            .agent
            .as_ref()
            .map(|a| format!(" [{a}]"))
            .unwrap_or_default();
        let _ = writeln!(s, "{sev:<8} {}{agent}{loc}\n         {}", f.code, f.message);
    }
    let verdict = if report.ok { "OK" } else { "FAILED" };
    let _ = writeln!(
        s,
        "{verdict}: {} error(s), {} warning(s)",
        report.summary.errors, report.summary.warnings
    );
    s
}

pub(crate) fn explain(reports: &[ExplainReport], env: &Env) -> String {
    let mut s = String::new();
    for r in reports {
        let _ = writeln!(s, "[{}] {}", r.agent, r.status);
        let _ = writeln!(s, "  {}", r.summary);
        if !r.precedence.is_empty() {
            let _ = writeln!(s, "  precedence:");
            for p in &r.precedence {
                let _ = writeln!(s, "    {:<12} {}", p.outcome, show(env, &p.path));
            }
        }
        if !r.include_chain.is_empty() {
            let chain: Vec<String> = r.include_chain.iter().map(|p| show(env, p)).collect();
            let _ = writeln!(s, "  include chain: {}", chain.join(" → "));
        }
        if let Some(b) = &r.budget {
            let _ = writeln!(
                s,
                "  budget: {} = {} {}; used before {}; entry {}; loaded {}",
                b.limit_name,
                thousands(b.limit),
                b.unit,
                thousands(b.used_before),
                thousands(b.entry_size),
                thousands(b.loaded)
            );
        }
        if !r.search_locations.is_empty() {
            let _ = writeln!(s, "  searched:");
            for t in &r.search_locations {
                let _ = writeln!(
                    s,
                    "    {:<12} {}  ({})",
                    t.outcome,
                    show(env, &t.path),
                    t.detail
                );
            }
        }
    }
    s
}

pub(crate) fn adapters(report: &AdapterListReport) -> String {
    let mut s = String::new();
    for a in &report.adapters {
        let patches = if a.patches.is_empty() {
            "none".to_owned()
        } else {
            a.patches.join(", ")
        };
        let l = &a.limits;
        let _ = writeln!(s, "{} ({})  [{}]", a.display_name, a.id, a.source);
        let _ = writeln!(s, "  home: {}", a.home);
        let _ = writeln!(s, "  patches: {patches}");
        let _ = writeln!(
            s,
            "  limits: per-file cap {} B · per-file warning {} B · project budget {} B ({}) · aggregate {} est. tokens · overflow {}",
            thousands(l.per_file_max_bytes),
            thousands(l.per_file_warn_bytes),
            thousands(l.project_total_max_bytes),
            l.project_total_source,
            thousands(l.aggregate_rules_max_tokens),
            l.on_overflow
        );
    }
    s
}

pub(crate) fn adopt(report: &AdoptReport) -> String {
    let mut s = String::new();
    let mode = if report.applied { "applied" } else { "dry-run" };
    let _ = writeln!(s, "Adopt ({mode}): {} item(s)", report.items.len());
    if let Some(dir) = &report.backup_dir {
        let _ = writeln!(s, "  backup: {dir}");
    }
    for item in &report.items {
        let _ = writeln!(
            s,
            "  [{:<5}] {:<12} {} -> {}",
            item.item_kind, item.agent, item.source, item.central_dest
        );
    }
    if !report.applied && !report.items.is_empty() {
        let _ = writeln!(s, "Re-run with --apply to back up and import.");
    }
    s
}

pub(crate) fn plan(report: &PlanReport) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "Plan (profile {}): {} change(s), blocked={}",
        report.profile, report.change_count, report.has_blocked
    );
    for item in &report.items {
        let _ = writeln!(
            s,
            "  {:<9} [{:<11}] {}  ({})",
            snake(&item.action),
            item.agent,
            item.target,
            item.reason
        );
    }
    s
}

pub(crate) fn apply(report: &ApplyReport) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "Applied (profile {}): {} written, {} pruned, {} unchanged",
        report.profile,
        report.written.len(),
        report.pruned.len(),
        report.unchanged
    );
    for w in &report.written {
        let _ = writeln!(s, "  wrote  {w}");
    }
    for p in &report.pruned {
        let _ = writeln!(s, "  pruned {p}");
    }
    s
}

pub(crate) fn sync_status(status: &SyncStatus) -> String {
    if !status.is_repo {
        return "Store sync: local only (no git repository configured)\n".to_owned();
    }
    format!(
        "Store sync: {} (branch={}, remote={}, dirty={}, ahead={}, behind={})\n",
        status.label,
        status.branch.as_deref().unwrap_or("detached"),
        status.remote.as_deref().unwrap_or("none"),
        status.dirty_count,
        status.unpushed_count,
        status.behind_count
    )
}

pub(crate) fn sync_result(res: &SyncResult) -> String {
    let mut s = format!(
        "Sync complete: committed={}, pushed={}\n",
        res.committed, res.pushed
    );
    s.push_str(&sync_status(&res.status));
    s
}

#[cfg(test)]
mod tests {
    use super::thousands;

    #[test]
    fn formats_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(32768), "32,768");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }
}
