use http::HeaderMap;
use hundaf_common::{constants::*, HeaderTransformConfig};

pub fn transform_request_headers(
    headers: &mut HeaderMap,
    request_id: &str,
    client_ip: &str,
    host: Option<&str>,
    transforms: &Option<HeaderTransformConfig>,
) {
    // Standard edge headers
    if let Ok(v) = request_id.parse() {
        headers.insert(HEADER_REQUEST_ID, v);
    }
    if let Ok(v) = GATEWAY_NAME.parse() {
        headers.insert(HEADER_HUNDAF_EDGE, v);
    }
    if let Ok(v) = client_ip.parse() {
        headers.insert("x-forwarded-for", v);
    }
    if let Some(h) = host {
        if let Ok(v) = h.parse() {
            headers.insert("x-forwarded-host", v);
        }
    }
    if let Ok(v) = "http".parse() {
        headers.insert("x-forwarded-proto", v);
    }

    if let Some(config) = transforms {
        // Removals
        for key in &config.remove {
            headers.remove(key);
        }

        // Additions (if not present)
        for (k, v) in &config.add {
            if !headers.contains_key(k) {
                if let Ok(val) = v.parse() {
                    if let Ok(key) = http::header::HeaderName::from_bytes(k.as_bytes()) {
                        headers.insert(key, val);
                    }
                }
            }
        }

        // Sets (overwrites)
        for (k, v) in &config.set {
            if let Ok(val) = v.parse() {
                if let Ok(key) = http::header::HeaderName::from_bytes(k.as_bytes()) {
                    headers.insert(key, val);
                }
            }
        }
    }
}
