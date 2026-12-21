//! Mandatory M3 security and end-to-end API tests.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use cissos_core::Env;
use cissos_server::{AppState, build_router, render_safe_markdown};
use serde_json::json;
use tower::ServiceExt;

fn setup(port: u16) -> (tempfile::TempDir, axum::Router, String, std::path::PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(tmp.path()).unwrap();
    let home = root.join("home");
    let cfg = home.join(".config/cissos");
    let repo = home.join("Code/repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(repo.join("AGENTS.md"), "Project rule.\n").unwrap();
    let env = Env::new(&home, &cfg).with_system_root(root.join("sys"));
    let (state, token) = AppState::new(env, Some(repo.clone()), port);
    (tmp, build_router(state), token, repo)
}

#[tokio::test]
async fn security_guards_host_auth_replay_and_csrf() {
    let port = 43210;
    let (_tmp, app, token, _repo) = setup(port);
    let host = format!("127.0.0.1:{port}");
    let origin = format!("http://127.0.0.1:{port}");

    // 1. Non-localhost Host -> 403
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/sync/status")
                .header(header::HOST, "evil.example:43210")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        resp.headers().get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
        "nosniff"
    );

    // 2. Missing cookie on /api/* -> 401
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/sync/status")
                .header(header::HOST, &host)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 3. Exchange valid bootstrap token -> 302 + HttpOnly; SameSite=Strict cookie
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/auth/callback?token={token}"))
                .header(header::HOST, &host)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let set_cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(set_cookie.contains("HttpOnly") && set_cookie.contains("SameSite=Strict"));
    let cookie = set_cookie.split(';').next().unwrap().to_owned();

    // 4. Replayed bootstrap token -> 403
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/auth/callback?token={token}"))
                .header(header::HOST, &host)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // 5. Mutating POST with foreign Origin -> 403
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/plan")
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .header(header::ORIGIN, "http://evil.example")
                .header("sec-fetch-site", "same-origin")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // 6. Mutating POST with Sec-Fetch-Site: cross-site -> 403
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/plan")
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .header(header::ORIGIN, &origin)
                .header("sec-fetch-site", "cross-site")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

#[allow(clippy::too_many_lines)]
#[tokio::test]
async fn end_to_end_edit_plan_apply_and_inspect_has_no_drift() {
    let port = 43211;
    let (_tmp, app, token, repo) = setup(port);
    let host = format!("127.0.0.1:{port}");
    let origin = format!("http://127.0.0.1:{port}");

    let auth = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/auth/callback?token={token}"))
                .header(header::HOST, &host)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let cookie = auth
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();

    // Write a central rule via PUT /api/file
    let rule_md = "---\nid: hello\ndescription: hello rule\nscope: global\nload_mode: always_on\npriority: 100\n---\nHello world.\n";
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/file")
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .header(header::ORIGIN, &origin)
                .header("sec-fetch-site", "same-origin")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "path": "rules/hello.md", "content": rule_md }))
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Plan via POST /api/plan
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/plan")
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .header(header::ORIGIN, &origin)
                .header("sec-fetch-site", "same-origin")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"agent":"codex"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let plan: serde_json::Value =
        serde_json::from_slice(&to_bytes(resp.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(plan["change_count"], 1);

    // Apply via POST /api/apply
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/apply")
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .header(header::ORIGIN, &origin)
                .header("sec-fetch-site", "same-origin")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"agent":"codex"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Inspect reports verified immediately with zero drift.
    let project_q = repo.to_string_lossy().replace('/', "%2F");
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/inspect?project={project_q}&agent=codex"))
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let inspected: serde_json::Value =
        serde_json::from_slice(&to_bytes(resp.into_body(), usize::MAX).await.unwrap()).unwrap();
    let entries = inspected["agents"][0]["entries"].as_array().unwrap();
    let global = entries
        .iter()
        .find(|e| e["scope"] == "global")
        .expect("global codex entry");
    assert_eq!(global["sync_state"], "verified");
}

async fn post_delete_json(
    app: &axum::Router,
    host: &str,
    origin: &str,
    cookie: &str,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/context-entries/delete")
                .header(header::HOST, host)
                .header(header::ORIGIN, origin)
                .header("sec-fetch-site", "same-origin")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let json =
        serde_json::from_slice(&to_bytes(resp.into_body(), usize::MAX).await.unwrap()).unwrap();
    (status, json)
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn delete_context_entries_preview_and_execute() {
    let port = 43212;
    let (_tmp, app, token, repo) = setup(port);
    let host = format!("127.0.0.1:{port}");
    let origin = format!("http://127.0.0.1:{port}");
    let target = repo.join("AGENTS.md");
    assert!(target.exists());

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/auth/callback?token={token}"))
                .header(header::HOST, &host)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();

    // Empty targets -> 400.
    let (status, _) = post_delete_json(
        &app,
        &host,
        &origin,
        &cookie,
        json!({ "project": repo, "targets": [] }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Dry-run preview leaves the file on disk.
    let (status, preview) = post_delete_json(
        &app,
        &host,
        &origin,
        &cookie,
        json!({
            "project": repo,
            "targets": [{ "path": target, "agents": [] }],
            "dry_run": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["dry_run"], true);
    assert_eq!(preview["deleted_count"], 1);
    assert!(target.exists());

    // Confirm deletion removes the file and creates a backup directory.
    let (status, done) = post_delete_json(
        &app,
        &host,
        &origin,
        &cookie,
        json!({
            "project": repo,
            "targets": [{ "path": target, "agents": [] }],
            "dry_run": false
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(done["dry_run"], false);
    assert_eq!(done["deleted_count"], 1);
    assert!(done["backup_dir"].is_string());
    assert!(!target.exists());

    // List backups -> sees the backup created by delete_context_entries.
    let list_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/backups")
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    let listed: serde_json::Value =
        serde_json::from_slice(&to_bytes(list_resp.into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert_eq!(listed["total_backups"], 1);
    let backup_id = listed["backups"][0]["id"].as_str().unwrap().to_owned();
    let backup_file = listed["backups"][0]["files"][0]["relative_path"]
        .as_str()
        .unwrap()
        .to_owned();

    // Preview the backed-up file.
    let read_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/backups/file?id={backup_id}&path={backup_file}"
                ))
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read_resp.status(), StatusCode::OK);
    let read_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(read_resp.into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert!(read_json["content"].is_string());

    // Reject path traversal and empty delete selection.
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/backups/file?id=../escape&path=x")
                .header(header::HOST, &host)
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

    let empty_del = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/backups/delete")
                .header(header::HOST, &host)
                .header(header::ORIGIN, &origin)
                .header("sec-fetch-site", "same-origin")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "ids": [], "delete_all": false })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_del.status(), StatusCode::BAD_REQUEST);

    // Delete all backups -> 0 remaining.
    let del_all = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/backups/delete")
                .header(header::HOST, &host)
                .header(header::ORIGIN, &origin)
                .header("sec-fetch-site", "same-origin")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "ids": [], "delete_all": true })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_all.status(), StatusCode::OK);
    let del_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(del_all.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(del_json["deleted_ids"][0], backup_id);
    assert_eq!(del_json["remaining_backups"], 0);
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn delete_all_chats_respects_include_archived() {
    let port = 43215;
    let (_tmp, app, token, _repo) = setup(port);
    let host = format!("127.0.0.1:{port}");
    let origin = format!("http://127.0.0.1:{port}");

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/auth/callback?token={token}"))
                .header(header::HOST, &host)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();

    for (id, archived) in [("c-active", false), ("c-arch", true)] {
        let put_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri(format!("/api/chats/{id}"))
                    .header(header::HOST, &host)
                    .header(header::ORIGIN, &origin)
                    .header("sec-fetch-site", "same-origin")
                    .header(header::COOKIE, &cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "id": id,
                            "title": id,
                            "provider": "claude",
                            "model": null,
                            "effort": null,
                            "permission": "auto",
                            "project_path": null,
                            "conversation_id": null,
                            "archived": archived,
                            "created_ms": 1,
                            "updated_ms": 1,
                            "messages": []
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put_resp.status(), StatusCode::OK);
    }

    // Active only -> removes 1, leaves archived chat intact.
    let del_active = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/chats/delete-all")
                .header(header::HOST, &host)
                .header(header::ORIGIN, &origin)
                .header("sec-fetch-site", "same-origin")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "include_archived": false })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_active.status(), StatusCode::OK);
    let body_a: serde_json::Value =
        serde_json::from_slice(&to_bytes(del_active.into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert_eq!(body_a["deleted"], 1);
    assert_eq!(body_a["remaining"], 1);

    // Include archived -> removes final chat.
    let del_all = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/chats/delete-all")
                .header(header::HOST, &host)
                .header(header::ORIGIN, &origin)
                .header("sec-fetch-site", "same-origin")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "include_archived": true })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_all.status(), StatusCode::OK);
    let body_all: serde_json::Value =
        serde_json::from_slice(&to_bytes(del_all.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(body_all["deleted"], 1);
    assert_eq!(body_all["remaining"], 0);
}

#[test]
fn markdown_preview_strips_scripts_and_event_handlers() {
    let html = render_safe_markdown(
        "# Title\n\n<script>alert(1)</script>\n\n<img src=x onerror=alert(2)>\n\n[click](javascript:alert(3))\n",
    );
    assert!(html.contains("<h1>Title</h1>"));
    assert!(!html.contains("<script"));
    assert!(!html.contains("onerror"));
    assert!(!html.contains("javascript:"));
}
