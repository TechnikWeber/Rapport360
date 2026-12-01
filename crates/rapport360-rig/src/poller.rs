//! Keeps [`RigState`] current in the background and reconnects by itself.

use std::time::Duration;

use chrono::Utc;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::flrig::Flrig;
use crate::rigctld::{self, Rigctld};
use crate::{Backend, RigError, RigSettings, RigState, radio_mode_to_adif};

#[derive(Debug)]
pub enum RigCommand {
    SetFrequency(u64),
    SetMode(String),
}

/// A running connection to the radio.
pub struct RigHandle {
    state: watch::Receiver<RigState>,
    commands: mpsc::Sender<RigCommand>,
    task: JoinHandle<()>,
}

impl RigHandle {
    pub fn current(&self) -> RigState {
        self.state.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<RigState> {
        self.state.clone()
    }

    pub async fn send(&self, cmd: RigCommand) -> bool {
        self.commands.send(cmd).await.is_ok()
    }

    pub fn stop(self) {
        self.task.abort();
    }
}

impl Drop for RigHandle {
    fn drop(&mut self) {
        self.task.abort();
    }
}

enum Conn {
    Rigctld(Rigctld),
    Flrig(Flrig),
}

impl Conn {
    async fn open(s: &RigSettings) -> Result<Self, RigError> {
        match s.backend {
            Backend::Rigctld => Ok(Conn::Rigctld(Rigctld::connect(&s.host, s.port).await?)),
            Backend::Flrig => {
                let f = Flrig::new(&s.host, s.port)?;
                f.frequency().await?; // fail early if flrig is not there
                Ok(Conn::Flrig(f))
            }
            Backend::None => Err(RigError::Protocol("no rig configured".into())),
        }
    }

    async fn read(&mut self) -> Result<(u64, String, Option<bool>), RigError> {
        match self {
            Conn::Rigctld(r) => {
                let f = r.frequency().await?;
                let (m, _) = r.mode().await?;
                let ptt = r.ptt().await.ok();
                Ok((f, m, ptt))
            }
            Conn::Flrig(r) => {
                let f = r.frequency().await?;
                let m = r.mode().await?;
                let ptt = r.ptt().await.ok();
                Ok((f, m, ptt))
            }
        }
    }

    async fn name(&self) -> Option<String> {
        match self {
            Conn::Rigctld(_) => None,
            Conn::Flrig(r) => r.name().await.ok().filter(|n| !n.is_empty()),
        }
    }

    async fn apply(&mut self, cmd: RigCommand) -> Result<(), RigError> {
        match (self, cmd) {
            (Conn::Rigctld(r), RigCommand::SetFrequency(hz)) => r.set_frequency(hz).await,
            (Conn::Rigctld(r), RigCommand::SetMode(m)) => r.set_mode(&m).await,
            (Conn::Flrig(r), RigCommand::SetFrequency(hz)) => r.set_frequency(hz).await,
            (Conn::Flrig(r), RigCommand::SetMode(m)) => r.set_mode(&m).await,
        }
    }
}

/// Starts polling the radio. With `start_rigctld`, also runs `rigctld`.
pub fn start(settings: RigSettings) -> RigHandle {
    let (state_tx, state_rx) = watch::channel(RigState::default());
    let (cmd_tx, mut cmd_rx) = mpsc::channel::<RigCommand>(16);
    let task = tokio::spawn(async move {
        let mut _child = None;
        if settings.backend == Backend::Rigctld && settings.start_rigctld {
            if let Some(model) = settings.model {
                match rigctld::spawn(
                    model,
                    settings.device.as_deref(),
                    settings.baud,
                    settings.port,
                ) {
                    Ok(c) => {
                        _child = Some(c);
                        tokio::time::sleep(Duration::from_millis(800)).await;
                    }
                    Err(e) => {
                        let _ = state_tx.send(RigState {
                            error: Some(format!("rigctld could not be started: {e}")),
                            ..Default::default()
                        });
                    }
                }
            }
        }
        let poll = Duration::from_millis(settings.poll_ms.clamp(200, 5000));
        loop {
            let mut conn = match Conn::open(&settings).await {
                Ok(c) => c,
                Err(e) => {
                    let _ = state_tx.send(RigState {
                        error: Some(e.to_string()),
                        ..Default::default()
                    });
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    continue;
                }
            };
            let name = conn.name().await;
            loop {
                while let Ok(cmd) = cmd_rx.try_recv() {
                    if let Err(e) = conn.apply(cmd).await {
                        let mut s = state_tx.borrow().clone();
                        s.error = Some(e.to_string());
                        let _ = state_tx.send(s);
                    }
                }
                match conn.read().await {
                    Ok((freq, radio_mode, ptt)) => {
                        let adif = radio_mode_to_adif(&radio_mode);
                        let next = RigState {
                            connected: true,
                            freq_hz: Some(freq),
                            mode: adif.as_ref().map(|(m, _)| m.clone()),
                            submode: adif.and_then(|(_, s)| s),
                            radio_mode: Some(radio_mode),
                            transmitting: ptt,
                            name: name.clone(),
                            error: None,
                            updated_at: Some(Utc::now()),
                        };
                        state_tx.send_if_modified(|cur| {
                            let changed = cur.connected != next.connected
                                || cur.freq_hz != next.freq_hz
                                || cur.radio_mode != next.radio_mode
                                || cur.transmitting != next.transmitting
                                || cur.error.is_some();
                            *cur = next;
                            changed
                        });
                    }
                    Err(e) => {
                        let _ = state_tx.send(RigState {
                            error: Some(e.to_string()),
                            ..Default::default()
                        });
                        break;
                    }
                }
                tokio::time::sleep(poll).await;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
    RigHandle {
        state: state_rx,
        commands: cmd_tx,
        task,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn follows_the_radio_and_reconnects() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            // first connection: answers twice, then drops; second connection keeps going
            for round in 0..2 {
                let (mut s, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 64];
                let mut answered = 0;
                while let Ok(n) = s.read(&mut buf).await {
                    if n == 0 {
                        break;
                    }
                    for cmd in String::from_utf8_lossy(&buf[..n]).lines() {
                        let reply = match cmd {
                            "f" => {
                                if round == 0 {
                                    "7074000\n"
                                } else {
                                    "14250000\n"
                                }
                            }
                            "m" => {
                                if round == 0 {
                                    "PKTUSB\n3000\n"
                                } else {
                                    "USB\n2400\n"
                                }
                            }
                            _ => "0\n",
                        };
                        let _ = s.write_all(reply.as_bytes()).await;
                    }
                    answered += 1;
                    if round == 0 && answered >= 3 {
                        break; // simulate the radio going away
                    }
                }
            }
        });
        let handle = start(RigSettings {
            backend: Backend::Rigctld,
            port,
            poll_ms: 200,
            ..Default::default()
        });
        let mut rx = handle.subscribe();
        let first = wait_for(&mut rx, |s| s.connected).await;
        assert_eq!(first.freq_hz, Some(7_074_000));
        assert_eq!(first.mode, None); // data mode: the digital program decides
        let second = wait_for(&mut rx, |s| s.freq_hz == Some(14_250_000)).await;
        assert_eq!(second.mode.as_deref(), Some("SSB"));
        assert_eq!(second.submode.as_deref(), Some("USB"));
        handle.stop();
    }

    async fn wait_for(
        rx: &mut watch::Receiver<RigState>,
        f: impl Fn(&RigState) -> bool,
    ) -> RigState {
        tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                if f(&rx.borrow()) {
                    return rx.borrow().clone();
                }
                rx.changed().await.unwrap();
            }
        })
        .await
        .expect("state reached")
    }
}
