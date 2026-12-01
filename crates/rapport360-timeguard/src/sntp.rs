//! Minimal SNTP v4 client (RFC 4330) using a plain UDP socket.

use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Seconds between 1900-01-01 (NTP epoch) and 1970-01-01 (Unix epoch).
const NTP_UNIX_OFFSET: f64 = 2_208_988_800.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerSample {
    pub server: String,
    pub address: String,
    /// Local clock offset in ms (positive: local clock is behind).
    pub offset_ms: f64,
    /// Round-trip delay in ms.
    pub delay_ms: f64,
    pub stratum: u8,
}

#[derive(Debug, thiserror::Error)]
pub enum SntpError {
    #[error("name resolution failed: {0}")]
    Resolve(std::io::Error),
    #[error("no address for host")]
    NoAddress,
    #[error("network error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid answer: {0}")]
    Invalid(&'static str),
}

/// Queries one server and returns the measured offset.
pub fn query_server(host: &str, timeout: Duration) -> Result<ServerSample, SntpError> {
    let addrs: Vec<SocketAddr> = (host, 123)
        .to_socket_addrs()
        .map_err(SntpError::Resolve)?
        .collect();
    if addrs.is_empty() {
        return Err(SntpError::NoAddress);
    }
    // Prefer IPv4 (more often reachable from home networks), then IPv6.
    let mut ordered: Vec<SocketAddr> = addrs.iter().filter(|a| a.is_ipv4()).copied().collect();
    ordered.extend(addrs.iter().filter(|a| a.is_ipv6()).copied());

    let mut last_err = SntpError::NoAddress;
    for addr in ordered {
        match query_addr(addr, timeout) {
            Ok((offset, delay, stratum)) => {
                return Ok(ServerSample {
                    server: host.to_string(),
                    address: addr.to_string(),
                    offset_ms: offset * 1000.0,
                    delay_ms: delay * 1000.0,
                    stratum,
                });
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

fn query_addr(addr: SocketAddr, timeout: Duration) -> Result<(f64, f64, u8), SntpError> {
    let bind = if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(bind)?;
    socket.set_read_timeout(Some(timeout))?;
    socket.set_write_timeout(Some(timeout))?;
    socket.connect(addr)?;

    let t1 = now_unix();
    let request = build_request(t1);
    socket.send(&request)?;
    let mut buf = [0u8; 68];
    let n = socket.recv(&mut buf)?;
    let t4 = now_unix();
    let reply = parse_reply(&buf[..n], &request[40..48])?;
    Ok(compute(
        t1,
        reply.receive,
        reply.transmit,
        t4,
        reply.stratum,
    ))
}

/// Client request: LI = 0, version 4, mode 3 (client), transmit timestamp = t1.
pub(crate) fn build_request(t1_unix: f64) -> [u8; 48] {
    let mut p = [0u8; 48];
    p[0] = 0b00_100_011;
    p[40..48].copy_from_slice(&to_ntp(t1_unix));
    p
}

pub(crate) struct Reply {
    pub stratum: u8,
    pub receive: f64,
    pub transmit: f64,
}

pub(crate) fn parse_reply(buf: &[u8], our_transmit: &[u8]) -> Result<Reply, SntpError> {
    if buf.len() < 48 {
        return Err(SntpError::Invalid("packet too short"));
    }
    let leap = buf[0] >> 6;
    let mode = buf[0] & 0b111;
    let stratum = buf[1];
    if mode != 4 {
        return Err(SntpError::Invalid("not a server reply"));
    }
    if leap == 3 || stratum == 0 || stratum > 15 {
        return Err(SntpError::Invalid(
            "server is not synchronised (kiss-o'-death)",
        ));
    }
    if &buf[24..32] != our_transmit {
        return Err(SntpError::Invalid("reply does not match our request"));
    }
    let transmit = from_ntp(&buf[40..48]);
    if transmit == 0.0 {
        return Err(SntpError::Invalid("empty transmit timestamp"));
    }
    Ok(Reply {
        stratum,
        receive: from_ntp(&buf[32..40]),
        transmit,
    })
}

/// Offset and delay in seconds (RFC 4330 §5).
pub(crate) fn compute(t1: f64, t2: f64, t3: f64, t4: f64, stratum: u8) -> (f64, f64, u8) {
    let offset = ((t2 - t1) + (t3 - t4)) / 2.0;
    let delay = (t4 - t1) - (t3 - t2);
    (offset, delay.max(0.0), stratum)
}

fn now_unix() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Unix seconds → 64-bit NTP timestamp (era 0 until 2036, era 1 afterwards).
pub(crate) fn to_ntp(unix: f64) -> [u8; 8] {
    let ntp = unix + NTP_UNIX_OFFSET;
    let secs = (ntp.floor() as u64 & 0xFFFF_FFFF) as u32;
    let frac = ((ntp - ntp.floor()) * 4_294_967_296.0) as u32;
    let mut out = [0u8; 8];
    out[..4].copy_from_slice(&secs.to_be_bytes());
    out[4..].copy_from_slice(&frac.to_be_bytes());
    out
}

/// 64-bit NTP timestamp → Unix seconds. Timestamps with the top bit clear are
/// interpreted as era 1 (after 2036-02-07), per RFC 4330.
pub(crate) fn from_ntp(b: &[u8]) -> f64 {
    let secs = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    let frac = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
    if secs == 0 && frac == 0 {
        return 0.0;
    }
    let mut s = f64::from(secs);
    if secs & 0x8000_0000 == 0 {
        s += 4_294_967_296.0;
    }
    s - NTP_UNIX_OFFSET + f64::from(frac) / 4_294_967_296.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_round_trip() {
        for t in [1_796_000_000.25_f64, 2_000_000_000.5, 2_100_000_000.125] {
            let back = from_ntp(&to_ntp(t));
            assert!((back - t).abs() < 1e-6, "{t} → {back}");
        }
    }

    #[test]
    fn offset_formula() {
        // Server clock 0.5 s ahead, 40 ms symmetric delay.
        let t1 = 1000.0;
        let t2 = 1000.52;
        let t3 = 1000.52;
        let t4 = 1000.04;
        let (offset, delay, _) = compute(t1, t2, t3, t4, 1);
        assert!((offset - 0.5).abs() < 1e-9);
        assert!((delay - 0.04).abs() < 1e-9);
    }

    #[test]
    fn reply_validation() {
        let t1 = 1_796_000_000.0;
        let req = build_request(t1);
        let mut reply = [0u8; 48];
        reply[0] = 0b00_100_100; // version 4, mode 4
        reply[1] = 1;
        reply[24..32].copy_from_slice(&req[40..48]);
        reply[32..40].copy_from_slice(&to_ntp(t1 + 0.51));
        reply[40..48].copy_from_slice(&to_ntp(t1 + 0.52));
        let r = parse_reply(&reply, &req[40..48]).unwrap();
        assert_eq!(r.stratum, 1);
        assert!((r.transmit - (t1 + 0.52)).abs() < 1e-6);

        let mut wrong = reply;
        wrong[24] ^= 0xFF;
        assert!(parse_reply(&wrong, &req[40..48]).is_err());
        let mut kod = reply;
        kod[1] = 0;
        assert!(parse_reply(&kod, &req[40..48]).is_err());
        assert!(parse_reply(&reply[..20], &req[40..48]).is_err());
    }
}
