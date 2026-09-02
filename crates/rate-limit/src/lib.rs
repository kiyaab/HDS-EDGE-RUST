use chrono::{DateTime, Duration, Utc};
use dashmap::DashMap;
use hundaf_common::{GatewayError, RateLimitConfig, RateLimitStrategy, Result};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct RateLimitHeaderInfo {
    pub limit: u64,
    pub remaining: u64,
    pub reset_epoch_secs: i64,
}

struct WindowRecord {
    window_start: DateTime<Utc>,
    count: u64,
}

#[derive(Clone)]
pub struct RateLimiter {
    // Key: StrategyKey -> WindowRecord
    buckets: Arc<DashMap<String, WindowRecord>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            buckets: Arc::new(DashMap::new()),
        }
    }

    pub fn check_rate_limit(
        &self,
        key_identifier: &str,
        config: &RateLimitConfig,
    ) -> Result<RateLimitHeaderInfo> {
        if !config.enabled || config.max_requests == 0 {
            return Ok(RateLimitHeaderInfo {
                limit: config.max_requests,
                remaining: config.max_requests,
                reset_epoch_secs: Utc::now().timestamp() + config.window_secs as i64,
            });
        }

        let now = Utc::now();
        let window_duration = Duration::seconds(config.window_secs as i64);

        let mut entry = self.buckets.entry(key_identifier.to_string()).or_insert(WindowRecord {
            window_start: now,
            count: 0,
        });

        if now - entry.window_start >= window_duration {
            entry.window_start = now;
            entry.count = 0;
        }

        let reset_epoch = (entry.window_start + window_duration).timestamp();

        if entry.count >= config.max_requests {
            return Err(GatewayError::RateLimitExceeded);
        }

        entry.count += 1;
        let remaining = config.max_requests.saturating_sub(entry.count);

        Ok(RateLimitHeaderInfo {
            limit: config.max_requests,
            remaining,
            reset_epoch_secs: reset_epoch,
        })
    }

    pub fn build_key(
        strategy: &Option<RateLimitStrategy>,
        route_id: &str,
        client_ip: Option<&str>,
        api_key: Option<&str>,
        user_id: Option<&str>,
    ) -> String {
        match strategy {
            Some(RateLimitStrategy::Ip) => {
                format!("ip:{}:{}", route_id, client_ip.unwrap_or("unknown"))
            }
            Some(RateLimitStrategy::ApiKey) => {
                format!("key:{}:{}", route_id, api_key.unwrap_or("anonymous"))
            }
            Some(RateLimitStrategy::User) => {
                format!("user:{}:{}", route_id, user_id.unwrap_or("anonymous"))
            }
            Some(RateLimitStrategy::Route) => {
                format!("route:{}", route_id)
            }
            Some(RateLimitStrategy::Global) | None => {
                format!("global:{}:{}", route_id, client_ip.unwrap_or("unknown"))
            }
        }
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter_exceeded() {
        let limiter = RateLimiter::new();
        let config = RateLimitConfig {
            enabled: true,
            strategy: Some(RateLimitStrategy::Ip),
            max_requests: 2,
            window_secs: 60,
        };

        let key = "ip:route_1:192.168.1.100";
        assert!(limiter.check_rate_limit(key, &config).is_ok());
        assert!(limiter.check_rate_limit(key, &config).is_ok());
        assert!(matches!(
            limiter.check_rate_limit(key, &config),
            Err(GatewayError::RateLimitExceeded)
        ));
    }
}
