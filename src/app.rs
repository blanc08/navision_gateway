use std::sync::Arc;

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::config::navision::NavisionConfig;
use crate::routes;
use crate::services::navision::{NavisionDataSource, NavisionReader};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_services(|app| {
            app.singleton_as(async |app| {
                let config = app.config().section::<NavisionConfig>().clone();
                let reader = NavisionReader::new(config);

                Ok(Arc::new(reader) as Arc<dyn NavisionDataSource>)
            });
        })
        .with_routing(|routing, _| {
            routing
                .api(routes::api::routes)
                .api_prefix("/api/v1")
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["*"]);
        })
}

pub fn create() -> Application {
    configure().create()
}
