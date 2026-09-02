use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use clap::Parser;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[derive(Parser, Debug)]
#[command(name = "hundaf-mock-backend", version = "0.1.0", author = "HUNDAF DIGITAL SOLUTION")]
struct Cli {
    #[arg(short, long, default_value_t = 9001, help = "Port to listen on")]
    port: u16,

    #[arg(short, long, default_value = "Student Service Instance 1", help = "Service Name / ID")]
    name: String,
}

#[derive(Clone)]
struct AppState {
    name: String,
    port: u16,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = tracing_subscriber::registry()
        .with(EnvFilter::new("info"))
        .with(tracing_subscriber::fmt::layer())
        .try_init();

    let cli = Cli::parse();
    let state = Arc::new(AppState {
        name: cli.name.clone(),
        port: cli.port,
    });

    let app = Router::new()
        .route("/health", get(health_handler))
        .route("/api/students/:id", get(get_student_handler))
        .route("/api/students", post(create_student_handler))
        .route("/api/payments/checkout", post(checkout_handler))
        .fallback(fallback_handler)
        .with_state(state);

    let bind_addr = format!("0.0.0.0:{}", cli.port);
    let listener = TcpListener::bind(&bind_addr).await?;
    info!("🎯 Upstream Microservice [{}] running on http://{}", cli.name, bind_addr);

    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await?;
    Ok(())
}

async fn health_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "UP",
        "service": state.name,
        "port": state.port,
        "timestamp": chrono::Utc::now()
    }))
}

async fn get_student_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    Json(serde_json::json!({
        "id": id,
        "name": format!("Student #{}", id),
        "department": "Computer Science & Artificial Intelligence",
        "status": "Active",
        "served_by": state.name,
        "served_port": state.port,
        "timestamp": chrono::Utc::now()
    }))
}

async fn create_student_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<serde_json::Value>,
) -> impl IntoResponse {
    (
        StatusCode::CREATED,
        Json(serde_json::json!({
            "message": "Student record successfully registered in database",
            "data": payload,
            "served_by": state.name,
            "port": state.port,
            "timestamp": chrono::Utc::now()
        })),
    )
}

async fn checkout_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<serde_json::Value>,
) -> impl IntoResponse {
    Json(serde_json::json!({
        "transaction_id": format!("txn_{}", uuid::Uuid::new_v4().to_string().replace('-', "")[..12].to_string()),
        "status": "APPROVED",
        "amount": payload.get("amount").unwrap_or(&serde_json::json!(150.0)),
        "currency": "USD",
        "processed_by": state.name,
        "timestamp": chrono::Utc::now()
    }))
}

async fn fallback_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Mock upstream generic response",
            "service": state.name,
            "port": state.port
        })),
    )
}
