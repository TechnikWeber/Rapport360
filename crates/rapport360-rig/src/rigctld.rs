//! Hamlib `rigctld` network protocol (default port 4532): one command per line,
//! e.g. `f` → `14074000`, `m` → `USB` + passband, `F 7074000` → `RPRT 0`.

use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

use crate::RigError;

const TIMEOUT: Duration = Duration::from_secs(3);

pub struct Rigctld {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

impl Rigctld {
    pub async fn connect(host: &str, port: u16) -> Result<Self, RigError> {
        let stream = tokio::time::timeout(TIMEOUT, TcpStream::connect((host, port)))
            .await
            .map_err(|_| RigError::Timeout)??;
        stream.set_nodelay(true)?;
        let (r, w) = stream.into_split();
        Ok(Self {
            reader: BufReader::new(r),
            writer: w,
        })
    }

    async fn line(&mut self) -> Result<String, RigError> {
        let mut line = String::new();
        let n = tokio::time::timeout(TIMEOUT, self.reader.read_line(&mut line))
            .await
            .map_err(|_| RigError::Timeout)??;
        if n == 0 {
            return Err(RigError::Protocol("rigctld closed the connection".into()));
        }
        let line = line.trim().to_string();
        if let Some(code) = line.strip_prefix("RPRT ") {
            if code.trim() != "0" {
                return Err(RigError::Protocol(format!("rigctld error {code}")));
            }
        }
        Ok(line)
    }

    async fn send(&mut self, cmd: &str) -> Result<(), RigError> {
        self.writer.write_all(format!("{cmd}\n").as_bytes()).await?;
        Ok(())
    }

    pub async fn frequency(&mut self) -> Result<u64, RigError> {
        self.send("f").await?;
        let line = self.line().await?;
        parse_freq(&line)
    }

    /// Mode name and passband in Hz.
    pub async fn mode(&mut self) -> Result<(String, i64), RigError> {
        self.send("m").await?;
        let mode = self.line().await?;
        let passband = self.line().await?.parse().unwrap_or(0);
        Ok((mode, passband))
    }

    pub async fn ptt(&mut self) -> Result<bool, RigError> {
        self.send("t").await?;
        Ok(self.line().await?.trim() == "1")
    }

    pub async fn set_frequency(&mut self, hz: u64) -> Result<(), RigError> {
        self.send(&format!("F {hz}")).await?;
        self.line().await.map(|_| ())
    }

    pub async fn set_mode(&mut self, mode: &str) -> Result<(), RigError> {
        self.send(&format!("M {mode} 0")).await?;
        self.line().await.map(|_| ())
    }
}

/// Parses rigctld's frequency answer (`14074000` or `14074000.000000`).
pub fn parse_freq(line: &str) -> Result<u64, RigError> {
    let t = line.trim();
    let whole = t.split('.').next().unwrap_or(t);
    whole
        .parse::<u64>()
        .map_err(|_| RigError::Protocol(format!("unexpected frequency answer {t:?}")))
}

/// Radios known to the installed Hamlib (`rigctl -l`): (model number, maker, model).
pub fn list_models() -> Vec<(u32, String, String)> {
    let Ok(out) = std::process::Command::new("rigctl").arg("-l").output() else {
        return Vec::new();
    };
    parse_model_list(&String::from_utf8_lossy(&out.stdout))
}

pub fn parse_model_list(text: &str) -> Vec<(u32, String, String)> {
    // The columns have a fixed width and names may contain spaces ("Dummy No VFO"), so the
    // header gives where each column starts: " Rig #  Mfg  Model  Version  Status  Macro".
    let columns = text
        .lines()
        .find(|l| l.contains("Mfg") && l.contains("Model"))
        .and_then(|h| Some((h.find("Mfg")?, h.find("Model")?, h.find("Version")?)));
    text.lines()
        .filter_map(|l| {
            let num: u32 = l.split_whitespace().next()?.parse().ok()?;
            let (maker, model) = match columns {
                Some((mfg, model, version)) => (
                    l.get(mfg..model)?.trim().to_string(),
                    l.get(model..version.min(l.len()))?.trim().to_string(),
                ),
                None => {
                    let mut rest = l.split_whitespace().skip(1);
                    (rest.next()?.to_string(), rest.next()?.to_string())
                }
            };
            (!maker.is_empty() && !model.is_empty()).then_some((num, maker, model))
        })
        .collect()
}

/// Starts `rigctld` for a radio on a serial port (no port for Hamlib's dummy and network
/// radios). The child stops with the app.
pub fn spawn(
    model: u32,
    device: Option<&str>,
    baud: Option<u32>,
    port: u16,
) -> std::io::Result<tokio::process::Child> {
    let mut cmd = tokio::process::Command::new("rigctld");
    cmd.arg("-m").arg(model.to_string());
    if let Some(device) = device.filter(|d| !d.trim().is_empty()) {
        cmd.arg("-r").arg(device);
    }
    if let Some(b) = baud {
        cmd.arg("-s").arg(b.to_string());
    }
    cmd.arg("-t").arg(port.to_string());
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());
    cmd.kill_on_drop(true);
    cmd.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpListener;

    #[test]
    fn frequency_and_models() {
        assert_eq!(parse_freq("14074000").unwrap(), 14_074_000);
        assert_eq!(parse_freq("7074000.000000").unwrap(), 7_074_000);
        assert!(parse_freq("RPRT -1").is_err());
        let models = parse_model_list(
            " Rig #  Mfg                    Model                   Version         Status      Macro\n     1  Hamlib                 Dummy                   20221128.0      Stable      RIG_MODEL_DUMMY\n     6  Hamlib                 Dummy No VFO            20240409.0      Stable      RIG_MODEL_DUMMY_NOVFO\n  3073  Icom                   IC-7300                 20240709.0      Stable      RIG_MODEL_IC7300\n",
        );
        assert_eq!(
            models,
            vec![
                (1, "Hamlib".into(), "Dummy".into()),
                (6, "Hamlib".into(), "Dummy No VFO".into()),
                (3073, "Icom".into(), "IC-7300".into())
            ]
        );
        // without a header, the first two words
        assert_eq!(
            parse_model_list("  3073  Icom  IC-7300  20240709.0  Stable\n"),
            vec![(3073, "Icom".into(), "IC-7300".into())]
        );
    }

    /// A tiny fake rigctld answering like the real one.
    #[tokio::test]
    async fn talks_to_a_fake_rigctld() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 256];
            let mut freq = 14_074_000u64;
            loop {
                let n = s.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                for cmd in String::from_utf8_lossy(&buf[..n]).lines() {
                    let reply = match cmd.trim() {
                        "f" => format!("{freq}\n"),
                        "m" => "PKTUSB\n3000\n".to_string(),
                        "t" => "0\n".to_string(),
                        c if c.starts_with("F ") => {
                            freq = c[2..].parse().unwrap();
                            "RPRT 0\n".to_string()
                        }
                        _ => "RPRT -1\n".to_string(),
                    };
                    s.write_all(reply.as_bytes()).await.unwrap();
                }
            }
        });
        let mut rig = Rigctld::connect("127.0.0.1", port).await.unwrap();
        assert_eq!(rig.frequency().await.unwrap(), 14_074_000);
        assert_eq!(rig.mode().await.unwrap(), ("PKTUSB".into(), 3000));
        assert!(!rig.ptt().await.unwrap());
        rig.set_frequency(7_074_000).await.unwrap();
        assert_eq!(rig.frequency().await.unwrap(), 7_074_000);
        assert!(rig.set_mode("XYZ").await.is_err());
    }
}
