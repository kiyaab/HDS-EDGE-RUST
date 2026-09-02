use chrono::{DateTime, Duration, Utc};
use hundaf_common::{CircuitBreakerConfig, GatewayError, Result};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Closed,
    Open,
    HalfOpen,
}

struct BreakerInternal {
    state: State,
    failure_count: u32,
    success_count: u32,
    total_count: u32,
    last_state_change: DateTime<Utc>,
    half_open_probes_active: u32,
}

pub struct CircuitBreaker {
    service_id: String,
    config: CircuitBreakerConfig,
    internal: RwLock<BreakerInternal>,
}

impl CircuitBreaker {
    pub fn new(service_id: String, config: CircuitBreakerConfig) -> Self {
        Self {
            service_id,
            config,
            internal: RwLock::new(BreakerInternal {
                state: State::Closed,
                failure_count: 0,
                success_count: 0,
                total_count: 0,
                last_state_change: Utc::now(),
                half_open_probes_active: 0,
            }),
        }
    }

    pub fn acquire_permission(&self) -> Result<()> {
        if !self.config.enabled {
            return Ok(());
        }

        let mut internal = self.internal.write();

        match internal.state {
            State::Closed => Ok(()),
            State::Open => {
                let elapsed = Utc::now() - internal.last_state_change;
                if elapsed >= Duration::seconds(self.config.recovery_timeout_secs as i64) {
                    info!(
                        "Circuit breaker for service {} transitioning from OPEN to HALF-OPEN",
                        self.service_id
                    );
                    internal.state = State::HalfOpen;
                    internal.last_state_change = Utc::now();
                    internal.failure_count = 0;
                    internal.success_count = 0;
                    internal.total_count = 0;
                    internal.half_open_probes_active = 1;
                    Ok(())
                } else {
                    Err(GatewayError::CircuitBreakerOpen(self.service_id.clone()))
                }
            }
            State::HalfOpen => {
                if internal.half_open_probes_active < self.config.half_open_probes {
                    internal.half_open_probes_active += 1;
                    Ok(())
                } else {
                    Err(GatewayError::CircuitBreakerOpen(self.service_id.clone()))
                }
            }
        }
    }

    pub fn record_result(&self, is_success: bool) {
        if !self.config.enabled {
            return;
        }

        let mut internal = self.internal.write();

        if is_success {
            internal.success_count += 1;
        } else {
            internal.failure_count += 1;
        }
        internal.total_count += 1;

        match internal.state {
            State::Closed => {
                if internal.total_count >= self.config.min_samples {
                    let failure_rate = internal.failure_count as f64 / internal.total_count as f64;
                    if failure_rate >= self.config.failure_rate_threshold {
                        warn!(
                            "Circuit breaker TRIPPED to OPEN for service {}: failure rate {:.2}%",
                            self.service_id,
                            failure_rate * 100.0
                        );
                        internal.state = State::Open;
                        internal.last_state_change = Utc::now();
                    } else if internal.total_count >= self.config.min_samples * 2 {
                        // Reset sliding window
                        internal.total_count = 0;
                        internal.failure_count = 0;
                        internal.success_count = 0;
                    }
                }
            }
            State::HalfOpen => {
                if !is_success {
                    warn!(
                        "Probe failed! Circuit breaker transitioning back to OPEN for service {}",
                        self.service_id
                    );
                    internal.state = State::Open;
                    internal.last_state_change = Utc::now();
                } else if internal.success_count >= self.config.half_open_probes {
                    info!(
                        "Probes succeeded! Circuit breaker RESET to CLOSED for service {}",
                        self.service_id
                    );
                    internal.state = State::Closed;
                    internal.last_state_change = Utc::now();
                    internal.total_count = 0;
                    internal.failure_count = 0;
                    internal.success_count = 0;
                }
            }
            State::Open => {}
        }
    }

    pub fn state(&self) -> State {
        self.internal.read().state
    }
}

pub struct CircuitBreakerRegistry {
    breakers: RwLock<HashMap<String, Arc<CircuitBreaker>>>,
}

impl CircuitBreakerRegistry {
    pub fn new() -> Self {
        Self {
            breakers: RwLock::new(HashMap::new()),
        }
    }

    pub fn get_or_create(
        &self,
        service_id: &str,
        config: Option<&CircuitBreakerConfig>,
    ) -> Arc<CircuitBreaker> {
        let mut breakers = self.breakers.write();
        breakers
            .entry(service_id.to_string())
            .or_insert_with(|| {
                Arc::new(CircuitBreaker::new(
                    service_id.to_string(),
                    config.cloned().unwrap_or_default(),
                ))
            })
            .clone()
    }
}

impl Default for CircuitBreakerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_circuit_breaker_trips() {
        let config = CircuitBreakerConfig {
            enabled: true,
            failure_rate_threshold: 0.5,
            min_samples: 4,
            recovery_timeout_secs: 2,
            half_open_probes: 2,
        };

        let cb = CircuitBreaker::new("auth-service".to_string(), config);

        assert!(cb.acquire_permission().is_ok());
        cb.record_result(false);
        cb.record_result(false);
        cb.record_result(false);
        cb.record_result(true);

        // 3 failures out of 4 = 75% > 50% -> OPEN
        assert_eq!(cb.state(), State::Open);
        assert!(cb.acquire_permission().is_err());
    }
}
