use laravel::prelude::*;

use crate::http::handlers::{entities, health};
use crate::http::middleware::verify_gateway_token;

pub fn routes(route: &mut Router) {
    route.middleware(verify_gateway_token).group(|route| {
        route.get("/health", health::show);
        route.get("/entities", entities::index);
        route.get("/entities/{entity}", entities::show);
    });
}
