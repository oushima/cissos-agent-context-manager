//! M1 test 9: the resolver never reads cloud placeholders.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cissos_core::{LoadMode, PlaceholderProbe, SyncState};
use common::{Fx, find, warned};

#[derive(Debug)]
struct FakeProbe(HashSet<PathBuf>);

impl PlaceholderProbe for FakeProbe {
    fn is_cloud_placeholder(&self, path: &Path) -> bool {
        self.0.contains(path)
    }
}

#[test]
fn flagged_files_are_reported_without_being_read() {
    let fx = Fx::new();
    let placeholder = fx.write(
        fx.repo.join("AGENTS.md"),
        "remote content that must not be read\n",
    );
    let normal = fx.write(fx.home.join(".codex/AGENTS.md"), "local global\n");
    // Make any accidental read fail loudly (as a read.error warning).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&placeholder, std::fs::Permissions::from_mode(0o000)).unwrap();
    }
    let probe = Arc::new(FakeProbe(HashSet::from([placeholder.clone()])));
    let session = fx.session_with(probe);

    let r = fx.inspect_in(&session, "codex", &fx.repo);

    let e = find(&r, &placeholder);
    assert_eq!(e.sync_state, SyncState::CloudPlaceholder);
    assert_eq!((e.bytes, e.loaded_bytes, e.est_tokens), (0, 0, 0));
    assert_eq!(e.content_sha256, None);
    assert!(warned(&r, "cloud.placeholder"));
    assert!(!warned(&r, "read.error"), "placeholder must not be opened");
    assert_eq!(find(&r, &normal).load_mode, LoadMode::AlwaysOn);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&placeholder, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
}

#[test]
fn placeholder_skill_directories_are_not_scanned() {
    let fx = Fx::new();
    let dir = fx.home.join(".agents/skills");
    fx.write(dir.join("remote/SKILL.md"), "---\nname: remote\n---\n");
    let session = fx.session_with(Arc::new(FakeProbe(HashSet::from([dir.clone()]))));
    let r = fx.inspect_in(&session, "codex", &fx.repo);
    assert_eq!(r.entries, Vec::<cissos_core::ContextEntry>::new());
    assert!(warned(&r, "cloud.placeholder"));
}

#[test]
fn os_probe_reports_regular_files_as_local() {
    let fx = Fx::new();
    let f = fx.write(fx.repo.join("AGENTS.md"), "x\n");
    assert!(!cissos_core::OsProbe.is_cloud_placeholder(&f));
}
