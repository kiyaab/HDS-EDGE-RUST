use crate::parser::parse_config_str;
use crate::validator::validate_config;
use arc_swap::ArcSwap;
use hundaf_common::{GatewayConfig, GatewayError, Result};
use std::path::Path;
use std::sync::Arc;
use tokio::fs;
use tracing::info;

#[derive(Clone)]
pub struct ConfigManager {
    current_config: Arc<ArcSwap<GatewayConfig>>,
}

impl ConfigManager {
    pub fn new(initial_config: GatewayConfig) -> Result<Self> {
        validate_config(&initial_config)?;
        Ok(Self {
            current_config: Arc::new(ArcSwap::from_pointee(initial_config)),
        })
    }

    pub async fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let content = fs::read_to_string(path)
            .await
            .map_err(|e| GatewayError::InvalidConfig(format!("Failed to read config file: {}", e)))?;
        let config = parse_config_str(&content)?;
        Self::new(config)
    }

    pub fn get_config(&self) -> Arc<GatewayConfig> {
        self.current_config.load_full()
    }

    pub fn update_config(&self, new_config: GatewayConfig) -> Result<()> {
        validate_config(&new_config)?;
        info!("Hot reloading gateway configuration version {}", new_config.version);
        self.current_config.store(Arc::new(new_config));
        Ok(())
    }

    pub fn update_from_str(&self, raw_config: &str) -> Result<()> {
        let config = parse_config_str(raw_config)?;
        self.update_config(config)
    }
}
