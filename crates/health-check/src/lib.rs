use hundaf_common::{HealthCheckConfig, ServiceConfig};
use hundaf_load_balancer::LoadBalancerRegistry;
use reqwest::Client;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tracing::{error, info, warn};

pub struct TargetHealthState {
    pub consecutive_successes: u32,
    pub consecutive_failures: u32,
    pub is_healthy: bool,
}

pub struct HealthCheckManager {
    registry: Arc<LoadBalancerRegistry>,
    client: Client,
    running_tasks: Arc<RwLock<Vec<JoinHandle<()>>>>,
    shutdown: Arc<AtomicBool>,
}

impl HealthCheckManager {
    pub fn new(registry: Arc<LoadBalancerRegistry>) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default();

        Self {
            registry,
            client,
            running_tasks: Arc::new(RwLock::new(Vec::new())),
            shutdown: Arc::new(AtomicBool::new(false)),
        }
    }

    pub async fn start_health_checks(&self, services: &[ServiceConfig]) {
        let mut tasks = self.running_tasks.write().await;
        for task in tasks.drain(..) {
            task.abort();
        }

        self.shutdown.store(false, Ordering::Relaxed);

        for service in services {
            if let Some(hc_config) = &service.health_check {
                let service_id = service.id.clone();
                let targets = service.targets.clone();
                let registry = self.registry.clone();
                let client = self.client.clone();
                let hc_config = hc_config.clone();
                let shutdown = self.shutdown.clone();

                let handle = tokio::spawn(async move {
                    run_service_health_checker(
                        service_id,
                        targets,
                        hc_config,
                        registry,
                        client,
                        shutdown,
                    )
                    .await;
                });
                tasks.push(handle);
            }
        }
    }

    pub async fn stop(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
        let mut tasks = self.running_tasks.write().await;
        for task in tasks.drain(..) {
            task.abort();
        }
    }
}

async fn run_service_health_checker(
    service_id: String,
    targets: Vec<hundaf_common::TargetConfig>,
    config: HealthCheckConfig,
    registry: Arc<LoadBalancerRegistry>,
    client: Client,
    shutdown: Arc<AtomicBool>,
) {
    let mut states: HashMap<String, TargetHealthState> = targets
        .iter()
        .map(|t| {
            (
                t.url.clone(),
                TargetHealthState {
                    consecutive_successes: 0,
                    consecutive_failures: 0,
                    is_healthy: true,
                },
            )
        })
        .collect();

    let mut interval = tokio::time::interval(Duration::from_secs(config.interval_secs.max(1)));

    while !shutdown.load(Ordering::Relaxed) {
        interval.tick().await;

        for target in &targets {
            let base_url = target.url.trim_end_matches('/');
            let path = if config.path.starts_with('/') {
                &config.path
            } else {
                &format!("/{}", config.path)
            };
            let probe_url = format!("{}{}", base_url, path);

            let res = client
                .get(&probe_url)
                .timeout(Duration::from_secs(config.timeout_secs.max(1)))
                .send()
                .await;

            let is_success = match res {
                Ok(resp) => resp.status().as_u16() == config.expected_status,
                Err(_) => false,
            };

            if let Some(state) = states.get_mut(&target.url) {
                if is_success {
                    state.consecutive_successes += 1;
                    state.consecutive_failures = 0;

                    if !state.is_healthy && state.consecutive_successes >= config.success_threshold {
                        state.is_healthy = true;
                        info!(
                            "Upstream target recovered: {} for service {}",
                            target.url, service_id
                        );
                        if let Some(lb) = registry.get(&service_id) {
                            lb.update_target_health(&target.url, true);
                        }
                    }
                } else {
                    state.consecutive_failures += 1;
                    state.consecutive_successes = 0;

                    if state.is_healthy && state.consecutive_failures >= config.failure_threshold {
                        state.is_healthy = false;
                        warn!(
                            "Upstream target failed health check: {} for service {}",
                            target.url, service_id
                        );
                        if let Some(lb) = registry.get(&service_id) {
                            lb.update_target_health(&target.url, false);
                        }
                    }
                }
            }
        }
    }
}
