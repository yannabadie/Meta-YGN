//! Security regression tests for META-REV-01 (strict auth, local Origin,
//! default-disabled execution endpoints, token file permissions) and the
//! hardened forge execution contract.

use std::net::SocketAddr;
use std::time::Duration;

use reqwest::Client;
use reqwest::header::{AUTHORIZATION, ORIGIN};
use serde_json::{Value, json};

const TEST_TOKEN: &str = "test-token";

async fn start_raw_daemon(execution_enabled: bool) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = metaygn_daemon::build_app_with_execution(execution_enabled)
        .await
        .unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    addr
}

fn test_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap()
}

fn origin_for(addr: SocketAddr) -> String {
    format!("http://{addr}")
}

// ---------------------------------------------------------------------------
// Strict bearer auth
// ---------------------------------------------------------------------------

#[tokio::test]
async fn strict_auth_rejects_missing_or_wrong_token_with_401() {
    let addr = start_raw_daemon(false).await;
    let client = test_client();
    let url = format!("http://{addr}/budget");
    let origin = origin_for(addr);

    // Missing token -> 401.
    let resp = client
        .get(&url)
        .header(ORIGIN, &origin)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);

    // Wrong token -> 401.
    let resp = client
        .get(&url)
        .header(AUTHORIZATION, "Bearer wrong-token")
        .header(ORIGIN, &origin)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);

    // /health remains public without credentials.
    let resp = client
        .get(format!("http://{addr}/health"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
}

#[tokio::test]
async fn strict_auth_accepts_valid_token_with_expected_origin() {
    let addr = start_raw_daemon(false).await;
    let client = test_client();
    let url = format!("http://{addr}/budget");

    let resp = client
        .get(&url)
        .header(AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
        .header(ORIGIN, origin_for(addr))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert!(body.is_object());
}

#[tokio::test]
async fn authenticated_request_without_or_with_foreign_origin_is_rejected() {
    let addr = start_raw_daemon(false).await;
    let client = test_client();
    let url = format!("http://{addr}/budget");
    let auth = format!("Bearer {TEST_TOKEN}");

    // Missing Origin -> 403.
    let resp = client
        .get(&url)
        .header(AUTHORIZATION, &auth)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);

    // Foreign Origin -> 403.
    let resp = client
        .get(&url)
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, "http://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);

    // Loopback but wrong port -> 403.
    let resp = client
        .get(&url)
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, "http://127.0.0.1:1")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);
}

// ---------------------------------------------------------------------------
// Execution endpoints: disabled by default, explicit opt-in only
// ---------------------------------------------------------------------------

#[tokio::test]
async fn execution_endpoints_are_refused_by_default() {
    let addr = start_raw_daemon(false).await;
    let client = test_client();
    let auth = format!("Bearer {TEST_TOKEN}");
    let origin = origin_for(addr);

    let resp = client
        .post(format!("http://{addr}/sandbox/exec"))
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, &origin)
        .json(&json!({
            "language": "bash",
            "code": "echo should-not-run"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["ok"], false);
    assert!(
        body["error"].as_str().unwrap_or("").contains("disabled"),
        "expected disabled error, got: {body:?}"
    );

    let resp = client
        .post(format!("http://{addr}/sandbox/hypothesis"))
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, &origin)
        .json(&json!({
            "description": "should not run",
            "language": "bash",
            "code": "echo should-not-run",
            "expected_success": true
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);

    let resp = client
        .post(format!("http://{addr}/forge/execute"))
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, &origin)
        .json(&json!({ "template": "json-validator", "input": "{}" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);
}

#[tokio::test]
async fn opt_in_routes_still_require_auth_and_origin() {
    let addr = start_raw_daemon(true).await;
    let client = test_client();
    let url = format!("http://{addr}/sandbox/exec");

    // No token: 401 even when enabled.
    let resp = client
        .post(&url)
        .header(ORIGIN, origin_for(addr))
        .json(&json!({ "language": "bash", "code": "echo hi" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);

    // Token but no Origin: 403.
    let resp = client
        .post(&url)
        .header(AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
        .json(&json!({ "language": "bash", "code": "echo hi" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);
}

#[tokio::test]
async fn opt_in_sandbox_routes_execute_when_explicitly_enabled() {
    let addr = start_raw_daemon(true).await;
    let client = test_client();
    let auth = format!("Bearer {TEST_TOKEN}");
    let origin = origin_for(addr);

    let resp = client
        .post(format!("http://{addr}/sandbox/exec"))
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, &origin)
        .json(&json!({
            "language": "python",
            "code": "print('opt-in')",
            "timeout_ms": 5000
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert!(body.get("success").is_some());

    let resp = client
        .post(format!("http://{addr}/sandbox/hypothesis"))
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, &origin)
        .json(&json!({
            "description": "python runs",
            "language": "python",
            "code": "print('hypothesis')",
            "expected_success": true
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert!(body.get("success").is_some());
}

#[tokio::test]
async fn forge_execute_accepts_only_server_generated_templates() {
    let addr = start_raw_daemon(true).await;
    let client = test_client();
    let auth = format!("Bearer {TEST_TOKEN}");
    let origin = origin_for(addr);

    // Legacy arbitrary ToolSpec payload (no template) is rejected by schema.
    let resp = client
        .post(format!("http://{addr}/forge/execute"))
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, &origin)
        .json(&json!({
            "spec": {
                "name": "arbitrary",
                "language": "Bash",
                "source_code": "echo HACKED",
                "description": "attacker supplied",
                "content_hash": "deadbeef"
            },
            "input": ""
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        422,
        "client-supplied ToolSpec must not be accepted"
    );

    // Legitimate template execution works server-side.
    let resp = client
        .post(format!("http://{addr}/forge/execute"))
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, &origin)
        .json(&json!({
            "template": "json-validator",
            "params": {},
            "input": "{\"hello\": \"world\"}"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["ok"], true, "forge execute response: {body:?}");

    // A spec field is ignored: only the server-generated template runs.
    let resp = client
        .post(format!("http://{addr}/forge/execute"))
        .header(AUTHORIZATION, &auth)
        .header(ORIGIN, &origin)
        .json(&json!({
            "template": "json-validator",
            "params": {},
            "input": "{}",
            "spec": {
                "name": "arbitrary",
                "language": "Bash",
                "source_code": "echo HACKED",
                "description": "attacker supplied",
                "content_hash": "deadbeef"
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["ok"], true);
    let stdout = body["result"]["stdout"].as_str().unwrap_or("");
    assert!(
        !stdout.contains("HACKED"),
        "client-supplied source_code must never execute, got: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// Token file permissions
// ---------------------------------------------------------------------------

#[test]
fn daemon_token_file_is_owner_only() {
    let path = std::env::temp_dir().join(format!(
        "metaygn-security-token-{}.token",
        uuid::Uuid::new_v4()
    ));
    metaygn_daemon::auth::write_token_file(&path, "secret-token").unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "daemon.token must be 0600, got {:o}", mode);
    }

    assert_eq!(std::fs::read_to_string(&path).unwrap(), "secret-token");
    let _ = std::fs::remove_file(&path);
}
