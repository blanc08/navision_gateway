use std::sync::{Arc, Mutex};

use app::services::navision::reader::BoxFuture;
use app::services::navision::{
    EntityPageRequest, EntityPageResponse, NavisionDataSource, NavisionEntity, NavisionError,
    validate_cursor,
};
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

#[derive(Default)]
struct FakeNavision {
    recorded_requests: Mutex<Vec<EntityPageRequest>>,
    fail_ping: bool,
    response_rows: Vec<Map<String, Value>>,
    has_more: bool,
}

impl FakeNavision {
    fn with_rows(rows: Vec<Map<String, Value>>, has_more: bool) -> Self {
        Self {
            recorded_requests: Mutex::new(Vec::new()),
            fail_ping: false,
            response_rows: rows,
            has_more,
        }
    }

    fn failing_ping() -> Self {
        Self {
            recorded_requests: Mutex::new(Vec::new()),
            fail_ping: true,
            response_rows: Vec::new(),
            has_more: false,
        }
    }
}

impl NavisionDataSource for FakeNavision {
    fn ping(&self) -> BoxFuture<'_, Result<u128, NavisionError>> {
        let fail = self.fail_ping;
        Box::pin(async move {
            if fail {
                Err(NavisionError::Connection("connection refused".into()))
            } else {
                Ok(4)
            }
        })
    }

    fn fetch_page<'a>(
        &'a self,
        request: &'a EntityPageRequest,
    ) -> BoxFuture<'a, Result<EntityPageResponse, NavisionError>> {
        Box::pin(async move {
            if let Some(ref after) = request.after {
                validate_cursor(after)?;
            }

            let def = request.entity.definition();
            for (param, value) in &request.filters {
                let Some(spec) = def.filterable_columns.iter().find(|f| f.param == param) else {
                    return Err(NavisionError::InvalidFilter {
                        param: param.clone(),
                        reason: "filter parameter is not allowed for this entity".into(),
                    });
                };
                if spec.kind == app::services::navision::FilterKind::Int32
                    && value.trim().parse::<i32>().is_err()
                {
                    return Err(NavisionError::InvalidFilter {
                        param: param.clone(),
                        reason: "must be a valid 32-bit integer".into(),
                    });
                }
            }

            self.recorded_requests.lock().unwrap().push(request.clone());

            let next_cursor = self
                .response_rows
                .last()
                .and_then(|r| r.get("__rowversion"))
                .and_then(Value::as_str)
                .map(str::to_owned);

            Ok(EntityPageResponse {
                entity: def.name,
                source_table: format!("WLR${}", def.table_suffix),
                rows: self.response_rows.clone(),
                count: self.response_rows.len(),
                next_cursor,
                has_more: self.has_more,
            })
        })
    }
}

fn unconfigured_token_app() -> Application {
    app::testing::configure()
        .with_env("GATEWAY_API_TOKEN", "")
        .create()
}

fn ip_restricted_app() -> Application {
    app::testing::configure()
        .with_env("GATEWAY_ALLOWED_IPS", "203.0.113.10")
        .create()
}

#[laravel::test]
fn cursor_validation_accepts_valid_hex_and_rejects_malformed() {
    assert_eq!(
        validate_cursor("0000000001cfaf54").unwrap(),
        "0000000001CFAF54"
    );
    assert_eq!(
        validate_cursor("0x0000000001cfaf54").unwrap(),
        "0000000001CFAF54"
    );
    assert!(validate_cursor("").is_err());
    assert!(validate_cursor("F").is_err());
    assert!(validate_cursor("ZZZZ").is_err());
    assert!(validate_cursor("0000000001CFAF54; DROP TABLE Users").is_err());
}

#[laravel::test]
async fn liveness_probe_is_public(app: Application) {
    app.get("/up").await.assert_ok();
}

#[laravel::test]
async fn api_rejects_missing_or_invalid_bearer_token(app: Application) {
    app.get("/api/v1/entities").await.assert_unauthorized();

    app.get("/api/v1/entities")
        .token("wrong-token")
        .await
        .assert_unauthorized();
}

#[laravel::test(app = unconfigured_token_app)]
async fn api_returns_503_when_token_is_unconfigured(app: Application) {
    app.get("/api/v1/entities")
        .token("anything")
        .await
        .assert_status(StatusCode::SERVICE_UNAVAILABLE);
}

#[laravel::test(app = ip_restricted_app)]
async fn api_enforces_ip_allowlist_when_configured(app: Application) {
    app.get("/api/v1/entities")
        .token("test-gateway-token")
        .await
        .assert_forbidden();

    app.get("/api/v1/entities")
        .token("test-gateway-token")
        .with_ip([203, 0, 113, 10])
        .await
        .assert_ok();
}

#[laravel::test]
async fn health_endpoint_reports_connected_and_disconnected_states(app: Application) {
    app.swap_as::<dyn NavisionDataSource>(Arc::new(FakeNavision::default()));

    app.get("/api/v1/health")
        .token("test-gateway-token")
        .await
        .assert_ok()
        .assert_json(json!({
            "status": "ok",
            "database": "connected",
            "latency_ms": 4,
            "company_prefix": "WLR$"
        }));

    app.swap_as::<dyn NavisionDataSource>(Arc::new(FakeNavision::failing_ping()));

    app.get("/api/v1/health")
        .token("test-gateway-token")
        .await
        .assert_status(StatusCode::SERVICE_UNAVAILABLE);
}

#[laravel::test]
async fn entities_index_lists_all_eight_allowlisted_entities(app: Application) {
    let response = app
        .get("/api/v1/entities")
        .token("test-gateway-token")
        .await;

    response.assert_ok();

    let body: Value = response.json();
    let entities = body["entities"].as_array().unwrap();
    assert_eq!(entities.len(), 8);
}

#[laravel::test]
async fn entities_show_rejects_unknown_entity_and_invalid_limit(app: Application) {
    app.swap_as::<dyn NavisionDataSource>(Arc::new(FakeNavision::default()));

    app.get("/api/v1/entities/sys_users")
        .token("test-gateway-token")
        .await
        .assert_not_found();

    app.get("/api/v1/entities/unit_of_measures?limit=99999")
        .token("test-gateway-token")
        .await
        .assert_unprocessable();
}

#[laravel::test]
async fn entities_show_passes_cursor_limit_and_scoped_filters_to_reader(app: Application) {
    let mut row = Map::new();
    row.insert("Prod_ Order No_".into(), json!("PO-2026-001"));
    row.insert("Prod_ Order Line No_".into(), json!(10000));
    row.insert("Line No_".into(), json!(10000));
    row.insert("__rowversion".into(), json!("0000000001CFAF54"));

    let fake = Arc::new(FakeNavision::with_rows(vec![row], false));
    app.swap_as::<dyn NavisionDataSource>(fake.clone());

    app.get("/api/v1/entities/production_order_components?after=0000000001CFAF00&limit=250&filter[reference_number]=PO-2026-001&filter[line_number]=10000")
        .token("test-gateway-token")
        .await
        .assert_ok()
        .assert_json(json!({
            "entity": "production_order_components",
            "source_table": "WLR$Prod_ Order Component",
            "count": 1,
            "next_cursor": "0000000001CFAF54",
            "has_more": false,
            "rows": [
                {
                    "Prod_ Order No_": "PO-2026-001",
                    "Prod_ Order Line No_": 10000,
                    "Line No_": 10000,
                    "__rowversion": "0000000001CFAF54"
                }
            ]
        }));

    let recorded = fake.recorded_requests.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].entity, NavisionEntity::ProductionOrderComponents);
    assert_eq!(recorded[0].limit, 250);
    assert_eq!(recorded[0].after.as_deref(), Some("0000000001CFAF00"));
    assert_eq!(
        recorded[0].filters.get("reference_number").map(String::as_str),
        Some("PO-2026-001")
    );
    assert_eq!(
        recorded[0].filters.get("line_number").map(String::as_str),
        Some("10000")
    );
}

#[laravel::test]
async fn entities_show_rejects_disallowed_filter_and_invalid_cursor(app: Application) {
    app.swap_as::<dyn NavisionDataSource>(Arc::new(FakeNavision::default()));

    app.get("/api/v1/entities/unit_of_measures?filter[reference_number]=PO-1")
        .token("test-gateway-token")
        .await
        .assert_unprocessable();

    app.get("/api/v1/entities/unit_of_measures?after=NOT_HEX")
        .token("test-gateway-token")
        .await
        .assert_unprocessable();
}
