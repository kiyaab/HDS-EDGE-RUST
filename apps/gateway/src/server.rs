use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::{any, get, post};
use axum::{Json, Router};
use hundaf_common::GatewayConfig;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::signal;
use tracing::info;

use crate::handler::gateway_handler;
use crate::state::GatewayState;

pub async fn start_gateway_server(config: GatewayConfig) -> Result<(), Box<dyn std::error::Error>> {
    let bind_addr = config.bind_address.clone();
    let state = GatewayState::new(config).await;

    let app = Router::new()
        .route("/health/live", get(liveness_handler))
        .route("/health/ready", get(readiness_handler))
        .route("/metrics", get(metrics_handler))
        .route("/api/v1/reload", post(reload_handler))
        .fallback(any(gateway_handler))
        .with_state(state);

    let listener = TcpListener::bind(&bind_addr).await?;
    info!("🚀 HUNDAF EDGE Data Plane active on http://{}", bind_addr);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    info!("HUNDAF EDGE Gateway gracefully stopped");
    Ok(())
}

async fn liveness_handler() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "UP",
        "service": "HUNDAF EDGE Data Plane",
        "version": "0.1.0"
    }))
}

async fn readiness_handler(State(state): State<GatewayState>) -> impl IntoResponse {
    let cfg = state.config_manager.get_config();
    Json(serde_json::json!({
        "status": "READY",
        "services_count": cfg.services.len(),
        "routes_count": cfg.routes.len(),
        "active_connections": state.metrics.active_connections.load(std::sync::atomic::Ordering::Relaxed)
    }))
}

async fn metrics_handler(State(state): State<GatewayState>) -> impl IntoResponse {
    let metrics_text = state.metrics.render_prometheus();
    (
        [("content-type", "text/plain; version=0.0.4; charset=utf-8")],
        metrics_text,
    )
}

async fn reload_handler(
    State(state): State<GatewayState>,
    Json(new_config): Json<GatewayConfig>,
) -> impl IntoResponse {
    match state.reload(new_config).await {
        Ok(_) => (
            axum::http::StatusCode::OK,
            Json(serde_json::json!({
                "success": true,
                "message": "Gateway configuration hot-reloaded successfully"
            })),
        ),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "success": false,
                "error": e.to_string()
            })),
        ),
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received SIGINT/Ctrl+C. Initiating graceful shutdown...");
        },
        _ = terminate => {
            info!("Received SIGTERM. Initiating graceful shutdown...");
        },
    }
}
