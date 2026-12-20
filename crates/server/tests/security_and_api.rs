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
