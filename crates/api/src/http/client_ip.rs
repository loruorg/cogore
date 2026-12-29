use axum::http::HeaderMap;
use cogore_common::error::ApiError;
use std::net::{IpAddr, SocketAddr};

/// Use forwarded addresses only when the immediate peer is an explicit trusted proxy.
pub fn client_ip(
    headers: &HeaderMap,
    peer: Option<SocketAddr>,
    trusted: &[ipnet::IpNet],
) -> Result<Option<IpAddr>, ApiError> {
    let invalid = || ApiError::Validation("Invalid client IP headers.".into());
    if headers.get_all("cf-connecting-ip").iter().count() > 1 {
        return Err(invalid());
    }
    let Some(peer) = peer.map(|p| p.ip()) else {
        return Ok(None);
    };
    if !trusted.iter().any(|network| network.contains(&peer)) {
        return Ok(Some(peer));
    }
    if let Some(header) = headers.get("cf-connecting-ip") {
        return header
            .to_str()
            .ok()
            .and_then(|value| value.parse().ok())
            .map(Some)
            .ok_or_else(invalid);
    }
    if headers.get_all("x-forwarded-for").iter().count() > 1 {
        return Err(invalid());
    }
    let Some(header) = headers.get("x-forwarded-for") else {
        return Ok(Some(peer));
    };
    let header = header.to_str().map_err(|_| invalid())?;
    if header.len() > 4096 {
        return Err(invalid());
    }
    let addresses = header
        .split(',')
        .map(|part| part.trim().parse::<IpAddr>().map_err(|_| invalid()))
        .collect::<Result<Vec<_>, _>>()?;
    if addresses.is_empty() || addresses.len() > 32 {
        return Err(invalid());
    }
    for ip in addresses.iter().rev() {
        if !trusted.iter().any(|network| network.contains(ip)) {
            return Ok(Some(*ip));
        }
    }
    Ok(addresses.first().copied())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_trusted_peers_can_select_an_address() {
        let peer = Some("127.0.0.1:8080".parse().unwrap());
        let trusted = vec![
            "127.0.0.0/8".parse().unwrap(),
            "10.0.0.0/8".parse().unwrap(),
        ];
        let mut h = HeaderMap::new();
        h.insert(
            "x-forwarded-for",
            "192.0.2.1, 198.51.100.1, 10.1.1.1".parse().unwrap(),
        );
        assert_eq!(
            client_ip(&h, peer, &trusted).unwrap(),
            Some("198.51.100.1".parse().unwrap())
        );
        assert_eq!(
            client_ip(&h, peer, &[]).unwrap(),
            Some("127.0.0.1".parse().unwrap())
        );
        h.insert("cf-connecting-ip", "2001:db8::1".parse().unwrap());
        assert_eq!(
            client_ip(&h, peer, &trusted).unwrap(),
            Some("2001:db8::1".parse().unwrap())
        );
        h.append("cf-connecting-ip", "192.0.2.9".parse().unwrap());
        assert!(client_ip(&h, peer, &trusted).is_err());
        assert!(client_ip(&h, peer, &[]).is_err());
    }
}
