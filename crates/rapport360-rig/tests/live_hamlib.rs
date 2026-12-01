//! Against the real Hamlib, with its simulated radio (model 1):
//! `cargo test -p rapport360-rig -- --ignored` with `rigctld` installed.

use std::time::Duration;

use rapport360_rig::poller::{self, RigCommand};
use rapport360_rig::{Backend, RigSettings, rigctld};

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[tokio::test]
#[ignore = "needs Hamlib's rigctld"]
async fn hamlib_dummy_radio() {
    let models = rigctld::list_models();
    assert!(
        models
            .iter()
            .any(|(n, maker, _)| *n == 1 && maker == "Hamlib"),
        "rigctl -l: {} models, no dummy",
        models.len()
    );
    assert!(models.iter().any(|(_, _, m)| m == "IC-7300"));

    let handle = poller::start(RigSettings {
        backend: Backend::Rigctld,
        port: free_port(),
        start_rigctld: true,
        model: Some(1),
        poll_ms: 200,
        ..Default::default()
    });
    let mut state = handle.subscribe();
    tokio::time::timeout(Duration::from_secs(10), state.wait_for(|s| s.connected))
        .await
        .expect("rigctld did not answer")
        .unwrap();

    assert!(handle.send(RigCommand::SetFrequency(14_074_000)).await);
    assert!(handle.send(RigCommand::SetMode("USB".into())).await);
    let s = tokio::time::timeout(
        Duration::from_secs(5),
        state.wait_for(|s| s.freq_hz == Some(14_074_000) && s.radio_mode.as_deref() == Some("USB")),
    )
    .await
    .expect("the dummy radio did not follow")
    .unwrap()
    .clone();
    assert_eq!(s.mode.as_deref(), Some("SSB"));
    assert_eq!(s.submode.as_deref(), Some("USB"));
    assert_eq!(s.transmitting, Some(false));

    assert!(handle.send(RigCommand::SetFrequency(7_030_000)).await);
    assert!(handle.send(RigCommand::SetMode("CW".into())).await);
    let s = tokio::time::timeout(
        Duration::from_secs(5),
        state.wait_for(|s| s.freq_hz == Some(7_030_000) && s.mode.as_deref() == Some("CW")),
    )
    .await
    .expect("no CW on 40 m")
    .unwrap()
    .clone();
    println!("{s:?}");
    handle.stop();
}
