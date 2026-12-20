//! Shared helpers for CLI integration tests: run the real `cissos` binary
//! against a fake `$HOME` with a scrubbed environment.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::unused_self
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub(crate) struct Fx {
    pub(crate) tmp: tempfile::TempDir,
    pub(crate) home: PathBuf,
    pub(crate) cfg: PathBuf,
    pub(crate) repo: PathBuf,
}

impl Fx {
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

    pub(crate) fn cmd(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_cissos"));
        c.env_clear()
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("CISSOS_SYSTEM_ROOT", self.tmp.path().join("sys"))
            .current_dir(&self.repo);
        if let Some(root) = std::env::var_os("SystemRoot") {
            c.env("SystemRoot", root);
        }
        c
    }

    pub(crate) fn run(&self, args: &[&str]) -> Output {
        self.cmd().args(args).output().unwrap()
    }

    pub(crate) fn repo_arg(&self) -> String {
        self.repo.to_string_lossy().into_owned()
    }
}

pub(crate) fn code(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

pub(crate) fn json(out: &Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        unreachable!(
            "stdout is not JSON ({e}): {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}
