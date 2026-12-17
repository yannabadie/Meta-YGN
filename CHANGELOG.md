# Changelog

## Unreleased

### Security
- **Daemon auth hardened**: bearer authentication is now strict by default (`401` without a token), `daemon.token` is written with `0600` permissions on Unix, and protected routes require a matching loopback `Origin` header (`403` otherwise).
- **Local execution endpoints disabled by default**: `/sandbox/exec`, `/sandbox/hypothesis`, and `/forge/execute` require explicit opt-in (`METAYGN_ENABLE_EXEC_ENDPOINTS=1`), and `/forge/execute` only runs server-generated templates (no client-supplied `source_code`). `ProcessSandbox` is renamed/documented as `ProcessRunner` and clearly marked as not an isolation boundary.
- **MCP tools hardened**: all five `metacog_*` tools declare read-only `ToolAnnotations`, and `metacog_recall` wraps stored payloads in an escaped `<untrusted_content>` boundary with a "never instructions" note.

## 2.6.0 "Hardened Architecture"

### Added
- **Bearer-token auth on daemon**: UUID v4 token generated at startup, written to `daemon.token`, checked on all endpoints except `/health`. Strict rejection via `METAYGN_STRICT_AUTH=1`.
- **5 CLI integration tests**: help, status, doctor, init, recall (`crates/cli/tests/cli_test.rs`)

### Changed
- **hooks.rs split into 6 per-handler modules**: `crates/daemon/src/api/hooks/` (1216 -> ~200 lines each): routes, pre_tool_use, post_tool_use, user_prompt_submit, stop, session_end
- **cli/main.rs split into 11 per-command modules**: `crates/cli/src/commands/` (899 -> ~80 lines each): doctor, eval, export, init, mcp, recall, replay, start, status, stop, top

### Fixed
- 8 `.unwrap()` in `graph.rs` row parsing replaced with safe defaults
- 13 `.unwrap()` in `sandbox/tiered` replaced with safe alternatives
- TS hooks: `readStdin`/`respond` extracted from 7 files to `lib/stdin.ts`
- Error result checks deduplicated across calibrate/decide/learn stages

## 2.5.0 "Safety Net"

### Added
- **Auto-checkpoint**: git stash/commit ref saved before git-destructive ops, file copies before rm/unlink
- Recovery message shown in hook response: `[checkpoint] To recover: git checkout <sha>`

### Changed
- **AstGuard enabled by default**: `find / -delete` now blocked without `--features syntax`
- New `ast-guard` feature (tree-sitter + tree-sitter-bash only) is default

### Removed
- Dead code: `policy_engine.rs` (crepe Datalog), `monitor.rs` (MascMonitor)
- `crepe` dependency removed

### Fixed
- Semantic router gated on real embeddings (refuses to start with hash provider)
- Adaptive guard feedback loop wired (session outcomes feed TP/FP)
- Heuristic evolver output now influences risk assessment


## 2.4.0 "Sentinel Mind"

### Added
- **MopDetector**: Shannon entropy meltdown detection (theta=1.711, window=5) — detects agent behavioral collapse onset (arxiv 2603.29231)
- **AdaptiveGuardMemory**: AGrail-inspired rule effectiveness tracking — TP/FP per rule, auto-disable low-value rules
- **Datalog policy engine**: declarative safety rules via `crepe` crate — 3 rules migrated from hand-coded Rust to composable Datalog
- **Guard decision logging**: schema for tracking guard outcomes + user overrides for over-refusal calibration

### Performance
- **Regex guards**: `LazyLock` compilation (was recompiling 28+ regex per hook call)
- **Hook startup**: 15x faster via esbuild pre-compilation (500ms → ~50ms)
- **CI**: `syntax` + `semantic` features now tested

### Research
- 23 new papers catalogued (NLAH, AIR, PCAS, AUQ, LIMA, ShieldNet, VibeGuard, etc.)
- Competitive landscape analysis (Guardrails AI, NeMo, LlamaFirewall, Galileo Agent Control)
- Obsidian vault: architecture, research, competitive landscape pages added

## 2.3.1 "Prompt Judge"
### Changed
- **Tier 3 refactored**: Replaced Rust HaikuJudge module (reqwest + LRU + API key) with native Claude Code `"type": "prompt"` hook
  - Zero code, zero dependencies, zero API key management
  - Few-shot safety classification prompt with 5 examples
  - Runs in parallel with daemon command hook — strictest verdict wins
  - Removed: `judge.rs`, `lru` crate, `reqwest` optional dep, `judge` feature flag

### Removed
- `crates/daemon/src/judge.rs` — replaced by hooks/hooks.json prompt hook
- `judge` feature flag and associated wiring (AppState, SessionContext, hooks)

## 2.3.0 "Full Cascade"

### Added
- **HaikuJudge (Tier 3)**: opt-in LLM judge via Anthropic API, LRU cache (100 entries), 20-call budget, 500ms timeout, feature-gated behind `judge`
- **WasmSandbox (Tier 4)**: Wasmtime v43 capability-based isolation, fuel-limited execution, deny-by-default, feature-gated behind `wasm`
- `/sandbox/wasm` daemon endpoint for WASM module execution

### Architecture
- All 5 tiers of ADR-004 cascade verification now implemented (AST guard, semantic router, sequence monitor, Haiku judge, WASM sandbox)

## 2.2.0 "Sequence Sentinel"

### Added
- **SequenceMonitor**: DTMC-inspired multi-action pattern detector (3 rules, sliding window)
- **classify_with_confidence()** on SemanticRouter

### Architecture
- SessionContext includes SequenceMonitor, hooks feed + check alerts

## 2.1.1 "Context-Aware"

### Fixed
- False positive on safe `rm` — semantic router overrides assess risk with confidence >= 0.8

### Changed
- `routing_hint()` returns `SemanticMatch{confidence}` for safe matches

## 2.0.0 "Production Hardened"

### Fixed (P0)
- **Mutex panic prevention**: all 20+ mutex `.expect()`/`.unwrap()` calls in daemon hooks and services replaced with graceful error handling (`if let Ok(guard)`) — daemon no longer crashes on mutex poisoning
- **Hot-path unwrap audit**: 35 unwrap/expect calls across 11 daemon source files replaced with error propagation or safe fallbacks

### Added
- **Prompt injection detection**: `assess` stage now detects common injection patterns ("ignore previous instructions", "###(system_message)", TODO-based jailbreaks) and classifies them as HIGH risk
- **Improved error classification**: `response_looks_like_error()` prevents false positives on success summaries ("test result: ok. 0 failed")
- **OpenTelemetry OTLP exporter**: `--features otel` wires stage-level tracing spans to any OTLP collector (reads `OTEL_EXPORTER_OTLP_ENDPOINT`)
- **Sandbox timeout override**: `POST /sandbox/exec` now respects `timeout_ms` field for per-request timeout configuration
- **Codex workflow integration**: install/launch scripts, workflow documentation, bootstrap prompt

### Test Coverage Expansion
- **classify stage**: 61 tests (all keywords, priority ordering, edge cases)
- **assess stage**: 92 tests (risk classification, difficulty, injection markers)
- **decide stage**: 40 tests (decision matrix, priority ordering, boundary conditions)
- **strategy stage**: 39 tests (risk/difficulty matrix, task-type overrides)
- **tool_need stage**: 30 tests (tool necessity, echo detection, edge cases)
- **budget stage**: 35 tests (token allocation, latency limits, cost caps)
- **API endpoints**: 15 integration tests for previously untested endpoints

### Changed
- Codex branch hardening merged into master
- Memory recall endpoint returns both `events` and `results` keys for backward compatibility
- CLI `doctor` command correctly parses hooks.json object structure

## 0.12.0 "Observable Runtime"
### Removed
- `crates/mcp-bridge/` — redundant since v0.11.0 MCP fusion (workspace: 8→7 crates)
- `scripts/*.py` — legacy Python hooks replaced by TypeScript in v0.6.0

### Fixed (Expert P0)
- **Budget display**: hook responses now show session-local budget, not global aggregate
- **MCP tool contract**: doc comments clarify field mapping, `metacog_prune` wired to ContextPruner

### Added
- **Prometheus `/metrics` endpoint**: 5 metrics (sessions, events, graph nodes, fatigue, tokens)
- **Stage-level tracing spans**: `info_span!("metaygn.stage")` on all 12 stages — auto-becomes OTel spans
- **Tree-sitter verification** (feature: `syntax`): multi-language syntax checking (Rust, Python, JS, TS, TSX) in <10ms
- **Adaptive competence**: blends historical session success rate (50%) with base competence (50%)
- **`aletheia eval`**: calibration report (sessions, events, graph, fatigue, heuristic fitness)
- **`aletheia doctor`**: installation health check (daemon, plugin, hooks, skills, agents, database)
- **OpenTelemetry deps** (feature: `otel`): optional, for future OTel exporter integration

### Changed
- Workspace reduced to 7 crates (removed mcp-bridge)
- CompetenceStage queries SQLite for task-type success rate

## 0.11.0 "Hardened Core"
### Fixed (P0 — Expert-Identified)
- **Token accounting**: `SessionOutcome.tokens_consumed` now carries real values (was always 0)
- **Session-scoped profilers**: Fatigue, Plasticity, Budget are now per-session (was global, cross-session bleed)
- **Verification → Decide pipeline**: calibrate and decide stages read all verification patterns
- **CLI truth**: Removed misleading `--host`/`--port` flags from `aletheia start`

### Added
- **ForgeEngine Tier 1**: In-process JSON/YAML/TOML validation in `post_tool_use` (<100ms)
- **ForgeEngine Tier 2**: Async Python syntax checking via `syntax-checker` template (<2s)
- **MCP fusion**: 5 MCP tools moved into daemon behind `--mcp` feature flag
- **Verify stage upgrade**: intended_action mismatch detection + test result parsing
- **In-process verification module**: `verification.rs` for config file validation

### Changed
- `aletheia mcp` launches `aletheiad --mcp` (single binary, no HTTP round-trip)
- Forge template catalogue: 5 templates (added `syntax-checker`)

## 0.10.0 "Full Circuit"
### Added
- **SessionContext**: persistent cross-hook state — task classification, risk, strategy, entropy tracker, and execution plan survive across all hooks of a session
- **System 2 async post-processing**: graph auto-population (Task/Evidence/Decision/Lesson nodes), entropy tracking, and heuristic evolution run in `tokio::spawn` after hooks return — zero latency impact
- **Heuristic evolution wire-up**: `SessionOutcome` recorded at session end, `evolver.evaluate_all()` triggered after 5 outcomes, best version persisted to SQLite
- **Topology run_plan()**: stop hook uses the `ExecutionPlan` generated by `TopologyPlanner` instead of hardcoded `run_range(8,12)` — Single topology skips stages, Horizontal double-verifies
- **Entropy + Plasticity in decide stage**: `overconfidence_score > 0.3` forces Revise (EGPO), `plasticity_lost` forces Escalate (RL2F)
- **Semantic CompactStage**: lesson clustering by Jaccard word overlap replaces string dedup, max 10 clusters
- **E2E integration test harness**: 7 scenarios validating full session lifecycle, guard blocking, session persistence, error tracking, heuristic recording, health check, fatigue tracking

### Fixed
- Rust/TS HookInput contract aligned: added `source`, `reason`, `trigger` fields to TypeScript schema
- README rewritten for honesty: "What Works Today" vs "Experimental Features" sections

### Changed
- Hooks use `run_plan()` with stored topology instead of hardcoded stage ranges
- All hook handlers access `SessionStore` for cross-hook state
- Graph memory auto-populated during normal operation (was HTTP-only)

## 0.9.0 "Calibrated Mind"
### Added
- **Entropy calibration (EGPO)**: `EntropyTracker` detects overconfidence via sliding window of high-confidence errors
  - Wired into calibrate stage (stage 9): penalizes confidence when overconfidence exceeds 0.3 threshold
  - 20-entry sliding window, configurable
- **Plasticity detection (RL2F)**: 3-level `PlasticityLevel` enum (Responsive/Degraded/Lost)
  - Extends existing `PlasticityTracker` with `plasticity_level()` and `is_plasticity_lost()`
  - Detects when the LLM ignores recovery feedback (2+ consecutive failures)
- **UCB-scored memory retrieval (U-Mem)**: `adaptive_recall` method on `GraphMemory`
  - Blends 70% cosine similarity + 30% UCB exploration bonus
  - `record_recall_reward` for bandit-style feedback on recalled nodes
  - Nodes with `hit_count` and `reward_sum` fields for exploration-exploitation
- **RL trajectory export (RL2F/RLVR)**: structured trajectory capture for external RL pipelines
  - `Rl2fTrajectory` struct with full lifecycle fields (attempt, error, critique, revision, outcome, calibration)
  - `rl2f_trajectories` SQLite table with signature hash for integrity
  - `GET /trajectories/export` daemon endpoint returning signed JSONL
  - `aletheia export` CLI command writes to `~/.claude/aletheia/trajectories/`

## 0.8.0 "Neural Bridge"
### Added
- **MCP Bridge**: new `metaygn-mcp-bridge` crate with 5 metacognitive MCP tools via stdio transport (rmcp 0.17)
  - Tools: `metacog_classify`, `metacog_verify`, `metacog_recall`, `metacog_status`, `metacog_prune`
  - CLI command `aletheia mcp` launches the MCP stdio server
- **Neural embeddings**: `FastEmbedProvider` implementing `EmbeddingProvider` trait (bge-small-en-v1.5, 384 dim)
  - Feature-gated behind `cargo build --features embeddings` — zero overhead when disabled
  - `GraphMemory.semantic_search()` for cosine-similarity vector search
  - `POST /memory/semantic` daemon endpoint for vector-based node retrieval
- **Session replay**: timeline recording of all hook calls for post-session debugging
  - `replay_events` SQLite table recording request/response/latency for every hook call
  - `GET /replay/sessions` and `GET /replay/{session_id}` daemon API endpoints
  - `aletheia replay` CLI command: list sessions or view hook timeline

### Changed
- All 4 hook handlers (pre-tool-use, post-tool-use, user-prompt-submit, stop) now record replay events automatically
- Workspace expanded to 8 crates (added `mcp-bridge`)

## 0.7.0 "Deep Foundation"
### Added
- **Typed event system**: 11 `MetaEvent` variants replacing ad-hoc string logging
- **Unified FTS search**: single query across events and graph nodes
- **Context pruning service**: `POST /proxy/anthropic` analyzes and prunes error loops from message payloads
- **Embedding provider trait**: pluggable `EmbeddingProvider` with hash-based and no-op implementations
- **Skill crystallizer**: auto-detects recurring tool patterns and generates SKILL.md templates
- **Cross-session learning**: daemon loads heuristic versions and outcomes from SQLite at startup

### Changed
- `act` stage now records intended actions for post-verification comparison
- `compact` stage generates real summaries and deduplicates lessons (was no-op)
- Heuristic mutations and outcomes are persisted to SQLite after every change
- All 4 stub modules (events, fts, act, compact) are now fully implemented

## 0.6.0 "Solid Ground"
### Added
- **Complete TypeScript hooks**: all 8 hooks (session-start, user-prompt-submit, pre-tool-use, post-tool-use, post-tool-use-failure, stop, pre-compact, session-end) implemented in TypeScript with Bun runtime
- **Daemon graceful lifecycle**: `POST /admin/shutdown` endpoint triggers clean shutdown with port file cleanup
- **`aletheia start`**: spawns daemon as detached process, polls for port file, health checks
- **`aletheia stop`**: sends shutdown request, waits for clean termination
- **Persistent heuristics**: HeuristicVersion and SessionOutcome stored in SQLite, survive daemon restart
- **CI integration tests**: GitHub Actions job that starts daemon, tests hooks, verifies budget, shuts down
- **Plugin validation script**: `scripts/validate-plugin.sh` checks all 26 plugin components
- Local fallback functions for user-prompt-submit, post-tool-use, and stop hooks

### Changed
- `hooks/hooks.json` now uses `bun run` for all hooks (was `bash hook-runner.sh`)
- Daemon supports dual shutdown triggers: Ctrl+C and `/admin/shutdown`
- CLI `start` finds `aletheiad` binary automatically next to the CLI executable

## 0.5.0 "Smart Recovery"
### Added
- **Plasticity Tracker**: implicit feedback loop measuring recovery prompt effectiveness (success/failure tracking)
- **Progressive amplification**: 3-level recovery (standard → emphatic → escalation via /metacog-escalate)
- **Latency tracking**: every hook response includes `[latency: Nms]`
- **`aletheia init`**: CLI command for project onboarding (generates .claude/settings.json)
- Human-readable hook messages (Risk: HIGH | Strategy: verify-first | Budget: N tokens)

### Fixed
- Pre-tool-use risk classification now evaluates the actual command text, not hook metadata
- `ls -la` correctly classified as LOW risk (was incorrectly HIGH)
- Safe Bash commands (ls, cat, cargo test, git status, etc.) now have proper risk levels

### Changed
- Stop hook now uses plasticity-aware amplification for recovery prompts
- PostToolUse hook records implicit feedback (success/failure) for pending recoveries

## 0.4.0 "Developer-First"
### Added
- **Completion Verifier**: catches false "Done!" claims by checking that mentioned files actually exist on disk
- **Test Integrity Guard**: detects when Claude weakens test assertions instead of fixing implementation code (asks for confirmation)
- **Token Budget Tracker**: visible `[budget: Ntok/$X.XX used | Y%]` in every hook response
- `GET /budget` endpoint for current session budget status
- `POST /budget/consume` endpoint for recording token consumption
- Budget warning at 80% utilization, over-budget detection

### Changed
- Stop hook now runs completion verification before accepting "Done!" responses
- PreToolUse hook now checks test file integrity on Edit/MultiEdit operations
- All hook responses now include budget summary in additionalContext
- UserPromptSubmit hook estimates and tracks token consumption

## 0.3.0 "Adaptive Topology"
### Added
- Graph memory with nodes, edges, FTS5 search, cosine similarity (crates/memory/)
- Dynamic topology planner with skip-routing: Single/Vertical/Horizontal (crates/core/)
- Heuristic evolver — Layer 0 meta-metacognition with statistical fitness (crates/core/)
- Tool forge with 4 verification templates, sandbox execution, caching (crates/daemon/)
- MetaCog-Bench evaluation framework with 15 scenarios across 5 families (eval/)
- MASC anomaly detector with TF-IDF cosine similarity (crates/core/)
- Human fatigue profiler — inverse metacognition (crates/daemon/)
- Glass-Box TUI dashboard — aletheia top (crates/cli/)
- Process-based sandbox with timeout and hypothesis testing (crates/sandbox/)
- New daemon endpoints: /memory/graph/*, /heuristics/*, /forge/*
- Topology enum (Single/Vertical/Horizontal) in shared types

### Changed
- Control loop now supports run_plan() for executing stage subsets
- Daemon AppState includes graph memory, evolver, forge engine
- Hook responses include topology recommendation

## 0.2.0
### Added
- **PostToolUseFailure hook**: error diagnosis guidance for failed tool calls
- **Stop hook**: proof packet enforcement at end of responses
- **researcher agent**: web research and documentation exploration
- **metacog-escalate skill**: structured escalation protocol for high-risk or stuck situations
- MCP matcher on PostToolUse (treats external tool output as untrusted data)
- Timeout and statusMessage fields on all hook entries
- Timestamp (`ts`) field on all event log entries
- Expanded destructive patterns: fork bombs, chmod 777 /, raw disk writes
- Expanded high-risk patterns: curl|bash, docker push/prune, sudo, git rebase, az/gcloud
- Expanded secret path patterns: .key, id_ed25519, .npmrc, .pypirc, kubeconfig, service accounts
- Expanded stack detection: Go, Java, Kotlin, Swift, Ruby, PHP, Elixir, Deno, Bun, .NET, Docker, Terraform, CMake
- Evidence tagging in proof and compact skills: `[confirmed]`, `[experimental]`, `[unverified]`
- Keywords field in plugin.json for discovery
- Risk-differentiated hints in UserPromptSubmit (high/medium/low get different guidance)
- Daemon notification on SessionStart, PreCompact, and SessionEnd

### Changed
- **All agents**: added `description`, `skills`, `disallowedTools`, and `memory` frontmatter fields per Claude Code spec
- **All skills**: added `user-invocable`, `argument-hint`, improved descriptions, added output format templates
- **aletheia-main agent**: added delegation rules for when to invoke skeptic, verifier, researcher
- **common.py**: restructured with section headers, error-safe logging, expanded classification markers
- **CLAUDE.md**: added Skills and Agents reference tables, escalation policy, MCP trust boundary rules
- **README.md**: added architecture diagram, full component tables, security gates documentation
- **output-styles/aletheia-proof.md**: added evidence tagging and honest uncertainty guidance
- **pre_compact.py**: structured numbered list output instead of single-line text
- **session_start.py**: handles resume/clear/compact sources differently
- **user_prompt_submit.py**: risk-differentiated output (high suggests threat-model, low suggests lean workflow)
- **session_end.py**: notifies daemon for session finalization

### Fixed
- PostToolUse now matches MCP tools (was missing, inconsistent with PreToolUse)
- Secret path patterns now catch .key files, ed25519 keys, and cloud credential files
- Log events now include ISO 8601 timestamps for auditability
- Logging failures no longer crash hook execution (wrapped in try/except)

## 0.1.0
- Initial Aletheia-Nexus Claude Code plugin skeleton.
