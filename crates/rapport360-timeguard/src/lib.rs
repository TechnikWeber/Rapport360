//! Time guard ("Uhrzeitwächter").
//!
//! Digital modes like FT8 fail when the PC clock is off by more than about a
//! second, and log times must be correct for LoTW/eQSL matching. This crate
//!
//! * measures the clock offset against several NTP servers (default: the
//!   PTB servers of Germany's national metrology institute plus pools), and
//! * offers OS-specific fix steps for Linux (chrony, systemd-timesyncd, ntpd),
//!   macOS and Windows. Fixes are never run automatically — only on request,
//!   each with the system's own password/elevation prompt.

pub mod sntp;
pub mod system;

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub use sntp::{ServerSample, SntpError, query_server};
pub use system::{FixOutcome, FixStep, SyncService, detect_service, fix_steps, run_fix};

/// Servers queried by default (PTB first: Germany's official time).
pub const DEFAULT_SERVERS: &[&str] = &[
    "ptbtime1.ptb.de",
    "ptbtime2.ptb.de",
    "ptbtime3.ptb.de",
    "de.pool.ntp.org",
    "time.cloudflare.com",
];

/// How good the clock is for amateur radio purposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// |offset| < 100 ms — perfect, also for FT8/FT4.
    Good,
    /// 100 ms … 1 s — logging is fine, FT8/FT4 decoding may suffer.
    Warn,
    /// > 1 s — FT8/FT4 will fail, log times are off.
    Bad,
    /// No server answered (offline?).
    Unknown,
}

impl Level {
    pub fn from_offset_ms(offset_ms: f64) -> Self {
        match offset_ms.abs() {
            x if x < 100.0 => Level::Good,
            x if x < 1000.0 => Level::Warn,
            _ => Level::Bad,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeStatus {
    /// Estimated offset of the local clock in milliseconds
    /// (positive: the local clock is *behind* the reference).
    pub offset_ms: Option<f64>,
    pub level: Level,
    pub samples: Vec<ServerSample>,
    /// Servers that did not answer, with the reason.
    pub errors: Vec<(String, String)>,
    pub checked_at: DateTime<Utc>,
}

/// Queries the servers in parallel and combines the answers: the median offset
/// of the samples with the lowest round-trip delay (robust against one bad server).
pub fn check(servers: &[&str], timeout: Duration) -> TimeStatus {
    let handles: Vec<_> = servers
        .iter()
        .map(|s| {
            let host = (*s).to_string();
            std::thread::spawn(move || (host.clone(), query_server(&host, timeout)))
        })
        .collect();
    let mut samples = Vec::new();
    let mut errors = Vec::new();
    for h in handles {
        match h.join() {
            Ok((_, Ok(sample))) => samples.push(sample),
            Ok((host, Err(e))) => errors.push((host, e.to_string())),
            Err(_) => errors.push(("?".into(), "query thread panicked".into())),
        }
    }
    let offset_ms = combine(&samples);
    TimeStatus {
        level: offset_ms.map_or(Level::Unknown, Level::from_offset_ms),
        offset_ms,
        samples,
        errors,
        checked_at: Utc::now(),
    }
}

/// Median offset of the (up to) three samples with the smallest delay.
fn combine(samples: &[ServerSample]) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    let mut best: Vec<&ServerSample> = samples.iter().collect();
    best.sort_by(|a, b| a.delay_ms.total_cmp(&b.delay_ms));
    best.truncate(3);
    let mut offsets: Vec<f64> = best.iter().map(|s| s.offset_ms).collect();
    offsets.sort_by(f64::total_cmp);
    let n = offsets.len();
    Some(if n % 2 == 1 {
        offsets[n / 2]
    } else {
        (offsets[n / 2 - 1] + offsets[n / 2]) / 2.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(offset: f64, delay: f64) -> ServerSample {
        ServerSample {
            server: "x".into(),
            address: "127.0.0.1:123".into(),
            offset_ms: offset,
            delay_ms: delay,
            stratum: 1,
        }
    }

    #[test]
    fn levels() {
        assert_eq!(Level::from_offset_ms(12.0), Level::Good);
        assert_eq!(Level::from_offset_ms(-450.0), Level::Warn);
        assert_eq!(Level::from_offset_ms(1500.0), Level::Bad);
    }

    #[test]
    fn combine_uses_fast_servers_and_median() {
        assert_eq!(combine(&[]), None);
        // The slow outlier (delay 900 ms) is ignored.
        let v = combine(&[s(10.0, 20.0), s(12.0, 25.0), s(500.0, 900.0), s(11.0, 22.0)]).unwrap();
        assert!((v - 11.0).abs() < 1e-9);
        let v = combine(&[s(10.0, 20.0), s(20.0, 25.0)]).unwrap();
        assert!((v - 15.0).abs() < 1e-9);
    }

    /// Run with `cargo test -p rapport360-timeguard -- --ignored` (needs internet).
    #[test]
    #[ignore = "queries real NTP servers"]
    fn live_check() {
        let st = check(DEFAULT_SERVERS, Duration::from_secs(3));
        println!("{st:#?}");
        assert!(
            !st.samples.is_empty(),
            "no NTP server answered: {:?}",
            st.errors
        );
        assert!(st.offset_ms.unwrap().abs() < 60_000.0);
    }
}
