use crate::matcher::{matches_host, matches_method, RouteMatchResult};
use crate::rewrite::rewrite_path;
use hundaf_common::RouteConfig;
use std::collections::HashMap;

pub struct RadixRouter {
    routes: Vec<RouteConfig>,
}

impl RadixRouter {
    pub fn new(mut routes: Vec<RouteConfig>) -> Self {
        // Filter enabled routes and sort by priority descending
        routes.retain(|r| r.enabled);
        routes.sort_by(|a, b| b.priority.cmp(&a.priority));
        Self { routes }
    }

    pub fn match_route(
        &self,
        method: &str,
        path: &str,
        host: Option<&str>,
    ) -> Option<RouteMatchResult> {
        for route in &self.routes {
            if !matches_method(route, method) {
                continue;
            }

            if !matches_host(route, host) {
                continue;
            }

            if let Some(params) = match_path_pattern(&route.path, path) {
                let rewritten = rewrite_path(path, &route.rewrite);
                return Some(RouteMatchResult {
                    route: route.clone(),
                    path_params: params,
                    rewritten_path: rewritten,
                });
            }
        }
        None
    }
}

/// Matches path patterns including wildcard `/*` and parameters `/:id`
fn match_path_pattern(pattern: &str, path: &str) -> Option<HashMap<String, String>> {
    // Exact match
    if pattern == path || pattern == "/*" {
        return Some(HashMap::new());
    }

    // Prefix wildcard match e.g. /api/students/*
    if let Some(prefix) = pattern.strip_suffix("/*") {
        if path == prefix || path.starts_with(&format!("{}/", prefix)) {
            return Some(HashMap::new());
        }
    } else if let Some(prefix) = pattern.strip_suffix('*') {
        if path.starts_with(prefix) {
            return Some(HashMap::new());
        }
    }

    // Parameterized matching e.g. /api/users/:id/profile
    let pattern_segments: Vec<&str> = pattern.trim_matches('/').split('/').collect();
    let path_segments: Vec<&str> = path.trim_matches('/').split('/').collect();

    if pattern_segments.len() != path_segments.len() {
        return None;
    }

    let mut params = HashMap::new();
    for (pat, actual) in pattern_segments.iter().zip(path_segments.iter()) {
        if pat.starts_with(':') {
            let param_name = &pat[1..];
            params.insert(param_name.to_string(), actual.to_string());
        } else if pat != actual && *pat != "*" {
            return None;
        }
    }

    Some(params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hundaf_common::RouteConfig;

    #[test]
    fn test_router_priority_and_matching() {
        let route1 = RouteConfig {
            id: "wildcard".to_string(),
            name: "Wildcard".to_string(),
            path: "/api/*".to_string(),
            methods: vec!["GET".to_string()],
            service_id: "service-low".to_string(),
            priority: 10,
            hosts: vec![],
            rewrite: None,
            headers: None,
            rate_limit: None,
            cors: None,
            jwt: None,
            api_key: None,
            security: None,
            cache: None,
            enabled: true,
            websocket: false,
        };

        let route2 = RouteConfig {
            id: "admin".to_string(),
            name: "Admin".to_string(),
            path: "/api/admin/*".to_string(),
            methods: vec!["GET".to_string()],
            service_id: "service-high".to_string(),
            priority: 100,
            hosts: vec![],
            rewrite: None,
            headers: None,
            rate_limit: None,
            cors: None,
            jwt: None,
            api_key: None,
            security: None,
            cache: None,
            enabled: true,
            websocket: false,
        };

        let router = RadixRouter::new(vec![route1, route2]);

        let matched = router.match_route("GET", "/api/admin/dashboard", None).unwrap();
        assert_eq!(matched.route.id, "admin");

        let matched2 = router.match_route("GET", "/api/users", None).unwrap();
        assert_eq!(matched2.route.id, "wildcard");
    }
}
