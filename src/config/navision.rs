use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct NavisionConfig {
    #[env("NAVISION_DB_HOST", default = "127.0.0.1")]
    pub host: String,

    #[env("NAVISION_DB_PORT", default = 1433)]
    pub port: u16,

    #[env("NAVISION_DB_DATABASE", default = "WLR")]
    pub database: String,

    #[env("NAVISION_DB_USERNAME", default = "")]
    pub username: String,

    #[env("NAVISION_DB_PASSWORD", default = "")]
    pub password: String,

    #[env("NAVISION_DB_ENCRYPT", default = false)]
    pub encrypt: bool,

    #[env("NAVISION_DB_TRUST_SERVER_CERTIFICATE", default = true)]
    pub trust_server_certificate: bool,

    #[env("NAVISION_COMPANY_PREFIX", default = "WLR$")]
    pub company_prefix: String,

    #[env("NAVISION_USE_NOLOCK", default = true)]
    pub use_nolock: bool,

    #[env("NAVISION_DEFAULT_LIMIT", default = 1000)]
    pub default_limit: usize,

    #[env("NAVISION_MAX_LIMIT", default = 2000)]
    pub max_limit: usize,

    #[env("NAVISION_POOL_MAX_SIZE", default = 10)]
    pub pool_max_size: u32,

    #[env("NAVISION_QUERY_TIMEOUT_SECONDS", default = 30)]
    pub query_timeout_seconds: u64,
}

impl NavisionConfig {
    pub fn table_name(&self, suffix: &str) -> String {
        format!("{}{}", self.company_prefix, suffix)
    }
}

#[derive(Debug, Clone, Section)]
pub struct GatewayAuthConfig {
    #[env("GATEWAY_API_TOKEN", default = "")]
    pub token: String,

    #[env("GATEWAY_ALLOWED_IPS", separator = ",")]
    pub allowed_ips: Vec<String>,
}
