//! Authentication and local-origin middleware for the daemon HTTP server.
//!
//! At startup the daemon generates a random token, writes it to
//! `~/.claude/aletheia/daemon.token` with `0600` permissions on Unix, and
//! installs this middleware on every route **except** `/health`.
//!
//! Authentication is **strict by default**: any request missing a valid
//! `Authorization: Bearer <token>` header is rejected with `401 Unauthorized`.
//! Requests on protected routes must also carry an `Origin` header matching the
//! loopback `Host` authority of the daemon; a missing or unexpected `Origin` is
//! rejected with `403 Forbidden`. This prevents a browser page (including a
//! page served from another local port) from driving the local daemon.

use std::path::Path;

use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::Response,
};

/// Holds the expected bearer token for the running daemon instance.
#[derive(Clone, Debug)]
pub struct AuthToken(pub String);

/// Write the daemon bearer token to `path`, enforcing `0600` permissions on
/// Unix (owner read/write only).
///
/// Using `OpenOptions::mode` only applies when the file is created, so the
/// permissions are also tightened explicitly afterwards to fix pre-existing
/// files created with a broader umask.
pub fn write_token_file(path: &Path, token: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true).mode(0o600);
        let mut file = options.open(path)?;
        file.write_all(token.as_bytes())?;
        file.sync_all()?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, token)
    }
}

/// Constant-time byte comparison for the bearer token.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Validate that the request carries the expected `Origin` for a loopback
/// daemon route.
///
/// The `Origin` header must be present and must be `http://<authority>` where
/// `<authority>` exactly matches the request's `Host` header (case-insensitive)
/// and is a loopback authority (`127.0.0.1`, `localhost`, or `[::1]`, with an
/// optional non-zero port).
pub fn is_expected_origin(headers: &HeaderMap) -> bool {
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    match (origin, host) {
        (Some(origin), Some(host)) => origin_matches_host(origin, host),
        _ => false,
    }
}

/// Return `true` when `origin` is the loopback HTTP origin for `host`.
pub fn origin_matches_host(origin: &str, host: &str) -> bool {
    let origin = origin.trim();
    let host = host.trim();

    let Some((scheme, authority)) = origin.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    if authority.is_empty() || authority.contains(['/', '?', '#', '@']) {
        return false;
    }
    if !authority.eq_ignore_ascii_case(host) {
        return false;
    }
    is_loopback_authority(authority)
}

/// Check that an authority is `127.0.0.1`, `localhost`, or `[::1]` with an
/// optional non-zero numeric port.
fn is_loopback_authority(authority: &str) -> bool {
    let (host_part, port_part) = if let Some(rest) = authority.strip_prefix('[') {
        let Some((host, after)) = rest.split_once(']') else {
            return false;
        };
        let port = match after {
            "" => None,
            s if s.starts_with(':') => Some(&s[1..]),
            _ => return false,
        };
        (format!("[{host}]"), port)
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        if host.contains(':') {
            return false;
        }
        (host.to_string(), Some(port))
    } else {
        (authority.to_string(), None)
    };

    if let Some(port) = port_part {
        if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        if port.parse::<u16>().map(|p| p == 0).unwrap_or(true) {
            return false;
        }
    }

    let host_lower = host_part.to_ascii_lowercase();
    matches!(host_lower.as_str(), "127.0.0.1" | "localhost" | "[::1]")
}

/// Axum middleware that enforces strict bearer authentication and validates
/// the local `Origin` on all routes except `/health`.
pub async fn auth_middleware(
    State(token): State<AuthToken>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // /health is always public so monitoring tools work without a token.
    if req.uri().path() == "/health" {
        return Ok(next.run(req).await);
    }

    let provided = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let token_ok = provided
        .map(|t| constant_time_eq(t.as_bytes(), token.0.as_bytes()))
        .unwrap_or(false);

    if !token_ok {
        tracing::warn!(
            path = %req.uri().path(),
            "rejecting unauthenticated request (strict auth enabled)"
        );
        return Err(StatusCode::UNAUTHORIZED);
    }

    if !is_expected_origin(req.headers()) {
        tracing::warn!(
            path = %req.uri().path(),
            "rejecting request with missing or unexpected Origin"
        );
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_token_is_cloneable() {
        let t = AuthToken("test-token".to_string());
        let t2 = t.clone();
        assert_eq!(t.0, t2.0);
    }

    #[test]
    fn constant_time_eq_matches() {
        assert!(constant_time_eq(b"secret-token", b"secret-token"));
        assert!(!constant_time_eq(b"secret-token", b"secret-tokeN"));
        assert!(!constant_time_eq(b"secret-token", b"secret"));
        assert!(constant_time_eq(b"", b""));
    }

    #[test]
    fn origin_matches_expected_loopback_host() {
        assert!(origin_matches_host(
            "http://127.0.0.1:43123",
            "127.0.0.1:43123"
        ));
        assert!(origin_matches_host(
            "http://localhost:43123",
            "localhost:43123"
        ));
        assert!(origin_matches_host("http://[::1]:43123", "[::1]:43123"));
    }

    #[test]
    fn origin_rejects_missing_foreign_and_malformed_values() {
        assert!(!origin_matches_host(
            "https://127.0.0.1:43123",
            "127.0.0.1:43123"
        ));
        assert!(!origin_matches_host("http://evil.example", "evil.example"));
        assert!(!origin_matches_host(
            "http://127.0.0.1:3000",
            "127.0.0.1:43123"
        ));
        assert!(!origin_matches_host(
            "http://127.0.0.1:43123/path",
            "127.0.0.1:43123"
        ));
        assert!(!origin_matches_host(
            "http://user@127.0.0.1:43123",
            "127.0.0.1:43123"
        ));
        assert!(!origin_matches_host("null", "127.0.0.1:43123"));
        assert!(!origin_matches_host("http://127.0.0.1:0", "127.0.0.1:0"));
    }

    #[test]
    fn is_expected_origin_requires_origin_header() {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, "127.0.0.1:5555".parse().unwrap());
        assert!(!is_expected_origin(&headers));
        headers.insert(header::ORIGIN, "http://127.0.0.1:5555".parse().unwrap());
        assert!(is_expected_origin(&headers));
    }

    #[test]
    fn write_token_file_sets_content_and_permissions() {
        let path =
            std::env::temp_dir().join(format!("metaygn-token-test-{}.token", uuid::Uuid::new_v4()));
        write_token_file(&path, "token-value").expect("token file should be written");

        let content = std::fs::read_to_string(&path).expect("token file should be readable");
        assert_eq!(content, "token-value");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "token file must be 0600, got {:o}", mode);

            // A pre-existing file with broad permissions must be tightened too.
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            write_token_file(&path, "rotated").unwrap();
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "token file must remain 0600, got {:o}", mode);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "rotated");
        }

        let _ = std::fs::remove_file(&path);
    }
}
