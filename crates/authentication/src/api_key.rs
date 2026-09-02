use http::HeaderMap;
use hundaf_common::{ApiKeyConfig, GatewayError, Result};
use sha2::{Digest, Sha256};

pub fn validate_api_key(headers: &HeaderMap, config: &Option<ApiKeyConfig>) -> Result<Option<String>> {
    let config = match config {
        Some(c) if c.enabled => c,
        _ => return Ok(None),
    };

    let key_value = headers
        .get(&config.header_name)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            GatewayError::Unauthorized(format!(
                "Missing required API key header '{}'",
                config.header_name
            ))
        })?;

    if config.keys.is_empty() {
        return Ok(Some(key_value.to_string()));
    }

    // Hash incoming key to compare with configured keys (supporting both plain or sha256)
    let mut hasher = Sha256::new();
    hasher.update(key_value.as_bytes());
    let hashed = format!("{:x}", hasher.finalize());

    let is_valid = config.keys.iter().any(|k| k == key_value || k == &hashed);

    if !is_valid {
        return Err(GatewayError::Unauthorized("Invalid API key provided".to_string()));
    }

    Ok(Some(key_value.to_string()))
}
