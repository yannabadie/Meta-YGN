use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use metaygn_core::heuristics::evolver::{HeuristicEvolver, HeuristicVersion};
use metaygn_core::heuristics::fitness::{FitnessScore, SessionOutcome};
use metaygn_core::runner::ControlLoop;
use metaygn_memory::embeddings::{EmbeddingProvider, HashEmbedProvider};
use metaygn_memory::graph::GraphMemory;
use metaygn_memory::store::MemoryStore;
use metaygn_sandbox::ProcessRunner;
use metaygn_shared::budget_tracker::SessionBudget;
use metaygn_verifiers::adaptive::AdaptiveGuardMemory;
use metaygn_verifiers::guard_pipeline::GuardPipeline;

use crate::forge::ForgeEngine;
use crate::profiler::fatigue::FatigueProfiler;
use crate::profiler::plasticity::PlasticityTracker;
use crate::session::SessionStore;

/// Environment variable that explicitly opts in to the local code-execution
/// HTTP endpoints (`/sandbox/exec`, `/sandbox/hypothesis`, `/forge/execute`).
///
/// These endpoints run subprocesses on the host without isolation, so they are
/// disabled unless this variable is set to `1` or `true`.
pub const ENABLE_EXEC_ENDPOINTS_ENV: &str = "METAYGN_ENABLE_EXEC_ENDPOINTS";

/// Return `true` only when execution endpoints have been explicitly enabled.
pub fn execution_endpoints_enabled() -> bool {
    std::env::var(ENABLE_EXEC_ENDPOINTS_ENV)
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Shared application state for the daemon.
#[derive(Clone)]
pub struct AppState {
    pub memory: Arc<MemoryStore>,
    pub control_loop: Arc<ControlLoop>,
    pub guard_pipeline: Arc<GuardPipeline>,
    pub sandbox: Arc<ProcessRunner>,
    /// Whether the opt-in local code-execution endpoints are enabled.
    pub execution_enabled: bool,
    pub fatigue: Arc<Mutex<FatigueProfiler>>,
    pub graph: Arc<GraphMemory>,
    pub evolver: Arc<Mutex<HeuristicEvolver>>,
    pub forge: Arc<Mutex<ForgeEngine>>,
    pub budget: Arc<Mutex<SessionBudget>>,
    pub plasticity: Arc<Mutex<PlasticityTracker>>,
    pub sessions: Arc<SessionStore>,
    pub guard_memory: Arc<Mutex<AdaptiveGuardMemory>>,
    pub embedding: Arc<dyn EmbeddingProvider>,
    #[cfg(feature = "semantic")]
    pub router: Option<std::sync::Arc<crate::semantic_router::SemanticRouter>>,
}

impl AppState {
    /// Load persisted heuristic versions and outcomes from SQLite into the evolver.
    async fn load_persisted_heuristics(memory: &MemoryStore, evolver: &mut HeuristicEvolver) {
        // Load persisted heuristic versions
        if let Ok(versions) = memory.load_heuristics().await {
            for (id, generation, parent_id, fitness_json, rw_json, ss_json, created_at) in &versions
            {
                if let (Ok(fitness), Ok(risk_weights), Ok(strategy_scores)) = (
                    serde_json::from_str::<FitnessScore>(fitness_json),
                    serde_json::from_str::<HashMap<String, f64>>(rw_json),
                    serde_json::from_str::<HashMap<String, f64>>(ss_json),
                ) {
                    let version = HeuristicVersion {
                        id: id.clone(),
                        generation: *generation,
                        parent_id: parent_id.clone(),
                        fitness,
                        risk_weights,
                        strategy_scores,
                        created_at: created_at.clone(),
                    };
                    evolver.restore_version(version);
                }
            }
            tracing::info!("Loaded {} heuristic versions from SQLite", versions.len());
        }

        // Load persisted outcomes
        if let Ok(outcomes) = memory.load_recent_outcomes(50).await {
            for outcome_json in &outcomes {
                if let Ok(outcome) = serde_json::from_value::<SessionOutcome>(outcome_json.clone())
                {
                    evolver.record_outcome(outcome);
                }
            }
            tracing::info!("Loaded {} session outcomes from SQLite", outcomes.len());
        }
    }

    /// Create a new AppState backed by an in-memory SQLite database.
    /// Useful for tests.
    pub async fn new_in_memory() -> Result<Self> {
        Self::new_in_memory_with_execution(execution_endpoints_enabled()).await
    }

    /// Create a new in-memory AppState with an explicit execution-endpoint
    /// opt-in flag (used by tests to verify both refusal and opt-in modes).
    pub async fn new_in_memory_with_execution(execution_enabled: bool) -> Result<Self> {
        let store = MemoryStore::open_in_memory().await?;
        let graph = GraphMemory::open_in_memory().await?;
        let sandbox = Arc::new(ProcessRunner::with_defaults());

        let mut evolver = HeuristicEvolver::new(20);
        Self::load_persisted_heuristics(&store, &mut evolver).await;

        #[cfg(feature = "embeddings")]
        let embedding: Arc<dyn EmbeddingProvider> = {
            match metaygn_memory::fastembed_provider::FastEmbedProvider::new() {
                Ok(p) => {
                    tracing::info!("Embedding provider: fastembed ({}d)", p.dimension());
                    Arc::new(p)
                }
                Err(e) => {
                    tracing::warn!("fastembed init failed: {e}, falling back to hash");
                    Arc::new(HashEmbedProvider::new(128))
                }
            }
        };
        #[cfg(not(feature = "embeddings"))]
        let embedding: Arc<dyn EmbeddingProvider> = Arc::new(HashEmbedProvider::new(128));

        #[cfg(feature = "semantic")]
        let router = if embedding.provider_name() != "hash" {
            Some(std::sync::Arc::new(
                crate::semantic_router::SemanticRouter::new(embedding.clone()),
            ))
        } else {
            tracing::warn!(
                "SemanticRouter disabled: hash embeddings provide no semantic similarity. \
                 Enable --features embeddings for real classification."
            );
            None
        };

        let guard_memory = Arc::new(Mutex::new(AdaptiveGuardMemory::new()));

        Ok(Self {
            memory: Arc::new(store),
            control_loop: Arc::new(ControlLoop::new()),
            guard_pipeline: Arc::new(GuardPipeline::new()),
            sandbox: sandbox.clone(),
            execution_enabled,
            fatigue: Arc::new(Mutex::new(FatigueProfiler::with_defaults())),
            graph: Arc::new(graph),
            evolver: Arc::new(Mutex::new(evolver)),
            forge: Arc::new(Mutex::new(ForgeEngine::new(sandbox))),
            budget: Arc::new(Mutex::new(SessionBudget::new(100_000, 1.00))),
            plasticity: Arc::new(Mutex::new(PlasticityTracker::new())),
            sessions: Arc::new(SessionStore::new()),
            guard_memory,
            embedding,
            #[cfg(feature = "semantic")]
            router,
        })
    }

    /// Create a new AppState backed by a file-based SQLite database.
    pub async fn new(db_path: &str) -> Result<Self> {
        Self::new_with_execution(db_path, execution_endpoints_enabled()).await
    }

    /// Create a new file-backed AppState with an explicit execution-endpoint
    /// opt-in flag.
    pub async fn new_with_execution(db_path: &str, execution_enabled: bool) -> Result<Self> {
        let store = MemoryStore::open(db_path).await?;
        // Graph memory shares the same directory as the main store.
        let graph_path = format!("{db_path}.graph.db");
        let graph = GraphMemory::open(&graph_path).await?;
        let sandbox = Arc::new(ProcessRunner::with_defaults());

        let mut evolver = HeuristicEvolver::new(20);
        Self::load_persisted_heuristics(&store, &mut evolver).await;

        #[cfg(feature = "embeddings")]
        let embedding: Arc<dyn EmbeddingProvider> = {
            match metaygn_memory::fastembed_provider::FastEmbedProvider::new() {
                Ok(p) => {
                    tracing::info!("Embedding provider: fastembed ({}d)", p.dimension());
                    Arc::new(p)
                }
                Err(e) => {
                    tracing::warn!("fastembed init failed: {e}, falling back to hash");
                    Arc::new(HashEmbedProvider::new(128))
                }
            }
        };
        #[cfg(not(feature = "embeddings"))]
        let embedding: Arc<dyn EmbeddingProvider> = Arc::new(HashEmbedProvider::new(128));

        #[cfg(feature = "semantic")]
        let router = if embedding.provider_name() != "hash" {
            Some(std::sync::Arc::new(
                crate::semantic_router::SemanticRouter::new(embedding.clone()),
            ))
        } else {
            tracing::warn!(
                "SemanticRouter disabled: hash embeddings provide no semantic similarity. \
                 Enable --features embeddings for real classification."
            );
            None
        };

        let guard_memory = Arc::new(Mutex::new(AdaptiveGuardMemory::new()));

        Ok(Self {
            memory: Arc::new(store),
            control_loop: Arc::new(ControlLoop::new()),
            guard_pipeline: Arc::new(GuardPipeline::new()),
            sandbox: sandbox.clone(),
            execution_enabled,
            fatigue: Arc::new(Mutex::new(FatigueProfiler::with_defaults())),
            graph: Arc::new(graph),
            evolver: Arc::new(Mutex::new(evolver)),
            forge: Arc::new(Mutex::new(ForgeEngine::new(sandbox))),
            budget: Arc::new(Mutex::new(SessionBudget::new(100_000, 1.00))),
            plasticity: Arc::new(Mutex::new(PlasticityTracker::new())),
            sessions: Arc::new(SessionStore::new()),
            guard_memory,
            embedding,
            #[cfg(feature = "semantic")]
            router,
        })
    }
}
