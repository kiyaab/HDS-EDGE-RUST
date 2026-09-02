use http::{HeaderMap, HeaderValue, Method, Response, StatusCode};
use hundaf_common::CorsConfig;

pub fn is_cors_preflight(method: &Method, headers: &HeaderMap) -> bool {
    method == Method::OPTIONS && headers.contains_key("access-control-request-method")
}

pub fn make_cors_preflight_response<B: Default>(
    req_headers: &HeaderMap,
    config: &Option<CorsConfig>,
) -> Response<B> {
    let mut response = Response::builder()
        .status(StatusCode::NO_CONTENT)
        .body(B::default())
        .unwrap();

    apply_cors_headers(response.headers_mut(), req_headers, config);
    response
}

pub fn apply_cors_headers(
    res_headers: &mut HeaderMap,
    req_headers: &HeaderMap,
    config: &Option<CorsConfig>,
) {
    let config = match config {
        Some(c) if c.enabled => c,
        _ => return,
    };

    let origin = req_headers
        .get("origin")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("*");

    let is_allowed = config.allow_origins.iter().any(|o| o == "*" || o == origin);

    if is_allowed {
        if let Ok(v) = HeaderValue::from_str(if config.allow_origins.contains(&"*".to_string()) {
            "*"
        } else {
            origin
        }) {
            res_headers.insert("access-control-allow-origin", v);
        }

        let methods_str = config.allow_methods.join(", ");
        if let Ok(v) = HeaderValue::from_str(&methods_str) {
            res_headers.insert("access-control-allow-methods", v);
        }

        let headers_str = config.allow_headers.join(", ");
        if let Ok(v) = HeaderValue::from_str(&headers_str) {
            res_headers.insert("access-control-allow-headers", v);
        }

        if config.allow_credentials {
            res_headers.insert(
                "access-control-allow-credentials",
                HeaderValue::from_static("true"),
            );
        }

        let max_age_str = config.max_age_secs.to_string();
        if let Ok(v) = HeaderValue::from_str(&max_age_str) {
            res_headers.insert("access-control-max-age", v);
        }
    }
}
