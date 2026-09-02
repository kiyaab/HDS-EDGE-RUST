use hundaf_common::RouteConfig;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct RouteMatchResult {
    pub route: RouteConfig,
    pub path_params: HashMap<String, String>,
    pub rewritten_path: String,
}

pub fn matches_method(route: &RouteConfig, method: &str) -> bool {
    if route.methods.is_empty() {
        return true;
    }
    route.methods.iter().any(|m| m.eq_ignore_ascii_case(method))
}

pub fn matches_host(route: &RouteConfig, host: Option<&str>) -> bool {
    if route.hosts.is_empty() {
        return true;
    }
    let host = match host {
        Some(h) => h.split(':').next().unwrap_or(h),
        None => return false,
    };
    route.hosts.iter().any(|h| h.eq_ignore_ascii_case(host) || h == "*")
}
