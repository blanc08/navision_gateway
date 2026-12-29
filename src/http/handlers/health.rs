use laravel::config::Section;
use laravel::http::StatusCode;
use laravel::prelude::*;
use serde_json::json;

use crate::config::navision::NavisionConfig;
use crate::services::navision::{HealthResponse, NavisionDataSource};

pub async fn show(
    config: Section<NavisionConfig>,
    reader: Inject<dyn NavisionDataSource>,
) -> Response {
    match reader.ping().await {
        Ok(latency_ms) => Json(HealthResponse {
            status: "ok",
            database: "connected",
            latency_ms,
            company_prefix: config.company_prefix.clone(),
        })
        .into_response(),
        Err(err) => {
            tracing::error!(error = %err, "Navision health check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "status": "error",
                    "database": "disconnected",
                    "message": err.to_string(),
                })),
            )
                .into_response()
        }
    }
}
