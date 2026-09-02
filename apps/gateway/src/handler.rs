use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, Response, StatusCode};
use axum::response::IntoResponse;
use bytes::Bytes;
use chrono::Utc;
use hundaf_authentication::*;
use hundaf_cache::ResponseCache;
use hundaf_common::constants::*;
use hundaf_common::{AccessLogEntry, GatewayError, RateLimitStrategy, Result};
use hundaf_proxy::{handle_websocket_proxy, transform_request_headers};
use hundaf_rate_limit::RateLimiter;
use hundaf_security::*;
use http_body_util::BodyExt;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::Instant;
use uuid::Uuid;

use crate::state::GatewayState;

pub async fn gateway_handler(
    State(state): State<GatewayState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
) -> Response<Body> {
    let start_time = Instant::now();
    let request_id = Uuid::new_v4().to_string();
    let client_ip = addr.ip().to_string();

    // Increment active connections
    state.metrics.active_connections.fetch_add(1, Ordering::Relaxed);

    let (parts, body) = req.into_parts();
    let method = parts.method;
    let uri = parts.uri;
    let path = uri.path().to_string();
    let query = uri.query().map(|q| q.to_string());
    let mut req_headers = parts.headers;
    let host = req_headers.get("host").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    let user_agent = req_headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string();

    let config = state.config_manager.get_config();

    // 1. Global IP filter
    if let Err(err) = check_ip_access(&client_ip, &config.global_security.ip_filter) {
        state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
        return error_response(err, &request_id, start_time, &state, &client_ip, &method, &path, None, None, &user_agent);
    }

    // 2. Route matching
    let matched_route = {
        let router = state.router.read();
        router.match_route(method.as_str(), &path, host.as_deref())
    };

    let matched = match matched_route {
        Some(m) => m,
        None => {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(
                GatewayError::RouteNotFound(format!("No matching route for {} {}", method, path)),
                &request_id,
                start_time,
                &state,
                &client_ip,
                &method,
                &path,
                None,
                None,
                &user_agent,
            );
        }
    };

    let route = matched.route;
    let service_id = route.service_id.clone();

    // 3. CORS Preflight check
    if is_cors_preflight(&method, &req_headers) {
        state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
        return make_cors_preflight_response::<Body>(&req_headers, &route.cors);
    }

    // Read body sample for WAF inspection & forwarding
    let body_bytes = match body.collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(e) => {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(
                GatewayError::Internal(format!("Failed to read request body: {}", e)),
                &request_id,
                start_time,
                &state,
                &client_ip,
                &method,
                &path,
                Some(&service_id),
                Some(&route.id),
                &user_agent,
            );
        }
    };

    let body_str_sample = std::str::from_utf8(&body_bytes).ok();

    // 4. Route-level Security (IP Filter, WAF)
    if let Some(sec) = &route.security {
        if let Err(err) = check_ip_access(&client_ip, &sec.ip_filter) {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(err, &request_id, start_time, &state, &client_ip, &method, &path, Some(&service_id), Some(&route.id), &user_agent);
        }
        if let Err(err) = inspect_request_waf(&path, query.as_deref(), body_str_sample, &sec.waf) {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(err, &request_id, start_time, &state, &client_ip, &method, &path, Some(&service_id), Some(&route.id), &user_agent);
        }
    }

    // 5. Authentication: API Key & JWT
    let api_key_val = match validate_api_key(&req_headers, &route.api_key) {
        Ok(key) => key,
        Err(err) => {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(err, &request_id, start_time, &state, &client_ip, &method, &path, Some(&service_id), Some(&route.id), &user_agent);
        }
    };

    let jwt_claims = match validate_jwt_token(&req_headers, &route.jwt) {
        Ok(claims) => claims,
        Err(err) => {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(err, &request_id, start_time, &state, &client_ip, &method, &path, Some(&service_id), Some(&route.id), &user_agent);
        }
    };

    let user_id = jwt_claims.as_ref().and_then(|c| c.sub.as_deref());

    // 6. Rate Limiting
    let mut rate_limit_info = None;
    if let Some(rl_config) = &route.rate_limit {
        let rl_key = RateLimiter::build_key(
            &rl_config.strategy,
            &route.id,
            Some(&client_ip),
            api_key_val.as_deref(),
            user_id,
        );
        match state.rate_limiter.check_rate_limit(&rl_key, rl_config) {
            Ok(info) => rate_limit_info = Some(info),
            Err(err) => {
                state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
                return error_response(err, &request_id, start_time, &state, &client_ip, &method, &path, Some(&service_id), Some(&route.id), &user_agent);
            }
        }
    }

    // 7. Caching layer check (for idempotent GET/HEAD methods)
    let cache_key = ResponseCache::generate_cache_key(method.as_str(), &path);
    if (method == Method::GET || method == Method::HEAD) && route.cache.as_ref().map(|c| c.enabled).unwrap_or(false) {
        if let Some(cached) = state.cache.get(&cache_key) {
            let latency_ms = start_time.elapsed().as_secs_f64() * 1000.0;
            state.metrics.record_request(cached.status.as_u16(), latency_ms, Some(&service_id));

            state.log_buffer.push(AccessLogEntry {
                timestamp: Utc::now(),
                request_id: request_id.clone(),
                client_ip: client_ip.clone(),
                method: method.to_string(),
                uri: path.clone(),
                status: cached.status.as_u16(),
                latency_ms,
                service_id: Some(service_id.clone()),
                route_id: Some(route.id.clone()),
                upstream_target: None,
                bytes_sent: cached.body.len(),
                user_agent: user_agent.clone(),
                cache_hit: true,
                error: None,
            });

            let mut res = Response::builder()
                .status(cached.status)
                .body(Body::from(cached.body))
                .unwrap();

            *res.headers_mut() = cached.headers;
            res.headers_mut().insert(HEADER_REQUEST_ID, HeaderValue::from_str(&request_id).unwrap());
            res.headers_mut().insert(HEADER_HUNDAF_CACHE, HeaderValue::from_static("HIT"));
            apply_cors_headers(res.headers_mut(), &req_headers, &route.cors);

            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return res;
        }
    }

    // 8. Service & Upstream target selection
    let service = match config.services.iter().find(|s| s.id == service_id) {
        Some(s) => s.clone(),
        None => {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(
                GatewayError::ServiceNotFound(format!("Service {} not configured", service_id)),
                &request_id,
                start_time,
                &state,
                &client_ip,
                &method,
                &path,
                Some(&service_id),
                Some(&route.id),
                &user_agent,
            );
        }
    };

    let lb = match state.load_balancers.get(&service_id) {
        Some(l) => l,
        None => {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(
                GatewayError::NoHealthyUpstreams(service_id.clone()),
                &request_id,
                start_time,
                &state,
                &client_ip,
                &method,
                &path,
                Some(&service_id),
                Some(&route.id),
                &user_agent,
            );
        }
    };

    let target = match lb.select_target(Some(&client_ip)) {
        Ok(t) => t,
        Err(err) => {
            state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
            return error_response(err, &request_id, start_time, &state, &client_ip, &method, &path, Some(&service_id), Some(&route.id), &user_agent);
        }
    };

    // 9. SSRF target validation
    let enforce_ssrf = route
        .security
        .as_ref()
        .map(|s| s.ssrf_protection)
        .unwrap_or(config.global_security.ssrf_protection);
    if let Err(err) = validate_ssrf_safe_url(&target.config.url, enforce_ssrf) {
        state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
        return error_response(err, &request_id, start_time, &state, &client_ip, &method, &path, Some(&service_id), Some(&route.id), &user_agent);
    }

    // 10. Transform headers and forward
    transform_request_headers(
        &mut req_headers,
        &request_id,
        &client_ip,
        host.as_deref(),
        &route.headers,
    );

    let circuit_breaker = state
        .circuit_breakers
        .get_or_create(&service_id, service.circuit_breaker.as_ref());

    let target_path_and_query = if let Some(q) = query {
        format!("{}?{}", matched.rewritten_path, q)
    } else {
        matched.rewritten_path.clone()
    };

    let forward_res = state
        .proxy_client
        .forward_request(
            method.clone(),
            &target,
            &target_path_and_query,
            req_headers.clone(),
            body_bytes,
            &service,
            &circuit_breaker,
        )
        .await;

    let latency_ms = start_time.elapsed().as_secs_f64() * 1000.0;
    state.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);

    match forward_res {
        Ok((status, mut res_headers, res_body)) => {
            // Observability
            state.metrics.record_request(status.as_u16(), latency_ms, Some(&service_id));

            state.log_buffer.push(AccessLogEntry {
                timestamp: Utc::now(),
                request_id: request_id.clone(),
                client_ip: client_ip.clone(),
                method: method.to_string(),
                uri: path.clone(),
                status: status.as_u16(),
                latency_ms,
                service_id: Some(service_id.clone()),
                route_id: Some(route.id.clone()),
                upstream_target: Some(target.config.url.clone()),
                bytes_sent: res_body.len(),
                user_agent: user_agent.clone(),
                cache_hit: false,
                error: None,
            });

            // Cache response if configured and status is success
            if (method == Method::GET || method == Method::HEAD)
                && status.is_success()
                && route.cache.as_ref().map(|c| c.enabled).unwrap_or(false)
            {
                if let Some(cache_cfg) = &route.cache {
                    state.cache.put(
                        cache_key,
                        status,
                        res_headers.clone(),
                        res_body.clone(),
                        cache_cfg,
                    );
                }
            }

            // Inject Hundaf Edge response headers
            if let Ok(v) = HeaderValue::from_str(&request_id) {
                res_headers.insert(HEADER_REQUEST_ID, v);
            }
            if let Ok(v) = HeaderValue::from_str(GATEWAY_NAME) {
                res_headers.insert(HEADER_HUNDAF_EDGE, v);
            }
            if let Ok(v) = HeaderValue::from_str(&service_id) {
                res_headers.insert(HEADER_HUNDAF_UPSTREAM, v);
            }
            if let Ok(v) = HeaderValue::from_str(&format!("{:.2}", latency_ms)) {
                res_headers.insert(HEADER_HUNDAF_LATENCY, v);
            }
            res_headers.insert(HEADER_HUNDAF_CACHE, HeaderValue::from_static("MISS"));

            // Apply Rate Limit response headers
            if let Some(info) = rate_limit_info {
                if let Ok(v) = HeaderValue::from_str(&info.limit.to_string()) {
                    res_headers.insert("x-ratelimit-limit", v);
                }
                if let Ok(v) = HeaderValue::from_str(&info.remaining.to_string()) {
                    res_headers.insert("x-ratelimit-remaining", v);
                }
                if let Ok(v) = HeaderValue::from_str(&info.reset_epoch_secs.to_string()) {
                    res_headers.insert("x-ratelimit-reset", v);
                }
            }

            // Apply Security & CORS headers
            if let Some(sec) = &route.security {
                apply_security_headers(&mut res_headers, &sec.security_headers);
            } else {
                apply_security_headers(&mut res_headers, &config.global_security.security_headers);
            }
            apply_cors_headers(&mut res_headers, &req_headers, &route.cors);

            let mut response = Response::builder()
                .status(status)
                .body(Body::from(res_body))
                .unwrap();

            *response.headers_mut() = res_headers;
            response
        }
        Err(err) => error_response(
            err,
            &request_id,
            start_time,
            &state,
            &client_ip,
            &method,
            &path,
            Some(&service_id),
            Some(&route.id),
            &user_agent,
        ),
    }
}

fn error_response(
    err: GatewayError,
    request_id: &str,
    start_time: Instant,
    state: &GatewayState,
    client_ip: &str,
    method: &Method,
    path: &str,
    service_id: Option<&str>,
    route_id: Option<&str>,
    user_agent: &str,
) -> Response<Body> {
    let status_code = StatusCode::from_u16(err.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let latency_ms = start_time.elapsed().as_secs_f64() * 1000.0;

    state.metrics.record_request(status_code.as_u16(), latency_ms, service_id);

    state.log_buffer.push(AccessLogEntry {
        timestamp: Utc::now(),
        request_id: request_id.to_string(),
        client_ip: client_ip.to_string(),
        method: method.to_string(),
        uri: path.to_string(),
        status: status_code.as_u16(),
        latency_ms,
        service_id: service_id.map(|s| s.to_string()),
        route_id: route_id.map(|r| r.to_string()),
        upstream_target: None,
        bytes_sent: 0,
        user_agent: user_agent.to_string(),
        cache_hit: false,
        error: Some(err.to_string()),
    });

    let body_json = serde_json::json!({
        "success": false,
        "error": {
            "code": err.error_code(),
            "message": err.to_string(),
            "request_id": request_id,
            "latency_ms": format!("{:.2}", latency_ms)
        }
    });

    let body_str = serde_json::to_string_pretty(&body_json).unwrap();

    let mut res = Response::builder()
        .status(status_code)
        .header("content-type", "application/json")
        .header(HEADER_REQUEST_ID, request_id)
        .header(HEADER_HUNDAF_EDGE, GATEWAY_NAME)
        .body(Body::from(body_str))
        .unwrap();

    res
}
