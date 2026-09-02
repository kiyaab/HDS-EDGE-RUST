use bytes::Bytes;
use http::{HeaderMap, Method, StatusCode};
use hundaf_circuit_breaker::CircuitBreaker;
use hundaf_common::{GatewayError, Result, RetryConfig, ServiceConfig};
use hundaf_load_balancer::TargetState;
use reqwest::Client;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, error, warn};

#[derive(Clone)]
pub struct ProxyClient {
    client: Client,
}

impl ProxyClient {
    pub fn new() -> Self {
        let client = Client::builder()
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(100)
            .tcp_keepalive(Duration::from_secs(60))
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();

        Self { client }
    }

    pub async fn forward_request(
        &self,
        method: Method,
        target: &TargetState,
        path_and_query: &str,
        headers: HeaderMap,
        body: Bytes,
        service: &ServiceConfig,
        circuit_breaker: &Arc<CircuitBreaker>,
    ) -> Result<(StatusCode, HeaderMap, Bytes)> {
        // Check circuit breaker first
        circuit_breaker.acquire_permission()?;

        // Track active connection
        target.active_connections.fetch_add(1, Ordering::Relaxed);

        let max_retries = service
            .retry
            .as_ref()
            .map(|r| r.max_retries)
            .unwrap_or(0);
        let retry_delay_ms = service
            .retry
            .as_ref()
            .map(|r| r.delay_ms)
            .unwrap_or(100);
        let retry_statuses = service
            .retry
            .as_ref()
            .map(|r| r.retry_statuses.clone())
            .unwrap_or_default();

        let base_url = target.config.url.trim_end_matches('/');
        let target_url = format!("{}{}", base_url, path_and_query);

        let mut attempts = 0;
        let mut last_error = None;

        while attempts <= max_retries {
            if attempts > 0 {
                tokio::time::sleep(Duration::from_millis(retry_delay_ms * attempts as u64)).await;
            }
            attempts += 1;

            let mut req_builder = self.client.request(method.clone(), &target_url);

            // Copy request headers
            for (name, value) in &headers {
                if name != "host" && name != "content-length" {
                    req_builder = req_builder.header(name, value);
                }
            }

            if !body.is_empty() {
                req_builder = req_builder.body(body.clone());
            }

            let timeout_duration = Duration::from_secs(service.timeout_secs.max(1));
            let send_future = req_builder.timeout(timeout_duration).send();

            match send_future.await {
                Ok(response) => {
                    let status = response.status();
                    let res_headers = response.headers().clone();

                    if retry_statuses.contains(&status.as_u16()) && attempts <= max_retries {
                        warn!(
                            "Upstream {} returned retryable status {}. Retrying attempt {}/{}",
                            target_url,
                            status.as_u16(),
                            attempts,
                            max_retries
                        );
                        continue;
                    }

                    let res_body = response.bytes().await.map_err(|e| {
                        GatewayError::UpstreamError(format!("Failed to read upstream body: {}", e))
                    })?;

                    let is_success = status.is_success() || status.is_redirection() || status.is_client_error();
                    circuit_breaker.record_result(is_success);
                    target.active_connections.fetch_sub(1, Ordering::Relaxed);

                    return Ok((status, res_headers, res_body));
                }
                Err(err) => {
                    debug!("Upstream request attempt {} failed: {}", attempts, err);
                    if err.is_timeout() {
                        last_error = Some(GatewayError::UpstreamTimeout(format!(
                            "Upstream target {} timed out",
                            target_url
                        )));
                    } else {
                        last_error = Some(GatewayError::UpstreamError(format!(
                            "Failed to connect to upstream {}: {}",
                            target_url, err
                        )));
                    }
                }
            }
        }

        // If we reached here, request failed
        circuit_breaker.record_result(false);
        target.active_connections.fetch_sub(1, Ordering::Relaxed);

        Err(last_error.unwrap_or_else(|| GatewayError::UpstreamError("Unknown upstream error".to_string())))
    }
}

impl Default for ProxyClient {
    fn default() -> Self {
        Self::new()
    }
}
