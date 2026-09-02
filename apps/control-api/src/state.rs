use chrono::{DateTime, Utc};
use hundaf_common::{AccessLogEntry, AuditEntry, GatewayConfig, TelemetrySnapshot};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::broadcast;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigVersion {
    pub version: u32,
    pub timestamp: DateTime<Utc>,
    pub author: String,
    pub message: String,
    pub config: GatewayConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyRecord {
    pub id: String,
    pub name: String,
    pub description: String,
    pub key_prefix: String,
    pub key_hash: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub enabled: bool,
}

pub struct ControlState {
    pub config: RwLock<GatewayConfig>,
    pub versions: RwLock<Vec<ConfigVersion>>,
    pub audit_logs: RwLock<VecDeque<AuditEntry>>,
    pub api_keys: RwLock<Vec<ApiKeyRecord>>,
    pub gateway_url: String,
    pub event_tx: broadcast::Sender<String>,
}

impl ControlState {
    pub fn new(initial_config: GatewayConfig, gateway_url: String) -> Self {
        let (event_tx, _) = broadcast::channel(100);

        let initial_version = ConfigVersion {
            version: 1,
            timestamp: Utc::now(),
            author: "System (Bootstrap)".to_string(),
            message: "Initial bootstrap configuration".to_string(),
            config: initial_config.clone(),
        };

        Self {
            config: RwLock::new(initial_config),
            versions: RwLock::new(vec![initial_version]),
            audit_logs: RwLock::new(VecDeque::with_capacity(1000)),
            api_keys: RwLock::new(vec![
                ApiKeyRecord {
                    id: "key-demo-1".to_string(),
                    name: "Mobile App Production".to_string(),
                    description: "Hundaf Mobile Client key".to_string(),
                    key_prefix: "hdf_live_".to_string(),
                    key_hash: "5e884898da28047151d0e56f8dc6292773603d0d6aabbdd62a11ef721d1542d8".to_string(),
                    created_at: Utc::now(),
                    expires_at: None,
                    enabled: true,
                }
            ]),
            gateway_url,
            event_tx,
        }
    }

    pub fn record_audit(
        &self,
        author: &str,
        action: &str,
        resource_type: &str,
        resource_id: &str,
        details: &str,
    ) {
        let entry = AuditEntry {
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now(),
            user_email: author.to_string(),
            organization_id: "org_hundaf_primary".to_string(),
            action: action.to_string(),
            resource_type: resource_type.to_string(),
            resource_id: resource_id.to_string(),
            details: details.to_string(),
            ip_address: "127.0.0.1".to_string(),
        };

        let mut logs = self.audit_logs.write();
        if logs.len() >= 1000 {
            logs.pop_front();
        }
        logs.push_back(entry);
    }
}
