use hundaf_common::{GatewayError, Result};
use std::net::{IpAddr, ToSocketAddrs};
use url::Url;

pub fn validate_ssrf_safe_url(raw_url: &str, enforce_ssrf: bool) -> Result<()> {
    if !enforce_ssrf {
        return Ok(());
    }

    let parsed = Url::parse(raw_url).map_err(|e| {
        GatewayError::SsrfBlocked(format!("Invalid upstream URL: {}", e))
    })?;

    let host_str = match parsed.host_str() {
        Some(h) => h,
        None => return Err(GatewayError::SsrfBlocked("URL has no host".to_string())),
    };

    // If host is explicitly localhost or metadata IPs
    if host_str.eq_ignore_ascii_case("localhost")
        || host_str == "169.254.169.254"
        || host_str == "metadata.google.internal"
    {
        return Err(GatewayError::SsrfBlocked(format!(
            "Target host '{}' is blacklisted (SSRF protection)",
            host_str
        )));
    }

    // Resolve IP if possible
    let port = parsed.port_or_known_default().unwrap_or(80);
    let socket_addr_query = format!("{}:{}", host_str, port);

    if let Ok(mut addrs) = socket_addr_query.to_socket_addrs() {
        if let Some(addr) = addrs.next() {
            if is_private_or_reserved_ip(addr.ip()) {
                return Err(GatewayError::SsrfBlocked(format!(
                    "Resolved IP '{}' for host '{}' belongs to a restricted/private network",
                    addr.ip(),
                    host_str
                )));
            }
        }
    }

    Ok(())
}

fn is_private_or_reserved_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => {
            ipv4.is_loopback()
                || ipv4.is_private()
                || ipv4.is_link_local()
                || ipv4.is_broadcast()
                || ipv4.is_documentation()
                || ipv4.is_unspecified()
                // AWS / Cloud metadata endpoint: 169.254.169.254
                || (ipv4.octets()[0] == 169 && ipv4.octets()[1] == 254)
        }
        IpAddr::V6(ipv6) => ipv6.is_loopback() || ipv6.is_unspecified(),
    }
}
