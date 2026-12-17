import pytest
import httpx
import os

DAEMON_PORT = os.environ.get("METAYGN_PORT", "9000")
DAEMON_URL = f"http://127.0.0.1:{DAEMON_PORT}"
DAEMON_TOKEN_FILE = os.path.expanduser("~/.claude/aletheia/daemon.token")


def _auth_headers() -> dict[str, str]:
    headers = {"Origin": DAEMON_URL}
    try:
        with open(DAEMON_TOKEN_FILE, encoding="utf-8") as handle:
            token = handle.read().strip()
        if token:
            headers["Authorization"] = f"Bearer {token}"
    except OSError:
        pass
    return headers

@pytest.fixture
def client():
    """HTTP client for daemon API."""
    return httpx.Client(base_url=DAEMON_URL, timeout=5.0, headers=_auth_headers())

@pytest.fixture
def daemon_available(client):
    """Skip test if daemon is not running."""
    try:
        r = client.get("/health")
        if r.status_code != 200:
            pytest.skip("Daemon not running")
    except httpx.ConnectError:
        pytest.skip("Daemon not running")
