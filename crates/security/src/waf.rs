use hundaf_common::{GatewayError, Result, WafConfig};
use regex::Regex;
use std::sync::OnceLock;

static SQLI_REGEX: OnceLock<Regex> = OnceLock::new();
static XSS_REGEX: OnceLock<Regex> = OnceLock::new();
static TRAVERSAL_REGEX: OnceLock<Regex> = OnceLock::new();

fn get_sqli_regex() -> &'static Regex {
    SQLI_REGEX.get_or_init(|| {
        Regex::new(r"(?i)(\b(union\s+select|select\s+.*\s+from|insert\s+into|delete\s+from|drop\s+table|update\s+.*\s+set|exec(\s|\+)+(s|x)p\w+)\b|(--|#|\/\*)|('|\%27)\s*(or|and)\s*('|\%27)?\d+('|\%27)?\s*=\s*('|\%27)?\d+)").unwrap()
    })
}

fn get_xss_regex() -> &'static Regex {
    XSS_REGEX.get_or_init(|| {
        Regex::new(r"(?i)(<\s*script\b|javascript:|onerror\s*=|onload\s*=|onclick\s*=|onmouseover\s*=|document\.cookie|<img\s+[^>]*onerror\s*=|<iframe\b)").unwrap()
    })
}

fn get_traversal_regex() -> &'static Regex {
    TRAVERSAL_REGEX.get_or_init(|| {
        Regex::new(r"(?i)(\.\./|\.\.\\|%2e%2e%2f|%2e%2e\/|\.\.%2f|%2e%2e%5c|/etc/passwd|/proc/self|c:\\windows)").unwrap()
    })
}

pub fn inspect_request_waf(
    uri: &str,
    query: Option<&str>,
    body_sample: Option<&str>,
    config: &Option<WafConfig>,
) -> Result<()> {
    let config = match config {
        Some(c) if c.enabled => c,
        _ => return Ok(()),
    };

    let mut payloads = Vec::with_capacity(3);
    payloads.push(uri);
    if let Some(q) = query {
        payloads.push(q);
    }
    if let Some(b) = body_sample {
        payloads.push(b);
    }

    for payload in payloads {
        if config.block_sqli && get_sqli_regex().is_match(payload) {
            return Err(GatewayError::SecurityViolation(
                "WAF blocked SQL Injection pattern".to_string(),
            ));
        }

        if config.block_xss && get_xss_regex().is_match(payload) {
            return Err(GatewayError::SecurityViolation(
                "WAF blocked Cross-Site Scripting (XSS) pattern".to_string(),
            ));
        }

        if config.block_path_traversal && get_traversal_regex().is_match(payload) {
            return Err(GatewayError::SecurityViolation(
                "WAF blocked Path Traversal attempt".to_string(),
            ));
        }

        for custom in &config.custom_patterns {
            if let Ok(re) = Regex::new(custom) {
                if re.is_match(payload) {
                    return Err(GatewayError::SecurityViolation(
                        "WAF blocked custom security rule".to_string(),
                    ));
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_waf_sqli_and_xss() {
        let config = Some(WafConfig::default());

        assert!(inspect_request_waf("/api/users?id=1' OR '1'='1", Some("id=1' OR '1'='1"), None, &config).is_err());
        assert!(inspect_request_waf("/api/comment", None, Some("<script>alert(1)</script>"), &config).is_err());
        assert!(inspect_request_waf("/api/files?path=../../etc/passwd", Some("path=../../etc/passwd"), None, &config).is_err());
        assert!(inspect_request_waf("/api/students/123", None, Some(r#"{"name": "Alice"}"#), &config).is_ok());
    }
}
