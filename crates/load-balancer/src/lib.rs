use hundaf_common::{GatewayError, LoadBalancerAlgorithm, Result, TargetConfig};
use parking_lot::RwLock;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct TargetState {
    pub config: TargetConfig,
    pub is_healthy: bool,
    pub active_connections: Arc<AtomicUsize>,
}

pub struct LoadBalancer {
    service_id: String,
    algorithm: LoadBalancerAlgorithm,
    targets: RwLock<Vec<TargetState>>,
    round_robin_counter: AtomicUsize,
}

impl LoadBalancer {
    pub fn new(
        service_id: String,
        algorithm: LoadBalancerAlgorithm,
        targets: Vec<TargetConfig>,
    ) -> Self {
        let target_states = targets
            .into_iter()
            .map(|config| TargetState {
                config,
                is_healthy: true,
                active_connections: Arc::new(AtomicUsize::new(0)),
            })
            .collect();

        Self {
            service_id,
            algorithm,
            targets: RwLock::new(target_states),
            round_robin_counter: AtomicUsize::new(0),
        }
    }

    pub fn update_target_health(&self, url: &str, is_healthy: bool) {
        let mut targets = self.targets.write();
        if let Some(target) = targets.iter_mut().find(|t| t.config.url == url) {
            target.is_healthy = is_healthy;
        }
    }

    pub fn get_healthy_targets(&self) -> Vec<TargetState> {
        self.targets
            .read()
            .iter()
            .filter(|t| t.config.enabled && t.is_healthy)
            .cloned()
            .collect()
    }

    pub fn select_target(&self, client_ip: Option<&str>) -> Result<TargetState> {
        let healthy = self.get_healthy_targets();
        if healthy.is_empty() {
            return Err(GatewayError::NoHealthyUpstreams(self.service_id.clone()));
        }

        match self.algorithm {
            LoadBalancerAlgorithm::RoundRobin => {
                let idx = self.round_robin_counter.fetch_add(1, Ordering::Relaxed);
                Ok(healthy[idx % healthy.len()].clone())
            }
            LoadBalancerAlgorithm::Weighted => {
                let total_weight: u32 = healthy.iter().map(|t| t.config.weight.max(1)).sum();
                let mut pick = (self.round_robin_counter.fetch_add(1, Ordering::Relaxed) as u32) % total_weight;
                for target in &healthy {
                    let w = target.config.weight.max(1);
                    if pick < w {
                        return Ok(target.clone());
                    }
                    pick -= w;
                }
                Ok(healthy[0].clone())
            }
            LoadBalancerAlgorithm::LeastConnections => {
                let best = healthy
                    .into_iter()
                    .min_by_key(|t| t.active_connections.load(Ordering::Relaxed))
                    .unwrap();
                Ok(best)
            }
            LoadBalancerAlgorithm::IpHash => {
                if let Some(ip) = client_ip {
                    let mut hasher = DefaultHasher::new();
                    ip.hash(&mut hasher);
                    let hash_val = hasher.finish() as usize;
                    Ok(healthy[hash_val % healthy.len()].clone())
                } else {
                    let idx = self.round_robin_counter.fetch_add(1, Ordering::Relaxed);
                    Ok(healthy[idx % healthy.len()].clone())
                }
            }
        }
    }
}

pub struct LoadBalancerRegistry {
    balancers: RwLock<HashMap<String, Arc<LoadBalancer>>>,
}

impl LoadBalancerRegistry {
    pub fn new() -> Self {
        Self {
            balancers: RwLock::new(HashMap::new()),
        }
    }

    pub fn register(&self, service_id: &str, balancer: Arc<LoadBalancer>) {
        self.balancers.write().insert(service_id.to_string(), balancer);
    }

    pub fn get(&self, service_id: &str) -> Option<Arc<LoadBalancer>> {
        self.balancers.read().get(service_id).cloned()
    }
}

impl Default for LoadBalancerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_round_robin_and_failover() {
        let targets = vec![
            TargetConfig {
                url: "http://127.0.0.1:8001".to_string(),
                weight: 1,
                enabled: true,
            },
            TargetConfig {
                url: "http://127.0.0.1:8002".to_string(),
                weight: 1,
                enabled: true,
            },
        ];

        let lb = LoadBalancer::new("test-service".to_string(), LoadBalancerAlgorithm::RoundRobin, targets);

        let t1 = lb.select_target(None).unwrap();
        let t2 = lb.select_target(None).unwrap();
        assert_ne!(t1.config.url, t2.config.url);

        // Mark 8001 unhealthy
        lb.update_target_health("http://127.0.0.1:8001", false);
        let t3 = lb.select_target(None).unwrap();
        let t4 = lb.select_target(None).unwrap();
        assert_eq!(t3.config.url, "http://127.0.0.1:8002");
        assert_eq!(t4.config.url, "http://127.0.0.1:8002");
    }
}
