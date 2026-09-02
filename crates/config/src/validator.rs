use hundaf_common::{GatewayConfig, GatewayError, Result};
use std::collections::HashSet;
use url::Url;

pub fn validate_config(config: &GatewayConfig) -> Result<()> {
    let mut service_ids = HashSet::new();

    for service in &config.services {
        if service.id.trim().is_empty() {
            return Err(GatewayError::InvalidConfig("Service id cannot be empty".to_string()));
        }

        if !service_ids.insert(service.id.clone()) {
            return Err(GatewayError::InvalidConfig(format!(
                "Duplicate service id detected: '{}'",
                service.id
            )));
        }

        if service.targets.is_empty() {
            return Err(GatewayError::InvalidConfig(format!(
                "Service '{}' must have at least one target upstream",
                service.id
            )));
        }

        for target in &service.targets {
            let parsed_url = Url::parse(&target.url).map_err(|e| {
                GatewayError::InvalidConfig(format!(
                    "Invalid upstream target URL '{}' in service '{}': {}",
                    target.url, service.id, e
                ))
            })?;

            if parsed_url.scheme() != "http" && parsed_url.scheme() != "https" {
                return Err(GatewayError::InvalidConfig(format!(
                    "Invalid URL scheme '{}' in upstream target '{}' (must be http or https)",
                    parsed_url.scheme(),
                    target.url
                )));
            }
        }
    }

    let mut route_ids = HashSet::new();

    for route in &config.routes {
        if route.id.trim().is_empty() {
            return Err(GatewayError::InvalidConfig("Route id cannot be empty".to_string()));
        }

        if !route_ids.insert(route.id.clone()) {
            return Err(GatewayError::InvalidConfig(format!(
                "Duplicate route id detected: '{}'",
                route.id
            )));
        }

        if !route.path.starts_with('/') {
            return Err(GatewayError::InvalidConfig(format!(
                "Route path '{}' in route '{}' must start with '/'",
                route.path, route.id
            )));
        }

        if !service_ids.contains(&route.service_id) {
            return Err(GatewayError::InvalidConfig(format!(
                "Route '{}' references unknown service_id '{}'",
                route.id, route.service_id
            )));
        }

        if let Some(rewrite) = &route.rewrite {
            regex::Regex::new(&rewrite.pattern).map_err(|e| {
                GatewayError::InvalidConfig(format!(
                    "Invalid regex pattern in path rewrite for route '{}': {}",
                    route.id, e
                ))
            })?;
        }
    }

    Ok(())
}
