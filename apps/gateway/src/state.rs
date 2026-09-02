use hundaf_authentication::*;
use hundaf_cache::ResponseCache;
use hundaf_circuit_breaker::CircuitBreakerRegistry;
use hundaf_common::{GatewayConfig, ServiceConfig};
use hundaf_config::ConfigManager;
use hundaf_health_check::HealthCheckManager;
use hundaf_load_balancer::{LoadBalancer, LoadBalancerRegistry};
use hundaf_logging::LogBuffer;
use hundaf_metrics::MetricsRegistry;
use hundaf_proxy::ProxyClient;
use hundaf_rate_limit::RateLimiter;
use hundaf_routing::RadixRouter;
use parking_lot::RwLock;
use std::sync::Arc;
use tracing::info;

#[derive(Clone)]
pub struct GatewayState {
    pub config_manager: Arc<ConfigManager>,
    pub router: Arc<RwLock<RadixRouter>>,
    pub load_balancers: Arc<LoadBalancerRegistry>,
    pub health_check_manager: Arc<HealthCheckManager>,
    pub circuit_breakers: Arc<CircuitBreakerRegistry>,
    pub rate_limiter: Arc<RateLimiter>,
    pub proxy_client: Arc<ProxyClient>,
    pub cache: Arc<ResponseCache>,
    pub metrics: Arc<MetricsRegistry>,
    pub log_buffer: Arc<LogBuffer>,
}

impl GatewayState {
    pub async fn new(config: GatewayConfig) -> Self {
        let config_manager = Arc::new(ConfigManager::new(config.clone()).unwrap());
        let router = Arc::new(RwLock::new(RadixRouter::new(config.routes.clone())));
        let load_balancers = Arc::new(LoadBalancerRegistry::new());

        for service in &config.services {
            let lb = Arc::new(LoadBalancer::new(
                service.id.clone(),
                service.load_balancer.clone(),
                service.targets.clone(),
            ));
            load_balancers.register(&service.id, lb);
        }

        let health_check_manager = Arc::new(HealthCheckManager::new(load_balancers.clone()));
        health_check_manager.start_health_checks(&config.services).await;

        let circuit_breakers = Arc::new(CircuitBreakerRegistry::new());
        let rate_limiter = Arc::new(RateLimiter::new());
        let proxy_client = Arc::new(ProxyClient::new());
        let cache = Arc::new(ResponseCache::new(10000));
        let metrics = Arc::new(MetricsRegistry::new());
        let log_buffer = Arc::new(LogBuffer::new(5000));

        Self {
            config_manager,
            router,
            load_balancers,
            health_check_manager,
            circuit_breakers,
            rate_limiter,
            proxy_client,
            cache,
            metrics,
            log_buffer,
        }
    }

    pub async fn reload(&self, new_config: GatewayConfig) -> hundaf_common::Result<()> {
        info!("Applying new configuration atomic swap...");
        self.config_manager.update_config(new_config.clone())?;

        // Rebuild router
        *self.router.write() = RadixRouter::new(new_config.routes.clone());

        // Update load balancers
        for service in &new_config.services {
            let lb = Arc::new(LoadBalancer::new(
                service.id.clone(),
                service.load_balancer.clone(),
                service.targets.clone(),
            ));
            self.load_balancers.register(&service.id, lb);
        }

        // Restart health checks with new targets
        self.health_check_manager
            .start_health_checks(&new_config.services)
            .await;

        info!("Configuration atomic hot-reload complete!");
        Ok(())
    }
}
