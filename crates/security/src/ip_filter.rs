use hundaf_common::{GatewayError, IpFilterConfig, Result};
use ipnet::IpNet;
use std::net::IpAddr;
use std::str::FromStr;

pub fn check_ip_access(client_ip_str: &str, config: &Option<IpFilterConfig>) -> Result<()> {
    let config = match config {
        Some(c) if c.enabled => c,
        _ => return Ok(()),
    };

    let client_ip = match IpAddr::from_str(client_ip_str) {
        Ok(ip) => ip,
        Err(_) => return Ok(()), // Non-parsable (e.g. mock/socket path)
    };

    // Check block list first
    for block_cidr in &config.block_list {
        if matches_cidr(client_ip, block_cidr) {
            return Err(GatewayError::Forbidden(format!(
                "Client IP {} is blocked by security policy",
                client_ip_str
            )));
        }
    }

    // If allow list is configured and not empty, client IP must be in it
    if !config.allow_list.is_empty() {
        let allowed = config
            .allow_list
            .iter()
            .any(|allow_cidr| matches_cidr(client_ip, allow_cidr));
        if !allowed {
            return Err(GatewayError::Forbidden(format!(
                "Client IP {} is not in the allowed IP list",
                client_ip_str
            )));
        }
    }

    Ok(())
}

fn matches_cidr(ip: IpAddr, cidr_or_ip: &str) -> bool {
    if let Ok(net) = IpNet::from_str(cidr_or_ip) {
        net.contains(&ip)
    } else if let Ok(exact_ip) = IpAddr::from_str(cidr_or_ip) {
        exact_ip == ip
    } else {
        false
    }
}
