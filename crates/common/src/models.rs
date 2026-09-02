use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum LoadBalancerAlgorithm {
    #[serde(rename = "round_robin")]
    RoundRobin,
    #[serde(rename = "weighted")]
    Weighted,
    #[serde(rename = "least_connections")]
    LeastConnections,
    #[serde(rename = "ip_hash")]
    IpHash,
}

impl Default for LoadBalancerAlgorithm {
    fn default() -> Self {
        LoadBalancerAlgorithm::RoundRobin
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetConfig {
    pub url: String,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_weight() -> u32 {
    1
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckConfig {
    #[serde(default = "default_health_path")]
    pub path: String,
    #[serde(default = "default_health_interval_secs")]
    pub interval_secs: u64,
    #[serde(default = "default_health_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default = "default_threshold")]
    pub failure_threshold: u32,
    #[serde(default = "default_threshold")]
    pub success_threshold: u32,
    #[serde(default = "default_expected_status")]
    pub expected_status: u16,
}

fn default_health_path() -> String {
    "/health".to_string()
}
fn default_health_interval_secs() -> u64 {
    10
}
fn default_health_timeout_secs() -> u64 {
    3
}
fn default_threshold() -> u32 {
    3
}
fn default_expected_status() -> u16 {
    200
}

impl Default for HealthCheckConfig {
    fn default() -> Self {
        Self {
            path: default_health_path(),
            interval_secs: default_health_interval_secs(),
            timeout_secs: default_health_timeout_secs(),
            failure_threshold: default_threshold(),
            success_threshold: default_threshold(),
            expected_status: default_expected_status(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircuitBreakerConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_failure_ratio")]
    pub failure_rate_threshold: f64, // e.g. 0.5 (50% failure)
    #[serde(default = "default_min_samples")]
    pub min_samples: u32,
    #[serde(default = "default_recovery_timeout_secs")]
    pub recovery_timeout_secs: u64, // time spent in Open before moving to Half-Open
    #[serde(default = "default_half_open_probes")]
    pub half_open_probes: u32,
}

fn default_failure_ratio() -> f64 {
    0.5
}
fn default_min_samples() -> u32 {
    10
}
fn default_recovery_timeout_secs() -> u64 {
    15
}
fn default_half_open_probes() -> u32 {
    3
}

impl Default for CircuitBreakerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            failure_rate_threshold: default_failure_ratio(),
            min_samples: default_min_samples(),
            recovery_timeout_secs: default_recovery_timeout_secs(),
            half_open_probes: default_half_open_probes(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryConfig {
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    #[serde(default = "default_retry_delay_ms")]
    pub delay_ms: u64,
    #[serde(default = "default_retry_status")]
    pub retry_statuses: Vec<u16>,
}

fn default_max_retries() -> u32 {
    2
}
fn default_retry_delay_ms() -> u64 {
    100
}
fn default_retry_status() -> Vec<u16> {
    vec![502, 503, 504]
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: default_max_retries(),
            delay_ms: default_retry_delay_ms(),
            retry_statuses: default_retry_status(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub load_balancer: LoadBalancerAlgorithm,
    pub targets: Vec<TargetConfig>,
    #[serde(default)]
    pub health_check: Option<HealthCheckConfig>,
    #[serde(default)]
    pub circuit_breaker: Option<CircuitBreakerConfig>,
    #[serde(default)]
    pub retry: Option<RetryConfig>,
    #[serde(default = "default_timeout_secs_field")]
    pub timeout_secs: u64,
}

fn default_timeout_secs_field() -> u64 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum RateLimitStrategy {
    #[serde(rename = "ip")]
    Ip,
    #[serde(rename = "api_key")]
    ApiKey,
    #[serde(rename = "user")]
    User,
    #[serde(rename = "route")]
    Route,
    #[serde(rename = "global")]
    Global,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub strategy: Option<RateLimitStrategy>,
    pub max_requests: u64,
    pub window_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorsConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_cors_origins")]
    pub allow_origins: Vec<String>,
    #[serde(default = "default_cors_methods")]
    pub allow_methods: Vec<String>,
    #[serde(default = "default_cors_headers")]
    pub allow_headers: Vec<String>,
    #[serde(default)]
    pub expose_headers: Vec<String>,
    #[serde(default = "default_true")]
    pub allow_credentials: bool,
    #[serde(default = "default_cors_max_age")]
    pub max_age_secs: u64,
}

fn default_cors_origins() -> Vec<String> {
    vec!["*".to_string()]
}
fn default_cors_methods() -> Vec<String> {
    vec![
        "GET".to_string(),
        "POST".to_string(),
        "PUT".to_string(),
        "DELETE".to_string(),
        "PATCH".to_string(),
        "OPTIONS".to_string(),
    ]
}
fn default_cors_headers() -> Vec<String> {
    vec![
        "Authorization".to_string(),
        "Content-Type".to_string(),
        "X-Request-ID".to_string(),
        "X-API-Key".to_string(),
    ]
}
fn default_cors_max_age() -> u64 {
    86400
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            allow_origins: default_cors_origins(),
            allow_methods: default_cors_methods(),
            allow_headers: default_cors_headers(),
            expose_headers: vec![],
            allow_credentials: true,
            max_age_secs: default_cors_max_age(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub secret: Option<String>,
    pub jwks_url: Option<String>,
    pub issuer: Option<String>,
    pub audience: Option<String>,
    #[serde(default)]
    pub required_claims: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_api_key_header")]
    pub header_name: String,
    #[serde(default)]
    pub keys: Vec<String>, // hashed keys or plaintext identifiers in config
}

fn default_api_key_header() -> String {
    "x-api-key".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WafConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub block_sqli: bool,
    #[serde(default = "default_true")]
    pub block_xss: bool,
    #[serde(default = "default_true")]
    pub block_path_traversal: bool,
    #[serde(default)]
    pub custom_patterns: Vec<String>,
}

impl Default for WafConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            block_sqli: true,
            block_xss: true,
            block_path_traversal: true,
            custom_patterns: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpFilterConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub allow_list: Vec<String>,
    #[serde(default)]
    pub block_list: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityHeadersConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_x_content_type_options")]
    pub content_type_options: String,
    #[serde(default = "default_x_frame_options")]
    pub frame_options: String,
    #[serde(default = "default_referrer_policy")]
    pub referrer_policy: String,
    #[serde(default)]
    pub content_security_policy: Option<String>,
    #[serde(default)]
    pub strict_transport_security: Option<String>,
}

fn default_x_content_type_options() -> String {
    "nosniff".to_string()
}
fn default_x_frame_options() -> String {
    "DENY".to_string()
}
fn default_referrer_policy() -> String {
    "strict-origin-when-cross-origin".to_string()
}

impl Default for SecurityHeadersConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            content_type_options: default_x_content_type_options(),
            frame_options: default_x_frame_options(),
            referrer_policy: default_referrer_policy(),
            content_security_policy: None,
            strict_transport_security: Some("max-age=31536000; includeSubDomains".to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SecurityPolicyConfig {
    #[serde(default)]
    pub waf: Option<WafConfig>,
    #[serde(default)]
    pub ip_filter: Option<IpFilterConfig>,
    #[serde(default)]
    pub security_headers: Option<SecurityHeadersConfig>,
    #[serde(default = "default_true")]
    pub ssrf_protection: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathRewriteConfig {
    pub pattern: String,
    pub replacement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HeaderTransformConfig {
    #[serde(default)]
    pub add: HashMap<String, String>,
    #[serde(default)]
    pub remove: Vec<String>,
    #[serde(default)]
    pub set: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_cache_ttl")]
    pub ttl_secs: u64,
    #[serde(default = "default_max_cache_size_mb")]
    pub max_size_mb: usize,
    #[serde(default)]
    pub cache_methods: Vec<String>,
}

fn default_cache_ttl() -> u64 {
    60
}
fn default_max_cache_size_mb() -> usize {
    64
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            ttl_secs: default_cache_ttl(),
            max_size_mb: default_max_cache_size_mb(),
            cache_methods: vec!["GET".to_string(), "HEAD".to_string()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteConfig {
    pub id: String,
    pub name: String,
    pub path: String, // e.g. "/api/v1/students/*" or "/api/users"
    #[serde(default)]
    pub methods: Vec<String>, // ["GET", "POST"] or empty for all
    pub service_id: String,
    #[serde(default)]
    pub priority: i32, // Higher priority wins
    #[serde(default)]
    pub hosts: Vec<String>,
    #[serde(default)]
    pub rewrite: Option<PathRewriteConfig>,
    #[serde(default)]
    pub headers: Option<HeaderTransformConfig>,
    #[serde(default)]
    pub rate_limit: Option<RateLimitConfig>,
    #[serde(default)]
    pub cors: Option<CorsConfig>,
    #[serde(default)]
    pub jwt: Option<JwtConfig>,
    #[serde(default)]
    pub api_key: Option<ApiKeyConfig>,
    #[serde(default)]
    pub security: Option<SecurityPolicyConfig>,
    #[serde(default)]
    pub cache: Option<CacheConfig>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub websocket: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayConfig {
    pub version: String,
    #[serde(default = "default_gateway_name")]
    pub name: String,
    #[serde(default = "default_bind_addr")]
    pub bind_address: String,
    #[serde(default = "default_control_api_addr")]
    pub control_api_address: String,
    #[serde(default)]
    pub global_security: SecurityPolicyConfig,
    #[serde(default)]
    pub services: Vec<ServiceConfig>,
    #[serde(default)]
    pub routes: Vec<RouteConfig>,
}

fn default_gateway_name() -> String {
    "HUNDAF EDGE".to_string()
}
fn default_bind_addr() -> String {
    "0.0.0.0:8080".to_string()
}
fn default_control_api_addr() -> String {
    "0.0.0.0:8081".to_string()
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            version: "0.1.0".to_string(),
            name: default_gateway_name(),
            bind_address: default_bind_addr(),
            control_api_address: default_control_api_addr(),
            global_security: SecurityPolicyConfig::default(),
            services: vec![],
            routes: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessLogEntry {
    pub timestamp: DateTime<Utc>,
    pub request_id: String,
    pub client_ip: String,
    pub method: String,
    pub uri: String,
    pub status: u16,
    pub latency_ms: f64,
    pub service_id: Option<String>,
    pub route_id: Option<String>,
    pub upstream_target: Option<String>,
    pub bytes_sent: usize,
    pub user_agent: String,
    pub cache_hit: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub timestamp: DateTime<Utc>,
    pub rps: f64,
    pub total_requests: u64,
    pub successful_requests: u64,
    pub error_4xx_requests: u64,
    pub error_5xx_requests: u64,
    pub avg_latency_ms: f64,
    pub p50_latency_ms: f64,
    pub p95_latency_ms: f64,
    pub p99_latency_ms: f64,
    pub active_connections: usize,
    pub healthy_services: usize,
    pub unhealthy_services: usize,
    pub blocked_requests: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub user_email: String,
    pub organization_id: String,
    pub action: String,
    pub resource_type: String,
    pub resource_id: String,
    pub details: String,
    pub ip_address: String,
}
