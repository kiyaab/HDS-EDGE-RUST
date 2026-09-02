use chrono::Utc;
use dashmap::DashMap;
use hundaf_common::TelemetrySnapshot;
use parking_lot::RwLock;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

pub struct MetricsRegistry {
    pub total_requests: AtomicU64,
    pub successful_requests: AtomicU64,
    pub error_4xx_requests: AtomicU64,
    pub error_5xx_requests: AtomicU64,
    pub blocked_requests: AtomicU64,
    pub active_connections: AtomicUsize,

    // Latencies stored for percentile calculations (window of last 1000 requests)
    recent_latencies: RwLock<VecDeque<f64>>,

    // Service-level metrics: ServiceID -> (Requests, Errors)
    pub service_requests: Arc<DashMap<String, AtomicU64>>,
    pub service_errors: Arc<DashMap<String, AtomicU64>>,
}

impl MetricsRegistry {
    pub fn new() -> Self {
        Self {
            total_requests: AtomicU64::new(0),
            successful_requests: AtomicU64::new(0),
            error_4xx_requests: AtomicU64::new(0),
            error_5xx_requests: AtomicU64::new(0),
            blocked_requests: AtomicU64::new(0),
            active_connections: AtomicUsize::new(0),
            recent_latencies: RwLock::new(VecDeque::with_capacity(1000)),
            service_requests: Arc::new(DashMap::new()),
            service_errors: Arc::new(DashMap::new()),
        }
    }

    pub fn record_request(&self, status: u16, latency_ms: f64, service_id: Option<&str>) {
        self.total_requests.fetch_add(1, Ordering::Relaxed);

        if status < 400 {
            self.successful_requests.fetch_add(1, Ordering::Relaxed);
        } else if status < 500 {
            self.error_4xx_requests.fetch_add(1, Ordering::Relaxed);
            if status == 429 || status == 403 {
                self.blocked_requests.fetch_add(1, Ordering::Relaxed);
            }
        } else {
            self.error_5xx_requests.fetch_add(1, Ordering::Relaxed);
        }

        if let Some(s_id) = service_id {
            self.service_requests
                .entry(s_id.to_string())
                .or_insert_with(|| AtomicU64::new(0))
                .fetch_add(1, Ordering::Relaxed);

            if status >= 400 {
                self.service_errors
                    .entry(s_id.to_string())
                    .or_insert_with(|| AtomicU64::new(0))
                    .fetch_add(1, Ordering::Relaxed);
            }
        }

        let mut latencies = self.recent_latencies.write();
        if latencies.len() >= 1000 {
            latencies.pop_front();
        }
        latencies.push_back(latency_ms);
    }

    pub fn calculate_percentiles(&self) -> (f64, f64, f64, f64) {
        let latencies = self.recent_latencies.read();
        if latencies.is_empty() {
            return (0.0, 0.0, 0.0, 0.0);
        }

        let mut sorted: Vec<f64> = latencies.iter().copied().collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let count = sorted.len();
        let avg: f64 = sorted.iter().sum::<f64>() / count as f64;
        let p50 = sorted[(count as f64 * 0.50) as usize];
        let p95 = sorted[((count as f64 * 0.95) as usize).min(count - 1)];
        let p99 = sorted[((count as f64 * 0.99) as usize).min(count - 1)];

        (avg, p50, p95, p99)
    }

    pub fn snapshot(&self, healthy_services: usize, unhealthy_services: usize) -> TelemetrySnapshot {
        let (avg, p50, p95, p99) = self.calculate_percentiles();
        let total = self.total_requests.load(Ordering::Relaxed);
        let success = self.successful_requests.load(Ordering::Relaxed);
        let e4xx = self.error_4xx_requests.load(Ordering::Relaxed);
        let e5xx = self.error_5xx_requests.load(Ordering::Relaxed);
        let blocked = self.blocked_requests.load(Ordering::Relaxed);
        let active = self.active_connections.load(Ordering::Relaxed);

        TelemetrySnapshot {
            timestamp: Utc::now(),
            rps: 0.0, // Calculated dynamically across time intervals
            total_requests: total,
            successful_requests: success,
            error_4xx_requests: e4xx,
            error_5xx_requests: e5xx,
            avg_latency_ms: avg,
            p50_latency_ms: p50,
            p95_latency_ms: p95,
            p99_latency_ms: p99,
            active_connections: active,
            healthy_services,
            unhealthy_services,
            blocked_requests: blocked,
        }
    }

    pub fn render_prometheus(&self) -> String {
        let (avg, p50, p95, p99) = self.calculate_percentiles();
        format!(
            "# HELP http_requests_total Total number of HTTP requests processed by HUNDAF EDGE\n\
             # TYPE http_requests_total counter\n\
             http_requests_total {}\n\
             # HELP http_requests_successful_total Successful HTTP requests (2xx, 3xx)\n\
             # TYPE http_requests_successful_total counter\n\
             http_requests_successful_total {}\n\
             # HELP http_requests_4xx_total Client error HTTP requests\n\
             # TYPE http_requests_4xx_total counter\n\
             http_requests_4xx_total {}\n\
             # HELP http_requests_5xx_total Server error HTTP requests\n\
             # TYPE http_requests_5xx_total counter\n\
             http_requests_5xx_total {}\n\
             # HELP http_requests_blocked_total Security and rate limit blocked requests\n\
             # TYPE http_requests_blocked_total counter\n\
             http_requests_blocked_total {}\n\
             # HELP active_connections Current live active connections\n\
             # TYPE active_connections gauge\n\
             active_connections {}\n\
             # HELP http_request_latency_ms Latency percentiles in milliseconds\n\
             # TYPE http_request_latency_ms summary\n\
             http_request_latency_ms{{quantile=\"0.50\"}} {:.2}\n\
             http_request_latency_ms{{quantile=\"0.95\"}} {:.2}\n\
             http_request_latency_ms{{quantile=\"0.99\"}} {:.2}\n\
             http_request_latency_ms_avg {:.2}\n",
            self.total_requests.load(Ordering::Relaxed),
            self.successful_requests.load(Ordering::Relaxed),
            self.error_4xx_requests.load(Ordering::Relaxed),
            self.error_5xx_requests.load(Ordering::Relaxed),
            self.blocked_requests.load(Ordering::Relaxed),
            self.active_connections.load(Ordering::Relaxed),
            p50,
            p95,
            p99,
            avg
        )
    }
}

impl Default for MetricsRegistry {
    fn default() -> Self {
        Self::new()
    }
}
