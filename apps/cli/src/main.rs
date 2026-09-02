use clap::{Parser, Subcommand};
use hundaf_config::{parse_config_str, validate_config};
use reqwest::Client;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "hundaf",
    version = "0.1.0",
    about = "HUNDAF EDGE — Enterprise API Gateway & Traffic Management CLI",
    long_about = "HUNDAF EDGE CLI enables developers and DevOps engineers to manage services, routes, security policies, and deployments."
)]
struct Cli {
    #[arg(
        short,
        long,
        default_value = "http://127.0.0.1:8081",
        help = "Control API URL",
        global = true
    )]
    control_url: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    #[command(about = "Initialize a new hundaf.yaml configuration template")]
    Init {
        #[arg(default_value = "hundaf.yaml", help = "Output filename")]
        output: PathBuf,
    },

    #[command(about = "Validate a local gateway configuration file")]
    Config {
        #[command(subcommand)]
        cmd: ConfigCommands,
    },

    #[command(about = "Deploy and hot-reload configuration onto the gateway")]
    Deploy {
        #[arg(short, long, default_value = "hundaf.yaml", help = "Path to configuration file")]
        config: PathBuf,
    },

    #[command(about = "List or inspect backend services")]
    Service {
        #[command(subcommand)]
        cmd: ServiceCommands,
    },

    #[command(about = "List or inspect routing rules")]
    Route {
        #[command(subcommand)]
        cmd: RouteCommands,
    },

    #[command(about = "Display gateway cluster health and live metrics")]
    Status,

    #[command(about = "Query or tail gateway access logs")]
    Logs {
        #[arg(short, long, help = "Filter by service ID")]
        service: Option<String>,
        #[arg(short, long, default_value = "20", help = "Number of log entries")]
        limit: usize,
    },
}

#[derive(Subcommand)]
enum ConfigCommands {
    #[command(about = "Validate configuration syntax and routing semantics")]
    Validate {
        #[arg(default_value = "hundaf.yaml", help = "Path to file")]
        path: PathBuf,
    },
}

#[derive(Subcommand)]
enum ServiceCommands {
    #[command(about = "List all configured backend services")]
    List,
}

#[derive(Subcommand)]
enum RouteCommands {
    #[command(about = "List all active routing definitions")]
    List,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let client = Client::new();

    match cli.command {
        Commands::Init { output } => {
            let sample_yaml = r#"version: "0.1.0"
name: "HUNDAF EDGE"
bind_address: "0.0.0.0:8080"
control_api_address: "0.0.0.0:8081"

global_security:
  waf:
    enabled: true
    block_sqli: true
    block_xss: true
    block_path_traversal: true
  security_headers:
    enabled: true
    content_type_options: "nosniff"
    frame_options: "DENY"
    referrer_policy: "strict-origin-when-cross-origin"
  ssrf_protection: true

services:
  - id: "student-api"
    name: "Student Microservice"
    description: "Student records backend"
    load_balancer: round_robin
    targets:
      - url: "http://10.0.0.10:8000"
        weight: 1
        enabled: true
      - url: "http://10.0.0.11:8000"
        weight: 1
        enabled: true
    health_check:
      path: "/health"
      interval_secs: 10
      timeout_secs: 3
    circuit_breaker:
      enabled: true
      failure_rate_threshold: 0.5
      recovery_timeout_secs: 15
    timeout_secs: 15

routes:
  - id: "route-students"
    name: "Student API Route"
    path: "/api/students/*"
    methods: ["GET", "POST", "PUT"]
    service_id: "student-api"
    priority: 10
    rate_limit:
      enabled: true
      strategy: ip
      max_requests: 100
      window_secs: 60
    cache:
      enabled: true
      ttl_secs: 30
"#;
            tokio::fs::write(&output, sample_yaml).await?;
            println!("✨ Created new HUNDAF EDGE configuration template at {:?}", output);
        }

        Commands::Config { cmd } => match cmd {
            ConfigCommands::Validate { path } => {
                let content = tokio::fs::read_to_string(&path).await?;
                let config = parse_config_str(&content)?;
                validate_config(&config)?;
                println!("✅ Configuration file {:?} is VALID! ({} services, {} routes)", path, config.services.len(), config.routes.len());
            }
        },

        Commands::Deploy { config } => {
            let content = tokio::fs::read_to_string(&config).await?;
            let parsed_config = parse_config_str(&content)?;
            validate_config(&parsed_config)?;

            let publish_url = format!("{}/api/v1/config/publish", cli.control_url.trim_end_matches('/'));
            println!("🚀 Deploying configuration to {}...", publish_url);

            let res = client.post(&publish_url).json(&parsed_config).send().await?;
            if res.status().is_success() {
                let body: serde_json::Value = res.json().await?;
                println!("✅ Deployment SUCCESS! Configuration hot-reloaded.");
                println!("{}", serde_json::to_string_pretty(&body)?);
            } else {
                eprintln!("❌ Deployment failed with status {}: {}", res.status(), res.text().await?);
            }
        }

        Commands::Status => {
            let overview_url = format!("{}/api/v1/overview", cli.control_url.trim_end_matches('/'));
            let res = client.get(&overview_url).send().await?;
            let body: serde_json::Value = res.json().await?;
            println!("🛡️  HUNDAF EDGE Cluster Status:");
            println!("{}", serde_json::to_string_pretty(&body)?);
        }

        Commands::Service { cmd } => match cmd {
            ServiceCommands::List => {
                let services_url = format!("{}/api/v1/services", cli.control_url.trim_end_matches('/'));
                let res = client.get(&services_url).send().await?;
                let body: serde_json::Value = res.json().await?;
                println!("{}", serde_json::to_string_pretty(&body)?);
            }
        },

        Commands::Route { cmd } => match cmd {
            RouteCommands::List => {
                let routes_url = format!("{}/api/v1/routes", cli.control_url.trim_end_matches('/'));
                let res = client.get(&routes_url).send().await?;
                let body: serde_json::Value = res.json().await?;
                println!("{}", serde_json::to_string_pretty(&body)?);
            }
        },

        Commands::Logs { service, limit } => {
            let mut logs_url = format!("{}/api/v1/logs?limit={}", cli.control_url.trim_end_matches('/'), limit);
            if let Some(s) = service {
                logs_url.push_str(&format!("&service={}", s));
            }
            let res = client.get(&logs_url).send().await?;
            let body: serde_json::Value = res.json().await?;
            println!("{}", serde_json::to_string_pretty(&body)?);
        }
    }

    Ok(())
}
