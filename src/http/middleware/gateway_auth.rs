use laravel::config::Section;
use laravel::http::{Next, StatusCode, middleware};
use laravel::prelude::*;
use serde_json::json;
use subtle::ConstantTimeEq;

use crate::config::navision::GatewayAuthConfig;

#[middleware]
pub async fn verify_gateway_token(
    auth: Section<GatewayAuthConfig>,
    request: Request,
    next: Next,
) -> Response {
    let expected = auth.token.trim();
    if expected.is_empty() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "message": "Gateway API token is not configured on this server."
            })),
        )
            .into_response();
    }

    let provided = request.bearer_token().unwrap_or("");
    if !tokens_match(expected, provided) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "message": "Unauthorized."
            })),
        )
            .into_response();
    }

    let allowed_ips: Vec<&str> = auth
        .allowed_ips
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|ip| !ip.is_empty())
        .collect();

    if !allowed_ips.is_empty() {
        let client_ip = request.ip().to_string();
        if !allowed_ips.iter().any(|allowed| *allowed == client_ip) {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "message": "Forbidden IP address."
                })),
            )
                .into_response();
        }
    }

    next.run(request).await
}

fn tokens_match(expected: &str, provided: &str) -> bool {
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    if a.len() != b.len() {
        return false;
    }

    bool::from(a.ct_eq(b))
}
