use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};

/// Port file location: ~/.claude/aletheia/daemon.port
pub fn port_file_path() -> Result<PathBuf> {
    let home = dirs::home_dir().context("could not determine home directory")?;
    Ok(home.join(".claude").join("aletheia").join("daemon.port"))
}

/// Token file location: ~/.claude/aletheia/daemon.token
pub fn token_file_path() -> Result<PathBuf> {
    let home = dirs::home_dir().context("could not determine home directory")?;
    Ok(home.join(".claude").join("aletheia").join("daemon.token"))
}

/// Read the daemon port from the port file.
/// Returns None if the file doesn't exist or can't be parsed.
pub fn read_daemon_port() -> Option<u16> {
    let path = port_file_path().ok()?;
    let contents = std::fs::read_to_string(path).ok()?;
    contents.trim().parse::<u16>().ok()
}

/// Read the daemon auth token from the token file.
/// Returns None if the file doesn't exist or can't be read.
pub fn read_daemon_token() -> Option<String> {
    let path = token_file_path().ok()?;
    let contents = std::fs::read_to_string(path).ok()?;
    let token = contents.trim().to_string();
    if token.is_empty() { None } else { Some(token) }
}

/// Build a reqwest client with a 2-second timeout.
///
/// If a daemon token file exists, the client automatically attaches an
/// `Authorization: Bearer <token>` header to every request, and attaches the
/// matching loopback `Origin` header when the daemon port is known.
pub fn http_client() -> Result<reqwest::Client> {
    match read_daemon_port() {
        Some(port) => http_client_for_port(port),
        None => http_client_inner(None),
    }
}

/// Build a reqwest client targeting a specific daemon port, with bearer token
/// and the expected loopback `Origin` header attached.
pub fn http_client_for_port(port: u16) -> Result<reqwest::Client> {
    http_client_inner(Some(port))
}

fn http_client_inner(port: Option<u16>) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(2));
    let mut headers = reqwest::header::HeaderMap::new();

    if let Some(token) = read_daemon_token()
        && let Ok(val) = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}"))
    {
        headers.insert(reqwest::header::AUTHORIZATION, val);
    }
    if let Some(port) = port
        && let Ok(val) = reqwest::header::HeaderValue::from_str(&format!("http://127.0.0.1:{port}"))
    {
        headers.insert(reqwest::header::ORIGIN, val);
    }
    if !headers.is_empty() {
        builder = builder.default_headers(headers);
    }

    builder.build().context("failed to build HTTP client")
}
