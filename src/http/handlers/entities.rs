use std::collections::BTreeMap;

use laravel::config::Section;
use laravel::http::StatusCode;
use laravel::prelude::*;
use serde_json::json;

use crate::config::navision::NavisionConfig;
use crate::services::navision::{
    EntityPageRequest, EntitySummary, NavisionDataSource, NavisionEntity, NavisionError,
};

#[laravel::query]
pub struct EntityPageQuery {
    pub after: Option<String>,
    pub limit: Option<usize>,
    pub filter: Option<BTreeMap<String, String>>,
}

pub async fn index(config: Section<NavisionConfig>) -> Response {
    let entities: Vec<EntitySummary> = NavisionEntity::all()
        .iter()
        .map(|entity| {
            let def = entity.definition();
            EntitySummary {
                entity: def.name,
                source_table: config.table_name(def.table_suffix),
                columns: def.columns,
                filterable_params: def.filterable_columns.iter().map(|f| f.param).collect(),
            }
        })
        .collect();

    Json(json!({ "entities": entities })).into_response()
}

pub async fn show(
    Params(entity_slug): Params<String>,
    Query(query): Query<EntityPageQuery>,
    config: Section<NavisionConfig>,
    reader: Inject<dyn NavisionDataSource>,
) -> Response {
    let Some(entity) = NavisionEntity::from_slug(&entity_slug) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "message": format!("Unknown Navision entity `{entity_slug}`.")
            })),
        )
            .into_response();
    };

    let max_limit = config.max_limit.max(1);
    let default_limit = config.default_limit.clamp(1, max_limit);
    let requested_limit = query.limit.unwrap_or(default_limit);
    if requested_limit == 0 || requested_limit > max_limit {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "message": format!("The limit must be between 1 and {max_limit}.")
            })),
        )
            .into_response();
    }

    let page_request = EntityPageRequest {
        entity,
        after: query.after,
        limit: requested_limit,
        filters: query.filter.unwrap_or_default(),
    };

    match reader.fetch_page(&page_request).await {
        Ok(page) => Json(page).into_response(),
        Err(err @ (NavisionError::InvalidCursor(_) | NavisionError::InvalidFilter { .. })) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "message": err.to_string() })),
        )
            .into_response(),
        Err(err @ NavisionError::Timeout) => {
            tracing::error!(entity = entity_slug, error = %err, "Navision query timed out");
            (
                StatusCode::GATEWAY_TIMEOUT,
                Json(json!({ "message": err.to_string() })),
            )
                .into_response()
        }
        Err(err) => {
            tracing::error!(entity = entity_slug, error = %err, "Navision query failed");
            (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "message": err.to_string() })),
            )
                .into_response()
        }
    }
}
