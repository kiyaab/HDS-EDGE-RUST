use chrono::Utc;
use hundaf_common::AccessLogEntry;
use parking_lot::RwLock;
use std::collections::VecDeque;
use std::sync::Arc;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

pub struct LogBuffer {
    capacity: usize,
    entries: RwLock<VecDeque<AccessLogEntry>>,
}

impl LogBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: RwLock::new(VecDeque::with_capacity(capacity)),
        }
    }

    pub fn push(&self, entry: AccessLogEntry) {
        // Output structured JSON log to stdout
        if let Ok(json) = serde_json::to_string(&entry) {
            info!(target: "hundaf_access_log", "{}", json);
        }

        let mut entries = self.entries.write();
        if entries.len() >= self.capacity {
            entries.pop_front();
        }
        entries.push_back(entry);
    }

    pub fn query(
        &self,
        service_id: Option<&str>,
        min_status: Option<u16>,
        max_status: Option<u16>,
        search: Option<&str>,
        limit: usize,
    ) -> Vec<AccessLogEntry> {
        let entries = self.entries.read();
        entries
            .iter()
            .rev()
            .filter(|e| {
                if let Some(s) = service_id {
                    if e.service_id.as_deref() != Some(s) {
                        return false;
                    }
                }
                if let Some(min_s) = min_status {
                    if e.status < min_s {
                        return false;
                    }
                }
                if let Some(max_s) = max_status {
                    if e.status > max_s {
                        return false;
                    }
                }
                if let Some(query) = search {
                    let q = query.to_lowercase();
                    if !e.uri.to_lowercase().contains(&q)
                        && !e.request_id.to_lowercase().contains(&q)
                        && !e.method.to_lowercase().contains(&q)
                        && e.error.as_ref().map(|err| !err.to_lowercase().contains(&q)).unwrap_or(true)
                    {
                        return false;
                    }
                }
                true
            })
            .take(limit.min(1000))
            .cloned()
            .collect()
    }
}

pub fn init_logging() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,hundaf=debug"));

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().json())
        .try_init();
}
