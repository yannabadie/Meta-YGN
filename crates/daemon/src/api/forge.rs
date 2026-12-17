//! Forge API endpoints.
//!
//! Exposes the [`ForgeEngine`] for generating tools from templates,
//! executing generated tools (opt-in only), and listing available templates.

use std::collections::HashMap;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Json;
use axum::{
    Router,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::sandbox::execution_disabled;
use crate::app_state::AppState;
use crate::forge::list_templates;

// ---------------------------------------------------------------------------
// Request types
// ---------------------------------------------------------------------------

/// Body for `POST /forge/generate`.
#[derive(Deserialize)]
pub struct GenerateRequest {
    pub template: String,
    #[serde(default)]
    pub params: HashMap<String, String>,
}

/// Body for `POST /forge/execute`.
///
/// The server generates the `ToolSpec` itself from a known template name and
/// parameters. A client-supplied `spec`/`source_code` is intentionally not
/// accepted: arbitrary source code must never be executed via this route.
#[derive(Deserialize)]
pub struct ExecuteRequest {
    pub template: String,
    #[serde(default)]
    pub params: HashMap<String, String>,
    #[serde(default)]
    pub input: String,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

/// POST /forge/generate -- Generate a tool from a named template.
async fn generate(State(state): State<AppState>, Json(req): Json<GenerateRequest>) -> Json<Value> {
    let Ok(mut forge) = state.forge.lock() else {
        tracing::warn!("forge mutex poisoned");
        return Json(json!({ "ok": false, "error": "forge mutex poisoned" }));
    };
    match forge.generate(&req.template, &req.params) {
        Ok(spec) => {
            let spec_json = serde_json::to_value(&spec).unwrap_or_default();
            Json(json!({ "ok": true, "spec": spec_json }))
        }
        Err(e) => Json(json!({ "ok": false, "error": e.to_string() })),
    }
}

/// POST /forge/execute -- Generate a template server-side and execute it.
///
/// Disabled by default; requires `METAYGN_ENABLE_EXEC_ENDPOINTS=1`. Even when
/// enabled, only server-side templates from `generate` can be executed.
async fn execute(
    State(state): State<AppState>,
    Json(req): Json<ExecuteRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if !state.execution_enabled {
        return Err(execution_disabled());
    }

    // Generate the spec server-side from the template catalogue. We drop the
    // mutex before the async execution.
    let spec = {
        let Ok(mut forge) = state.forge.lock() else {
            tracing::warn!("forge mutex poisoned");
            return Ok(Json(
                json!({ "ok": false, "error": "forge mutex poisoned" }),
            ));
        };
        match forge.generate(&req.template, &req.params) {
            Ok(spec) => spec,
            Err(e) => return Ok(Json(json!({ "ok": false, "error": e.to_string() }))),
        }
    };

    // Build a temporary ForgeEngine that shares the same sandbox.
    let tmp_forge = crate::forge::ForgeEngine::new(state.sandbox.clone());
    match tmp_forge.execute(&spec, &req.input).await {
        Ok(result) => {
            let result_json = serde_json::to_value(&result).unwrap_or_default();
            Ok(Json(json!({ "ok": true, "result": result_json })))
        }
        Err(e) => Ok(Json(json!({ "ok": false, "error": e.to_string() }))),
    }
}

/// GET /forge/templates -- List available template names.
async fn templates() -> Json<Value> {
    let names = list_templates();
    let items: Vec<Value> = names
        .into_iter()
        .filter_map(|name| {
            let tmpl = crate::forge::get_template(name)?;
            Some(json!({
                "name": tmpl.name,
                "description": tmpl.description,
                "language": format!("{:?}", tmpl.language),
                "params": tmpl.params,
            }))
        })
        .collect();
    Json(json!({ "templates": items }))
}

// ---------------------------------------------------------------------------
// Router
// ---------------------------------------------------------------------------

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/forge/generate", post(generate))
        .route("/forge/execute", post(execute))
        .route("/forge/templates", get(templates))
}
