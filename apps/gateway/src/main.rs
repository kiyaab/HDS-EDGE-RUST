mod handler;
mod server;
mod state;

use clap::Parser;
use hundaf_common::{GatewayConfig, ServiceConfig, TargetConfig, RouteConfig};
use hundaf_config::parse_config_str;
use hundaf_logging::init_logging;
use std::path::PathBuf;
use tracing::{error, info};

#[derive(Parser, Debug)]
#[command(name = "hundaf-gateway", version = "0.1.0", author = "HUNDAF DIGITAL SOLUTION")]
struct Cli {
    #[arg(short, long, help = "Path to gateway configuration YAML/JSON file")]
    config: Option<PathBuf>,

    #[arg(short, long, default_value = "0.0.0.0:8080", help = "Bind address for gateway")]
    bind: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_logging();

    let cli = Cli::parse();
    info!("Initializing HUNDAF EDGE API Gateway & Traffic Management Platform...");

    let mut config = if let Some(config_path) = cli.config {
        info!("Loading configuration from {:?}", config_path);
        let content = tokio::fs::read_to_string(&config_path).await?;
        parse_config_str(&content)?
    } else {
        info!("No configuration file provided. Starting with bootstrap configuration.");
        bootstrap_config()
    };

    config.bind_address = cli.bind;

    if let Err(e) = server::start_gateway_server(config).await {
        error!("Fatal gateway server error: {}", e);
        std::process::exit(1);
    }

    Ok(())
}

fn bootstrap_config() -> GatewayConfig {
    GatewayConfig {
        version: "0.1.0".to_string(),
        name: "HUNDAF EDGE".to_string(),
        bind_address: "0.0.0.0:8080".to_string(),
        control_api_address: "0.0.0.0:8081".to_string(),
        global_security: hundaf_common::SecurityPolicyConfig {
            waf: Some(hundaf_common::WafConfig::default()),
            ip_filter: None,
            security_headers: Some(hundaf_common::SecurityHeadersConfig::default()),
            ssrf_protection: false, // allow local targets in demo mode
        },
        services: vec![
            ServiceConfig {
                id: "student-api".to_string(),
                name: "Student Microservice".to_string(),
                description: "Student records and grading service".to_string(),
                load_balancer: hundaf_common::LoadBalancerAlgorithm::RoundRobin,
                targets: vec![
                    TargetConfig {
                        url: "http://127.0.0.1:9001".to_string(),
                        weight: 1,
                        enabled: true,
                    },
                    TargetConfig {
                        url: "http://127.0.0.1:9002".to_string(),
                        weight: 1,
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
                description: "Payment processing and billing service".to_string(),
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
        ],
        routes: vec![
            RouteConfig {
                id: "route-students".to_string(),
                name: "Student API Route".to_string(),
                path: "/api/students/*".to_string(),
                methods: vec![],
                service_id: "student-api".to_string(),
                priority: 10,
                hosts: vec![],
                rewrite: None,
                headers: None,
                rate_limit: Some(hundaf_common::RateLimitConfig {
                    enabled: true,
                    strategy: Some(hundaf_common::RateLimitStrategy::Ip),
                    max_requests: 100,
                    window_secs: 60,
                }),
                cors: Some(hundaf_common::CorsConfig::default()),
                jwt: None,
                api_key: None,
                security: None,
                cache: Some(hundaf_common::CacheConfig {
                    enabled: true,
                    ttl_secs: 30,
                    max_size_mb: 64,
                    cache_methods: vec!["GET".to_string()],
                }),
                enabled: true,
                websocket: false,
            },
            RouteConfig {
                id: "route-payments".to_string(),
                name: "Payment Processing Route".to_string(),
                path: "/api/payments/*".to_string(),
                methods: vec![],
                service_id: "payment-api".to_string(),
                priority: 20,
                hosts: vec![],
                rewrite: None,
                headers: None,
                rate_limit: Some(hundaf_common::RateLimitConfig {
                    enabled: true,
                    strategy: Some(hundaf_common::RateLimitStrategy::Ip),
                    max_requests: 30,
                    window_secs: 60,
                }),
                cors: Some(hundaf_common::CorsConfig::default()),
                jwt: None,
                api_key: None,
                security: None,
                cache: None,
                enabled: true,
                websocket: false,
            },
        ],
    }
}
