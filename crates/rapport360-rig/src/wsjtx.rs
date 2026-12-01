//! The UDP messages WSJT-X, JTDX and MSHV send to logging programs (Qt
//! `QDataStream`, big endian, magic `0xADBCCBDA`). Rapport360 uses
//! *Status* (frequency, mode, the station being worked) and *Logged ADIF*
//! (the complete ADIF record of a logged QSO).
//!
//! With a multicast address (e.g. 224.0.0.1) several programs can listen at
//! the same time (GridTracker, JTAlert, Rapport360).

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

pub const MAGIC: u32 = 0xADBC_CBDA;
pub const DEFAULT_PORT: u16 = 2237;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub id: String,
    pub dial_freq_hz: u64,
    pub mode: String,
    pub dx_call: String,
    pub report: String,
    pub tx_mode: String,
    pub tx_enabled: bool,
    pub transmitting: bool,
    pub decoding: bool,
    pub de_call: String,
    pub de_grid: String,
    pub dx_grid: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Heartbeat {
        id: String,
        version: String,
    },
    Status(Status),
    /// A QSO was logged; the text is a small ADIF file with one record.
    LoggedAdif {
        id: String,
        adif: String,
    },
    Close {
        id: String,
    },
    Other {
        id: String,
        kind: u32,
    },
}

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.pos..self.pos + n)?;
        self.pos += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }
    fn bool(&mut self) -> Option<bool> {
        self.u8().map(|v| v != 0)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|s| {
            let mut a = [0u8; 8];
            a.copy_from_slice(s);
            u64::from_be_bytes(a)
        })
    }
    /// QByteArray with UTF-8 text; 0xFFFFFFFF is a null string.
    fn utf8(&mut self) -> Option<String> {
        let len = self.u32()?;
        if len == u32::MAX {
            return Some(String::new());
        }
        self.take(len as usize)
            .map(|s| String::from_utf8_lossy(s).into_owned())
    }
}

/// Parses one datagram. Unknown or truncated messages give `None` or `Other`.
pub fn parse(datagram: &[u8]) -> Option<Message> {
    let mut r = Reader {
        b: datagram,
        pos: 0,
    };
    if r.u32()? != MAGIC {
        return None;
    }
    let _schema = r.u32()?;
    let kind = r.u32()?;
    let id = r.utf8()?;
    Some(match kind {
        0 => {
            let _max_schema = r.u32()?;
            Message::Heartbeat {
                id,
                version: r.utf8().unwrap_or_default(),
            }
        }
        1 => {
            let dial_freq_hz = r.u64()?;
            let mode = r.utf8()?;
            let dx_call = r.utf8()?;
            let report = r.utf8()?;
            let tx_mode = r.utf8()?;
            let tx_enabled = r.bool()?;
            let transmitting = r.bool()?;
            let decoding = r.bool()?;
            let _rx_df = r.u32()?;
            let _tx_df = r.u32()?;
            let de_call = r.utf8()?;
            let de_grid = r.utf8()?;
            let dx_grid = r.utf8().unwrap_or_default();
            Message::Status(Status {
                id,
                dial_freq_hz,
                mode,
                dx_call,
                report,
                tx_mode,
                tx_enabled,
                transmitting,
                decoding,
                de_call,
                de_grid,
                dx_grid,
            })
        }
        6 => Message::Close { id },
        12 => Message::LoggedAdif {
            id,
            adif: r.utf8()?,
        },
        kind => Message::Other { id, kind },
    })
}

/// Listen settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WsjtxSettings {
    pub enabled: bool,
    /// 127.0.0.1 for unicast, or a multicast group such as 224.0.0.1.
    pub address: String,
    pub port: u16,
    /// Log QSOs reported by WSJT-X automatically.
    pub auto_log: bool,
}

impl Default for WsjtxSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            address: "127.0.0.1".into(),
            port: DEFAULT_PORT,
            auto_log: true,
        }
    }
}

/// Opens the UDP socket (shared with other programs where possible) and
/// forwards every parsed message.
pub async fn listen(settings: WsjtxSettings, tx: mpsc::Sender<Message>) -> std::io::Result<()> {
    use socket2::{Domain, Protocol, Socket, Type};
    let addr: Ipv4Addr = settings.address.parse().unwrap_or(Ipv4Addr::LOCALHOST);
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(all(unix, not(target_os = "solaris"), not(target_os = "illumos")))]
    socket.set_reuse_port(true)?;
    let bind_ip = if addr.is_multicast() {
        Ipv4Addr::UNSPECIFIED
    } else {
        addr
    };
    socket.bind(&SocketAddr::V4(SocketAddrV4::new(bind_ip, settings.port)).into())?;
    if addr.is_multicast() {
        socket.join_multicast_v4(&addr, &Ipv4Addr::UNSPECIFIED)?;
    }
    socket.set_nonblocking(true)?;
    let udp = tokio::net::UdpSocket::from_std(socket.into())?;
    let mut buf = vec![0u8; 65_536];
    loop {
        let (n, _) = udp.recv_from(&mut buf).await?;
        if let Some(msg) = parse(&buf[..n]) {
            if tx.send(msg).await.is_err() {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub struct Writer(pub Vec<u8>);
    impl Writer {
        pub fn new(kind: u32, id: &str) -> Self {
            let mut w = Writer(Vec::new());
            w.u32(MAGIC);
            w.u32(3);
            w.u32(kind);
            w.utf8(id);
            w
        }
        pub fn u32(&mut self, v: u32) {
            self.0.extend_from_slice(&v.to_be_bytes());
        }
        pub fn u64(&mut self, v: u64) {
            self.0.extend_from_slice(&v.to_be_bytes());
        }
        pub fn bool(&mut self, v: bool) {
            self.0.push(v as u8);
        }
        pub fn utf8(&mut self, s: &str) {
            self.u32(s.len() as u32);
            self.0.extend_from_slice(s.as_bytes());
        }
    }

    pub fn status_datagram() -> Vec<u8> {
        let mut w = Writer::new(1, "WSJT-X");
        w.u64(14_074_000);
        w.utf8("FT8");
        w.utf8("DL1ABC");
        w.utf8("-12");
        w.utf8("FT8");
        w.bool(true);
        w.bool(false);
        w.bool(true);
        w.u32(1500);
        w.u32(1200);
        w.utf8("DK9XX");
        w.utf8("JO62");
        w.utf8("JN48");
        w.0
    }

    #[test]
    fn parses_status_logged_adif_and_rejects_noise() {
        match parse(&status_datagram()).unwrap() {
            Message::Status(s) => {
                assert_eq!(s.dial_freq_hz, 14_074_000);
                assert_eq!(
                    (s.mode.as_str(), s.dx_call.as_str(), s.dx_grid.as_str()),
                    ("FT8", "DL1ABC", "JN48")
                );
                assert!(s.tx_enabled && !s.transmitting);
            }
            other => panic!("{other:?}"),
        }
        let mut w = Writer::new(12, "WSJT-X");
        w.utf8("<adif_ver:5>3.1.0<programid:6>WSJT-X<EOH><call:6>DL1ABC<gridsquare:4>JN48<mode:3>FT8<qso_date:8>20261201<time_on:6>120000<band:3>20m<freq:9>14.075123<rst_sent:3>-12<rst_rcvd:3>-08<EOR>");
        let Message::LoggedAdif { adif, .. } = parse(&w.0).unwrap() else {
            panic!()
        };
        let file = rapport360_lookup::xml::unescape(&adif);
        assert!(file.contains("<call:6>DL1ABC"));
        assert!(parse(b"hello").is_none());
        assert!(parse(&status_datagram()[..20]).is_none());
        let mut hb = Writer::new(0, "JTDX");
        hb.u32(3);
        hb.utf8("2.2.159");
        assert_eq!(
            parse(&hb.0),
            Some(Message::Heartbeat {
                id: "JTDX".into(),
                version: "2.2.159".into()
            })
        );
    }

    #[tokio::test]
    async fn receives_udp() {
        let port = {
            let s = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
            s.local_addr().unwrap().port()
        };
        let (tx, mut rx) = mpsc::channel(4);
        let settings = WsjtxSettings {
            enabled: true,
            address: "127.0.0.1".into(),
            port,
            auto_log: true,
        };
        tokio::spawn(listen(settings, tx));
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let sender = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        sender
            .send_to(&status_datagram(), ("127.0.0.1", port))
            .unwrap();
        let msg = tokio::time::timeout(std::time::Duration::from_secs(5), rx.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(msg, Message::Status(_)));
    }
}
