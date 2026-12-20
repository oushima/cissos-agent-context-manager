//! M1 test 6: Git remote fingerprints on real on-disk repository layouts.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cissos_core::OsProbe;
use cissos_core::repo_id::identify;
use common::Fx;

fn config_with_origin(url: &str) -> String {
    format!(
        "[core]\n\trepositoryformatversion = 0\n[remote \"origin\"]\n\turl = {url}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n"
    )
}

#[test]
fn ssh_remote_and_monorepo_subpath() {
    let fx = Fx::new();
    fx.write(
        fx.repo.join(".git/config"),
        &config_with_origin("git@github.com:Org/Repo.git"),
    );
    std::fs::create_dir_all(fx.repo.join("packages/api")).unwrap();
    let id = identify(&fx.repo.join("packages/api"), &OsProbe);
    assert_eq!(id.fingerprint.unwrap().as_str(), "github.com/org/repo");
    assert_eq!(id.monorepo_subpath.as_deref(), Some("packages/api"));
    assert_eq!(id.repo_root.as_deref(), Some(fx.repo.as_path()));
}

#[test]
fn https_remote() {
    let fx = Fx::new();
    fx.write(
        fx.repo.join(".git/config"),
        &config_with_origin("https://github.com/Org/Repo.git"),
    );
    let id = identify(&fx.repo, &OsProbe);
    assert_eq!(id.fingerprint.unwrap().as_str(), "github.com/org/repo");
    assert_eq!(id.monorepo_subpath, None);
}

#[test]
fn worktree_git_file_follows_commondir() {
    let fx = Fx::new();
    fx.write(
        fx.repo.join(".git/config"),
        &config_with_origin("git@gitlab.com:Team/Mono.git"),
    );
    let wt_meta = fx.repo.join(".git/worktrees/feature");
    fx.write(wt_meta.join("commondir"), "../..\n");
    fx.write(wt_meta.join("HEAD"), "ref: refs/heads/feature\n");
    let wt = fx.home.join("Code/repo-feature");
    fx.write(wt.join(".git"), &format!("gitdir: {}\n", wt_meta.display()));
    let id = identify(&wt, &OsProbe);
    assert_eq!(id.fingerprint.unwrap().as_str(), "gitlab.com/team/mono");
    assert_eq!(id.repo_root.as_deref(), Some(wt.as_path()));
}

#[test]
fn local_only_repo_and_non_repo_have_no_fingerprint() {
    let fx = Fx::new();
    fx.write(fx.repo.join(".git/config"), "[core]\n\tbare = false\n");
    assert_eq!(identify(&fx.repo, &OsProbe).fingerprint, None);
    let plain = fx.home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let id = identify(&plain, &OsProbe);
    assert_eq!((id.fingerprint, id.repo_root), (None, None));
}
