//! Shared temp-dir fixture for core integration tests. Nothing here touches
//! the real home directory: every test builds a fake `$HOME` inside a
//! `TempDir` and re-roots OS paths through `with_system_root`.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::unused_self
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cissos_core::report::ContextEntry;
use cissos_core::{
    AgentReport, AgentSelection, CheckReport, CheckRequest, Env, InspectRequest, PlaceholderProbe,
    ProjectPath, Session,
};

pub(crate) struct Fx {
    pub(crate) tmp: tempfile::TempDir,
    pub(crate) home: PathBuf,
    pub(crate) cfg: PathBuf,
    pub(crate) repo: PathBuf,
}

impl Fx {
    /// Fake home with a Git repo at `~/Code/repo`.
    pub(crate) fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let cfg = home.join(".config").join("cissos");
        let repo = home.join("Code").join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        Self {
            tmp,
            home,
            cfg,
            repo,
        }
    }

    pub(crate) fn write(&self, path: impl AsRef<Path>, content: &str) -> PathBuf {
        let path = path.as_ref().to_path_buf();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    pub(crate) fn env(&self) -> Env {
        Env::new(&self.home, &self.cfg).with_system_root(self.tmp.path().join("sys"))
    }

    pub(crate) fn session(&self) -> Session {
        Session::load(self.env()).unwrap()
    }

    pub(crate) fn session_with(&self, probe: Arc<dyn PlaceholderProbe>) -> Session {
        Session::load_with_probe(self.env(), probe).unwrap()
    }

    pub(crate) fn inspect_in(&self, session: &Session, agent: &str, cwd: &Path) -> AgentReport {
        let req = InspectRequest::new(ProjectPath::from_cli(cwd).unwrap())
            .agents(agent.parse::<AgentSelection>().unwrap());
        session.inspect(&req).unwrap().agents.remove(0)
    }

    pub(crate) fn inspect(&self, agent: &str, cwd: &Path) -> AgentReport {
        self.inspect_in(&self.session(), agent, cwd)
    }

    pub(crate) fn check(&self, agent: &str, cwd: &Path) -> CheckReport {
        let req = CheckRequest::new(ProjectPath::from_cli(cwd).unwrap())
            .agents(agent.parse::<AgentSelection>().unwrap());
        self.session().check(&req).unwrap()
    }
}

pub(crate) fn path_str(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

pub(crate) fn find<'a>(report: &'a AgentReport, path: &Path) -> &'a ContextEntry {
    let want = path_str(path);
    report
        .entries
        .iter()
        .find(|e| e.path == want)
        .unwrap_or_else(|| {
            let have: Vec<&str> = report.entries.iter().map(|e| e.path.as_str()).collect();
            unreachable!("missing entry {want}; have {have:#?}")
        })
}

pub(crate) fn position(report: &AgentReport, path: &Path) -> usize {
    let want = path_str(path);
    report
        .entries
        .iter()
        .position(|e| e.path == want)
        .unwrap_or_else(|| unreachable!("missing entry {want}"))
}

pub(crate) fn has(report: &AgentReport, path: &Path) -> bool {
    let want = path_str(path);
    report.entries.iter().any(|e| e.path == want)
}

pub(crate) fn warned(report: &AgentReport, code: &str) -> bool {
    report.warnings.iter().any(|w| w.starts_with(code))
}
