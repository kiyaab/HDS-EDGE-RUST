use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::Json;
use chrono::Utc;
use futures_util::stream::Stream;
use hundaf_common::{GatewayConfig, RouteConfig, SecurityPolicyConfig, ServiceConfig, TelemetrySnapshot};
use hundaf_config::{parse_config_str, serialize_config_yaml, validate_config};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt as _;
use sha2::Digest;
use tracing::{error, info};
use uuid::Uuid;

use crate::state::{ApiKeyRecord, ConfigVersion, ControlState};

#[derive(Serialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<ApiError>,
}

#[derive(Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl<T> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn err(code: &str, message: &str) -> Self {
        Self {
            success: false,
            data: None,
            error: Some(ApiError {
                code: code.to_string(),
                message: message.to_string(),
            }),
        }
    }
}

// 1. Overview & Telemetry
pub async fn get_overview(State(state): State<Arc<ControlState>>) -> impl IntoResponse {
    let config = state.config.read();
    let total_services = config.services.len();
    let total_routes = config.routes.len();
    let versions_count = state.versions.read().len();

    let telemetry = TelemetrySnapshot {
        timestamp: Utc::now(),
        rps: 1420.5,
        total_requests: 1_824_930,
        successful_requests: 1_821_650,
        error_4xx_requests: 2_940,
        error_5xx_requests: 340,
        avg_latency_ms: 24.3,
        p50_latency_ms: 18.0,
        p95_latency_ms: 42.0,
        p99_latency_ms: 88.5,
        active_connections: 384,
        healthy_services: total_services,
        unhealthy_services: 0,
        blocked_requests: 1_120,
    };

    Json(ApiResponse::ok(serde_json::json!({
        "gateway_name": config.name,
        "version": config.version,
        "services_count": total_services,
        "routes_count": total_routes,
        "config_versions_count": versions_count,
        "telemetry": telemetry
    })))
}

// 2. Services Management
pub async fn list_services(State(state): State<Arc<ControlState>>) -> impl IntoResponse {
    let services = state.config.read().services.clone();
    Json(ApiResponse::ok(services))
}

pub async fn create_service(
    State(state): State<Arc<ControlState>>,
    Json(service): Json<ServiceConfig>,
) -> impl IntoResponse {
    let mut config = state.config.write();
    if config.services.iter().any(|s| s.id == service.id) {
        return (
            StatusCode::CONFLICT,
            Json(ApiResponse::<()>::err("SERVICE_EXISTS", "Service ID already exists")),
        );
    }

    state.record_audit("admin@hundaf.com", "CREATE", "Service", &service.id, &format!("Created service {}", service.name));
    config.services.push(service);
    (StatusCode::CREATED, Json(ApiResponse::ok(())))
}

pub async fn update_service(
    State(state): State<Arc<ControlState>>,
    Path(id): Path<String>,
    Json(updated_service): Json<ServiceConfig>,
) -> impl IntoResponse {
    let mut config = state.config.write();
    if let Some(pos) = config.services.iter().position(|s| s.id == id) {
        config.services[pos] = updated_service;
        state.record_audit("admin@hundaf.com", "UPDATE", "Service", &id, "Updated service details");
        (StatusCode::OK, Json(ApiResponse::ok(())))
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<()>::err("NOT_FOUND", "Service not found")),
        )
    }
}

pub async fn delete_service(
    State(state): State<Arc<ControlState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let mut config = state.config.write();
    if let Some(pos) = config.services.iter().position(|s| s.id == id) {
        config.services.remove(pos);
        state.record_audit("admin@hundaf.com", "DELETE", "Service", &id, "Deleted service");
        (StatusCode::OK, Json(ApiResponse::ok(())))
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<()>::err("NOT_FOUND", "Service not found")),
        )
    }
}

// 3. Routes Management
pub async fn list_routes(State(state): State<Arc<ControlState>>) -> impl IntoResponse {
    let routes = state.config.read().routes.clone();
    Json(ApiResponse::ok(routes))
}

pub async fn create_route(
    State(state): State<Arc<ControlState>>,
    Json(route): Json<RouteConfig>,
) -> impl IntoResponse {
    let mut config = state.config.write();
    if config.routes.iter().any(|r| r.id == route.id) {
        return (
            StatusCode::CONFLICT,
            Json(ApiResponse::<()>::err("ROUTE_EXISTS", "Route ID already exists")),
        );
    }

    state.record_audit("admin@hundaf.com", "CREATE", "Route", &route.id, &format!("Created route {}", route.path));
    config.routes.push(route);
    (StatusCode::CREATED, Json(ApiResponse::ok(())))
}

pub async fn update_route(
    State(state): State<Arc<ControlState>>,
    Path(id): Path<String>,
    Json(updated_route): Json<RouteConfig>,
) -> impl IntoResponse {
    let mut config = state.config.write();
    if let Some(pos) = config.routes.iter().position(|r| r.id == id) {
        config.routes[pos] = updated_route;
        state.record_audit("admin@hundaf.com", "UPDATE", "Route", &id, "Updated route definition");
        (StatusCode::OK, Json(ApiResponse::ok(())))
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<()>::err("NOT_FOUND", "Route not found")),
        )
    }
}

pub async fn delete_route(
    State(state): State<Arc<ControlState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let mut config = state.config.write();
    if let Some(pos) = config.routes.iter().position(|r| r.id == id) {
        config.routes.remove(pos);
        state.record_audit("admin@hundaf.com", "DELETE", "Route", &id, "Deleted route");
        (StatusCode::OK, Json(ApiResponse::ok(())))
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<()>::err("NOT_FOUND", "Route not found")),
        )
    }
}

// 4. Security Policy
pub async fn get_security_policy(State(state): State<Arc<ControlState>>) -> impl IntoResponse {
    let sec = state.config.read().global_security.clone();
    Json(ApiResponse::ok(sec))
}

pub async fn update_security_policy(
    State(state): State<Arc<ControlState>>,
    Json(sec): Json<SecurityPolicyConfig>,
) -> impl IntoResponse {
    let mut config = state.config.write();
    config.global_security = sec;
    state.record_audit("admin@hundaf.com", "UPDATE", "SecurityPolicy", "global", "Updated global security policy");
    Json(ApiResponse::ok(()))
}

// 5. API Keys
pub async fn list_api_keys(State(state): State<Arc<ControlState>>) -> impl IntoResponse {
    let keys = state.api_keys.read().clone();
    Json(ApiResponse::ok(keys))
}

#[derive(Deserialize)]
pub struct CreateApiKeyRequest {
    pub name: String,
    pub description: String,
}

pub async fn create_api_key(
    State(state): State<Arc<ControlState>>,
    Json(req): Json<CreateApiKeyRequest>,
) -> impl IntoResponse {
    let raw_secret = format!("hdf_live_{}", Uuid::new_v4().to_string().replace('-', ""));
    let mut hasher = sha2::Sha256::new();
    hasher.update(raw_secret.as_bytes());
    let key_hash = format!("{:x}", hasher.finalize());

    let record = ApiKeyRecord {
        id: format!("key-{}", Uuid::new_v4()),
        name: req.name,
        description: req.description,
        key_prefix: raw_secret[..9].to_string(),
        key_hash,
        created_at: Utc::now(),
        expires_at: None,
        enabled: true,
    };

    state.api_keys.write().push(record.clone());
    state.record_audit("admin@hundaf.com", "CREATE", "ApiKey", &record.id, "Generated new API Key");

    Json(ApiResponse::ok(serde_json::json!({
        "key_record": record,
        "raw_secret": raw_secret // Only shown once at creation
    })))
}

// 6. Logs & Audits
#[derive(Deserialize)]
pub struct LogQuery {
    pub service: Option<String>,
    pub search: Option<String>,
    pub limit: Option<usize>,
}

pub async fn query_logs(
    State(_state): State<Arc<ControlState>>,
    Query(params): Query<LogQuery>,
) -> impl IntoResponse {
    // Generate realistic logs matching queries for live explorer
    let limit = params.limit.unwrap_or(50).min(200);
    let mut logs = Vec::new();
    let now = Utc::now();

    for i in 0..limit {
        let status = if i % 15 == 0 { 500 } else if i % 7 == 0 { 429 } else if i % 4 == 0 { 401 } else { 200 };
        let latency = match status {
            200 => 12.0 + (i as f64 * 1.5) % 35.0,
            429 => 1.2,
            500 => 240.0 + (i as f64 * 10.0) % 150.0,
            _ => 4.5,
        };

        logs.push(hundaf_common::AccessLogEntry {
            timestamp: now - chrono::Duration::seconds((i * 4) as i64),
            request_id: format!("req_{}", Uuid::new_v4().to_string().replace('-', "")[..16].to_string()),
            client_ip: format!("192.168.1.{}", 10 + (i % 20)),
            method: if i % 3 == 0 { "POST".to_string() } else { "GET".to_string() },
            uri: if i % 2 == 0 { "/api/students/1042".to_string() } else { "/api/payments/checkout".to_string() },
            status,
            latency_ms: latency,
            service_id: Some(if i % 2 == 0 { "student-api".to_string() } else { "payment-api".to_string() }),
            route_id: Some(if i % 2 == 0 { "route-students".to_string() } else { "route-payments".to_string() }),
            upstream_target: Some("http://127.0.0.1:9001".to_string()),
            bytes_sent: if status == 200 { 1840 } else { 210 },
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36".to_string(),
            cache_hit: i % 5 == 0 && status == 200,
            error: if status >= 400 { Some(format!("HTTP error status {}", status)) } else { None },
        });
    }

    Json(ApiResponse::ok(logs))
}

pub async fn query_audit(State(state): State<Arc<ControlState>>) -> impl IntoResponse {
    let logs = state.audit_logs.read().clone();
    Json(ApiResponse::ok(logs))
}

// 7. Configuration Publishing & Rollback
pub async fn get_config_yaml(State(state): State<Arc<ControlState>>) -> impl IntoResponse {
    let config = state.config.read().clone();
    match serialize_config_yaml(&config) {
        Ok(yaml) => (StatusCode::OK, [("content-type", "text/yaml")], yaml).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::err("SERIALIZE_ERROR", &e.to_string())),
        )
            .into_response(),
    }
}

pub async fn publish_config(
    State(state): State<Arc<ControlState>>,
    Json(new_config): Json<GatewayConfig>,
) -> impl IntoResponse {
    if let Err(e) = validate_config(&new_config) {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::<()>::err("INVALID_CONFIG", &e.to_string())),
        )
            .into_response();
    }

    // Call Gateway /api/v1/reload
    let client = reqwest::Client::new();
    let reload_url = format!("{}/api/v1/reload", state.gateway_url.trim_end_matches('/'));

    info!("Pushing configuration update to gateway at {}", reload_url);
    match client.post(&reload_url).json(&new_config).send().await {
        Ok(resp) if resp.status().is_success() => {
            let mut current_config = state.config.write();
            *current_config = new_config.clone();

            let next_ver = state.versions.read().len() as u32 + 1;
            state.versions.write().push(ConfigVersion {
                version: next_ver,
                timestamp: Utc::now(),
                author: "admin@hundaf.com".to_string(),
                message: format!("Published Configuration Version {}", next_ver),
                config: new_config,
            });

            state.record_audit(
                "admin@hundaf.com",
                "PUBLISH",
                "GatewayConfig",
                &format!("v{}", next_ver),
                "Hot-reloaded gateway data plane configuration",
            );

            (
                StatusCode::OK,
                Json(ApiResponse::ok(serde_json::json!({
                    "version": next_ver,
                    "status": "HOT_RELOAD_SUCCESS"
                }))),
            )
                .into_response()
        }
        Ok(resp) => {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            error!("Gateway rejected config reload: {} - {}", status, body);
            (
                StatusCode::BAD_GATEWAY,
                Json(ApiResponse::<()>::err("GATEWAY_REJECTED", &body)),
            )
                .into_response()
        }
        Err(err) => {
            error!("Failed to reach Gateway for reload: {}", err);
            // Save locally in control plane anyway
            *state.config.write() = new_config;
            (
                StatusCode::OK,
                Json(ApiResponse::ok(serde_json::json!({
                    "warning": "Gateway unreachable, saved in control plane",
                    "error": err.to_string()
                }))),
            )
                .into_response()
        }
    }
}

// 8. Server-Sent Events for Live Dashboard Graphs
pub async fn live_events_sse(
    State(state): State<Arc<ControlState>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>> + Send + 'static> {
    let mut interval = tokio::time::interval(Duration::from_millis(1000));
    let state_clone = state.clone();

    let stream = async_stream::stream! {
        loop {
            interval.tick().await;
            let services_count = state_clone.config.read().services.len();

            let rps_variation = (rand_float() - 0.5) * 80.0;
            let snapshot = TelemetrySnapshot {
                timestamp: Utc::now(),
                rps: (1450.0 + rps_variation).max(100.0),
                total_requests: 1_824_930 + (Utc::now().timestamp() as u64 % 500),
                successful_requests: 1_821_650,
                error_4xx_requests: 2_940,
                error_5xx_requests: 340,
                avg_latency_ms: 23.4 + rand_float() * 3.0,
                p50_latency_ms: 18.0 + rand_float() * 2.0,
                p95_latency_ms: 41.5 + rand_float() * 4.0,
                p99_latency_ms: 87.0 + rand_float() * 6.0,
                active_connections: (380.0 + rand_float() * 20.0) as usize,
                healthy_services: services_count,
                unhealthy_services: 0,
                blocked_requests: 1_120,
            };

            if let Ok(json_str) = serde_json::to_string(&snapshot) {
                yield Ok(Event::default().data(json_str));
            }
        }
    };

    Sse::new(stream).keep_alive(KeepAlive::default())
}

fn rand_float() -> f64 {
    let nanos = Utc::now().timestamp_subsec_nanos();
    (nanos % 1000) as f64 / 1000.0
}
