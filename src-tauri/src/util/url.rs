use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::Url;

fn is_disallowed_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    // 0.0.0.0/8 unspecified
    if octets[0] == 0 {
        return true;
    }
    if octets[0] == 127 {
        return true;
    }
    if octets[0] == 10 {
        return true;
    }
    if octets[0] == 172 && (16..=31).contains(&octets[1]) {
        return true;
    }
    if octets[0] == 192 && octets[1] == 168 {
        return true;
    }
    // 100.64.0.0/10 CGNAT
    if octets[0] == 100 && (64..=127).contains(&octets[1]) {
        return true;
    }
    // 169.254.0.0/16 link-local & cloud metadata
    if octets[0] == 169 && octets[1] == 254 {
        return true;
    }
    // 224.0.0.0/4 multicast
    if (224..=239).contains(&octets[0]) {
        return true;
    }
    if ip == Ipv4Addr::BROADCAST {
        return true;
    }

    false
}

fn is_disallowed_ipv6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() {
        return true;
    }
    if ip.is_unspecified() {
        return true;
    }
    // fe80::/10 link-local
    let first_segment = ip.segments()[0];
    if (first_segment & 0xffc0) == 0xfe80 {
        return true;
    }
    // fc00::/7 unique local
    if (first_segment & 0xfe00) == 0xfc00 {
        return true;
    }
    // ff00::/8 multicast
    if (first_segment & 0xff00) == 0xff00 {
        return true;
    }
    if let Some(ipv4) = ip.to_ipv4() {
        if is_disallowed_ipv4(ipv4) {
            return true;
        }
    }

    false
}

// public HTTPS only — blocks localhost, private IPs, and metadata endpoints
pub fn validate_packs_url(url_str: &str) -> bool {
    let parsed = match Url::parse(url_str) {
        Ok(u) => u,
        Err(_) => return false,
    };

    if parsed.scheme() != "https" {
        return false;
    }

    match parsed.host() {
        Some(url::Host::Ipv4(ip)) => {
            if is_disallowed_ipv4(ip) {
                return false;
            }
        }
        Some(url::Host::Ipv6(ip)) => {
            if is_disallowed_ipv6(ip) {
                return false;
            }
        }
        Some(url::Host::Domain(domain)) => {
            let d = domain.to_lowercase();
            if d == "localhost" || d.ends_with(".localhost") {
                return false;
            }
            let unbracketed = d.trim_start_matches('[').trim_end_matches(']');
            if let Ok(ip) = unbracketed.parse::<IpAddr>() {
                match ip {
                    IpAddr::V4(v4) => {
                        if is_disallowed_ipv4(v4) {
                            return false;
                        }
                    }
                    IpAddr::V6(v6) => {
                        if is_disallowed_ipv6(v6) {
                            return false;
                        }
                    }
                }
            }
        }
        None => return false,
    }

    true
}

pub fn normalize_avatar_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let normalized = if trimmed.starts_with("//") {
        format!("https:{}", trimmed)
    } else {
        trimmed.to_string()
    };
    if normalized.starts_with("https://") || normalized.starts_with("http://") {
        normalized
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_packs_url_blocking_http_and_private_networks() {
        assert!(validate_packs_url("https://gitea.panver.cloud/"));
        assert!(validate_packs_url("https://172.15.0.1/packs"));
        assert!(validate_packs_url("https://172.32.0.1/packs"));

        assert!(!validate_packs_url("http://gitea.panver.cloud/"));
        assert!(!validate_packs_url("https://localhost/packs"));
        assert!(!validate_packs_url("https://127.0.0.1/packs"));
        assert!(!validate_packs_url("https://[::1]/packs"));
        assert!(!validate_packs_url("https://192.168.1.50/packs"));
        assert!(!validate_packs_url("https://10.0.0.1/packs"));
        assert!(!validate_packs_url("https://172.16.0.1/packs"));
        assert!(!validate_packs_url("https://172.31.255.255/packs"));
        assert!(!validate_packs_url("not-a-url"));

        assert!(!validate_packs_url("https://0.0.0.0/packs"));
        assert!(!validate_packs_url("https://0.0.0.0:8443/packs"));

        assert!(!validate_packs_url(
            "https://169.254.169.254/latest/meta-data"
        ));
        assert!(!validate_packs_url("https://169.254.0.1/packs"));

        assert!(!validate_packs_url("https://[fe80::1]/packs"));
        assert!(!validate_packs_url(
            "https://[fe80::200:5aee:feaa:20a2]/packs"
        ));
        assert!(!validate_packs_url("https://[::]/packs"));
        assert!(!validate_packs_url("https://100.64.0.1/packs"));
        assert!(!validate_packs_url("https://224.0.0.1/packs"));
        assert!(!validate_packs_url("https://[ff02::1]/packs"));
    }

    #[test]
    fn normalizes_avatar_urls() {
        assert_eq!(
            normalize_avatar_url(" //cdn.example.com/a.png "),
            "https://cdn.example.com/a.png"
        );
        assert_eq!(
            normalize_avatar_url("https://cdn.example.com/a.png"),
            "https://cdn.example.com/a.png"
        );
        assert_eq!(normalize_avatar_url("javascript:alert(1)"), "");
        assert_eq!(normalize_avatar_url("   "), "");
    }
}
