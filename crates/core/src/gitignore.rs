//! Placeholder-safe `.gitignore` evaluation for `RepoLocal` classification.
//!
//! The `ignore` crate's own gitignore loading opens files directly, so this
//! module reads every `.gitignore` through the guarded reader and feeds lines
//! into `GitignoreBuilder`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::env::PlaceholderProbe;
use crate::fsio::{self, ReadOutcome};

/// Lazily built, cached gitignore matchers for one repository.
#[derive(Debug)]
pub(crate) struct RepoIgnore<'a> {
    root: PathBuf,
    git_dir: Option<PathBuf>,
    probe: &'a dyn PlaceholderProbe,
    cache: RefCell<HashMap<PathBuf, Option<Gitignore>>>,
}

impl<'a> RepoIgnore<'a> {
    pub(crate) fn new(
        root: &Path,
        git_dir: Option<&Path>,
        probe: &'a dyn PlaceholderProbe,
    ) -> Self {
        Self {
            root: root.to_path_buf(),
            git_dir: git_dir.map(Path::to_path_buf),
            probe,
            cache: RefCell::new(HashMap::new()),
        }
    }

    fn build(&self, dir: &Path) -> Option<Gitignore> {
        let mut builder = GitignoreBuilder::new(dir);
        let mut any = false;
        let mut sources = vec![dir.join(".gitignore")];
        if dir == self.root
            && let Some(git_dir) = &self.git_dir
        {
            sources.insert(0, git_dir.join("info").join("exclude"));
        }
        for src in sources {
            if let ReadOutcome::Text { text, .. } = fsio::read_text(self.probe, &src) {
                for line in text.lines() {
                    if builder.add_line(Some(src.clone()), line).is_ok() {
                        any = true;
                    }
                }
            }
        }
        if any { builder.build().ok() } else { None }
    }

    /// `true` when `path` (canonical, inside the repo root) is ignored.
    pub(crate) fn is_ignored(&self, path: &Path, is_dir: bool) -> bool {
        let Ok(rel) = path.strip_prefix(&self.root) else {
            return false;
        };
        let mut dirs = vec![self.root.clone()];
        let mut cur = self.root.clone();
        if let Some(parent_rel) = rel.parent() {
            for comp in parent_rel.components() {
                cur.push(comp);
                dirs.push(cur.clone());
            }
        }
        let mut ignored = false;
        for dir in dirs {
            if !path.starts_with(&dir) {
                continue;
            }
            let mut cache = self.cache.borrow_mut();
            let matcher = cache.entry(dir.clone()).or_insert_with(|| self.build(&dir));
            if let Some(m) = matcher {
                match m.matched_path_or_any_parents(path, is_dir) {
                    Match::Ignore(_) => ignored = true,
                    Match::Whitelist(_) => ignored = false,
                    Match::None => {}
                }
            }
        }
        ignored
    }
}
