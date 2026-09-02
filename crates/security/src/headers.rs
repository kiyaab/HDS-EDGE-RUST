use http::HeaderMap;
use hundaf_common::SecurityHeadersConfig;

pub fn apply_security_headers(headers: &mut HeaderMap, config: &Option<SecurityHeadersConfig>) {
    let config = match config {
        Some(c) if c.enabled => c,
        _ => return,
    };

    if let Ok(v) = config.content_type_options.parse() {
        headers.insert("x-content-type-options", v);
    }

    if let Ok(v) = config.frame_options.parse() {
        headers.insert("x-frame-options", v);
    }

    if let Ok(v) = config.referrer_policy.parse() {
        headers.insert("referrer-policy", v);
    }

    if let Some(csp) = &config.content_security_policy {
        if let Ok(v) = csp.parse() {
            headers.insert("content-security-policy", v);
        }
    }

    if let Some(hsts) = &config.strict_transport_security {
        if let Ok(v) = hsts.parse() {
            headers.insert("strict-transport-security", v);
        }
    }
}
