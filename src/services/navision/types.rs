use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};
use thiserror::Error;

use super::registry::NavisionEntity;

#[derive(Debug, Clone)]
pub struct EntityPageRequest {
    pub entity: NavisionEntity,
    pub after: Option<String>,
    pub limit: usize,
    pub filters: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntityPageResponse {
    pub entity: &'static str,
    pub source_table: String,
    pub rows: Vec<Map<String, Value>>,
    pub count: usize,
    pub next_cursor: Option<String>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntitySummary {
    pub entity: &'static str,
    pub source_table: String,
    pub columns: &'static [&'static str],
    pub filterable_params: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub database: &'static str,
    pub latency_ms: u128,
    pub company_prefix: String,
}

#[derive(Debug, Error)]
pub enum NavisionError {
    #[error("Invalid cursor: {0}")]
    InvalidCursor(String),

    #[error("Invalid filter `{param}`: {reason}")]
    InvalidFilter { param: String, reason: String },

    #[error("Navision SQL Server connection error: {0}")]
    Connection(String),

    #[error("Navision SQL Server query error: {0}")]
    Query(String),

    #[error("Navision SQL Server query timed out")]
    Timeout,
}

pub fn validate_cursor(raw: &str) -> Result<String, NavisionError> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);

    if stripped.is_empty() {
        return Err(NavisionError::InvalidCursor("cursor cannot be empty".into()));
    }

    if stripped.len() < 2 || stripped.len() > 32 || !stripped.len().is_multiple_of(2) {
        return Err(NavisionError::InvalidCursor(
            "cursor must be an even-length hexadecimal string between 2 and 32 characters".into(),
        ));
    }

    if !stripped.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(NavisionError::InvalidCursor(
            "cursor must contain only hexadecimal characters (0-9, A-F)".into(),
        ));
    }

    Ok(stripped.to_ascii_uppercase())
}
