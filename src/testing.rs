use laravel::Application;
use laravel::foundation::ApplicationBuilder;

pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("WORKFLOW_STORE", "memory"),
            ("GATEWAY_API_TOKEN", "test-gateway-token"),
            ("GATEWAY_ALLOWED_IPS", ""),
            ("NAVISION_COMPANY_PREFIX", "WLR$"),
            ("NAVISION_DEFAULT_LIMIT", "1000"),
            ("NAVISION_MAX_LIMIT", "2000"),
        ])
}
