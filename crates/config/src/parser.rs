use hundaf_common::{GatewayConfig, GatewayError, Result};

pub fn parse_config_str(content: &str) -> Result<GatewayConfig> {
    // Try YAML first (YAML is a superset of JSON)
    serde_yaml::from_str::<GatewayConfig>(content)
        .map_err(|e| GatewayError::InvalidConfig(format!("Failed to parse configuration: {}", e)))
}

pub fn serialize_config_yaml(config: &GatewayConfig) -> Result<String> {
    serde_yaml::to_string(config)
        .map_err(|e| GatewayError::InvalidConfig(format!("Failed to serialize configuration: {}", e)))
}

pub fn serialize_config_json(config: &GatewayConfig) -> Result<String> {
    serde_json::to_string_pretty(config)
        .map_err(|e| GatewayError::InvalidConfig(format!("Failed to serialize configuration to JSON: {}", e)))
}
