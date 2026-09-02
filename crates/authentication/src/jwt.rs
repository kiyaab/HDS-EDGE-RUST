use http::HeaderMap;
use hundaf_common::{GatewayError, JwtConfig, Result};
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct JwtClaims {
    pub sub: Option<String>,
    pub exp: Option<usize>,
    pub iss: Option<String>,
    pub aud: Option<String>,
    pub role: Option<String>,
    #[serde(flatten)]
    pub custom: HashMap<String, serde_json::Value>,
}

pub fn validate_jwt_token(headers: &HeaderMap, config: &Option<JwtConfig>) -> Result<Option<JwtClaims>> {
    let config = match config {
        Some(c) if c.enabled => c,
        _ => return Ok(None),
    };

    let auth_header = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| GatewayError::Unauthorized("Missing Authorization header".to_string()))?;

    if !auth_header.starts_with("Bearer ") {
        return Err(GatewayError::Unauthorized(
            "Authorization scheme must be Bearer".to_string(),
        ));
    }

    let token = &auth_header["Bearer ".len()..];

    let secret = config.secret.as_deref().unwrap_or("hundaf_default_jwt_secret_key");
    let mut validation = Validation::default();

    if let Some(issuer) = &config.issuer {
        validation.set_issuer(&[issuer]);
    }
    if let Some(audience) = &config.audience {
        validation.set_audience(&[audience]);
    }

    let token_data = decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(|e| GatewayError::Unauthorized(format!("JWT validation failed: {}", e)))?;

    // Check custom required claims if any
    for (key, expected_val) in &config.required_claims {
        let val_match = match token_data.claims.custom.get(key) {
            Some(v) => v.as_str().map(|s| s == expected_val).unwrap_or(false),
            None => false,
        };
        if !val_match {
            return Err(GatewayError::Forbidden(format!(
                "JWT missing required claim '{}' with value '{}'",
                key, expected_val
            )));
        }
    }

    Ok(Some(token_data.claims))
}
