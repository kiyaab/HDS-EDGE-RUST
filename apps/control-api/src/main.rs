mod handlers;
mod state;

use axum::routing::{delete, get, post, put};
use axum::Router;
use clap::Parser;
use hundaf_common::{GatewayConfig, RouteConfig, ServiceConfig, TargetConfig};
use hundaf_config::parse_config_str;
use hundaf_logging::init_logging;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};
use tracing::{error, info};

use crate::state::ControlState;

#[derive(Parser, Debug)]
#[command(name = "hundaf-control-api", version = "0.1.0", author = "HUNDAF DIGITAL SOLUTION")]
struct Cli {
    #[arg(short, long, help = "Path to gateway initial config")]
    config: Option<PathBuf>,

    #[arg(short, long, default_value = "0.0.0.0:8081", help = "Bind address for control API")]
    bind: String,

    #[arg(short, long, default_value = "http://127.0.0.1:8080", help = "Gateway data plane URL")]
    gateway_url: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_logging();

    let cli = Cli::parse();
    info!("Starting HUNDAF EDGE Control Plane API on {}...", cli.bind);

    let initial_config = if let Some(config_path) = cli.config {
        let content = tokio::fs::read_to_string(&config_path).await?;
        parse_config_str(&content)?
    } else {
        default_control_config()
    };

    let state = Arc::new(ControlState::new(initial_config, cli.gateway_url));

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        // Telemetry & Overview
        .route("/api/v1/overview", get(handlers::get_overview))
        .route("/api/v1/events", get(handlers::live_events_sse))
        // Services
        .route("/api/v1/services", get(handlers::list_services).post(handlers::create_service))
        .route("/api/v1/services/:id", put(handlers::update_service).delete(handlers::delete_service))
        // Routes
        .route("/api/v1/routes", get(handlers::list_routes).post(handlers::create_route))
        .route("/api/v1/routes/:id", put(handlers::update_route).delete(handlers::delete_route))
        // Security
        .route("/api/v1/security", get(handlers::get_security_policy).put(handlers::update_security_policy))
        // API Keys
        .route("/api/v1/api-keys", get(handlers::list_api_keys).post(handlers::create_api_key))
        // Logs & Audits
        .route("/api/v1/logs", get(handlers::query_logs))
        .route("/api/v1/audit", get(handlers::query_audit))
        // Config sync & publish
        .route("/api/v1/config/yaml", get(handlers::get_config_yaml))
        .route("/api/v1/config/publish", post(handlers::publish_config))
        .layer(cors)
        .with_state(state);

    let listener = TcpListener::bind(&cli.bind).await?;
    info!("🛡️ HUNDAF EDGE Control API listening on http://{}", cli.bind);

    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await?;

    Ok(())
}

fn default_control_config() -> GatewayConfig {
    GatewayConfig {
        version: "0.1.0".to_string(),
        name: "HUNDAF EDGE".to_string(),
        bind_address: "0.0.0.0:8080".to_string(),
        control_api_address: "0.0.0.0:8081".to_string(),
        global_security: hundaf_common::SecurityPolicyConfig {
            waf: Some(hundaf_common::WafConfig::default()),
            ip_filter: None,
            security_headers: Some(hundaf_common::SecurityHeadersConfig::default()),
            ssrf_protection: false,
        },
        services: vec![
            ServiceConfig {
                id: "student-api".to_string(),
                name: "Student Microservice".to_string(),
                description: "Student records and grading backend".to_string(),
                load_balancer: hundaf_common::LoadBalancerAlgorithm::RoundRobin,
                targets: vec![
                    TargetConfig {
                        url: "http://127.0.0.1:9001".to_string(),
                        weight: 70,
                        enabled: true,
                    },
                    TargetConfig {
                        url: "http://127.0.0.1:9002".to_string(),
                        weight: 30,
                        enabled: true,
                    },
                ],
                health_check: Some(hundaf_common::HealthCheckConfig::default()),
                circuit_breaker: Some(hundaf_common::CircuitBreakerConfig::default()),
                retry: Some(hundaf_common::RetryConfig::default()),
                timeout_secs: 15,
            },
            ServiceConfig {
                id: "payment-api".to_string(),
                name: "Payment Gateway Service".to_string(),
                description: "High-security payment processing".to_string(),
                load_balancer: hundaf_common::LoadBalancerAlgorithm::LeastConnections,
                targets: vec![
                    TargetConfig {
                        url: "http://127.0.0.1:9003".to_string(),
                        weight: 1,
                        enabled: true,
                    },
                ],
                health_check: Some(hundaf_common::HealthCheckConfig::default()),
                circuit_breaker: Some(hundaf_common::CircuitBreakerConfig::default()),
                retry: Some(hundaf_common::RetryConfig::default()),
                timeout_secs: 30,
            },
            ServiceConfig {
                id: "auth-service".to_string(),
                name: "Identity & Auth Service".to_string(),
                description: "OAuth2 & JWT Token Issuer".to_string(),
                load_balancer: hundaf_common::LoadBalancerAlgorithm::RoundRobin,
                targets: vec![
                    TargetConfig {
                        url: "http://127.0.0.1:9004".to_string(),
                        weight: 1,
                        enabled: true,
                    },
                ],
                health_check: Some(hundaf_common::HealthCheckConfig::default()),
                circuit_breaker: Some(hundaf_common::CircuitBreakerConfig::default()),
                retry: Some(hundaf_common::RetryConfig::default()),
                timeout_secs: 10,
            },
        ],
        routes: vec![
            RouteConfig {
                id: "route-students".to_string(),
                name: "Student API Route".to_string(),
                path: "/api/students/*".to_string(),
                methods: vec!["GET".to_string(), "POST".to_string(), "PUT".to_string()],
                service_id: "student-api".to_string(),
                priority: 50,
                hosts: vec![],
                rewrite: None,
                headers: None,
                rate_limit: Some(hundaf_common::RateLimitConfig {
                    enabled: true,
                    strategy: Some(hundaf_common::RateLimitStrategy::Ip),
                    max_requests: 120,
                    window_secs: 60,
                }),
                cors: Some(hundaf_common::CorsConfig::default()),
                jwt: None,
                api_key: None,
                security: Some(hundaf_common::SecurityPolicyConfig {
                    waf: Some(hundaf_common::WafConfig::default()),
                    ip_filter: None,
                    security_headers: Some(hundaf_common::SecurityHeadersConfig::default()),
                    ssrf_protection: false,
                }),
                cache: Some(hundaf_common::CacheConfig {
                    enabled: true,
                    ttl_secs: 60,
                    max_size_mb: 64,
                    cache_methods: vec!["GET".to_string()],
                }),
                enabled: true,
                websocket: false,
            },
            RouteConfig {
                id: "route-payments".to_string(),
                name: "Payment Checkout Route".to_string(),
                path: "/api/payments/*".to_string(),
                methods: vec!["POST".to_string()],
                service_id: "payment-api".to_string(),
                priority: 100,
                hosts: vec![],
                rewrite: None,
                headers: None,
                rate_limit: Some(hundaf_common::RateLimitConfig {
                    enabled: true,
                    strategy: Some(hundaf_common::RateLimitStrategy::Ip),
                    max_requests: 20,
                    window_secs: 60,
                }),
                cors: Some(hundaf_common::CorsConfig::default()),
                jwt: None,
                api_key: None,
                security: Some(hundaf_common::SecurityPolicyConfig {
                    waf: Some(hundaf_common::WafConfig::default()),
                    ip_filter: None,
                    security_headers: Some(hundaf_common::SecurityHeadersConfig::default()),
                    ssrf_protection: false,
                }),
                cache: None,
                enabled: true,
                websocket: false,
            },
        ],
    }
}
