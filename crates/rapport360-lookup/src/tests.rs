use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::providers::*;

const POTA: &str = r#"{"id": 2093, "callsign": "K4SWL", "other_callsigns": ["MM5SWL", "M5SWL"],
 "name": "Thomas Witherspoon", "qth": "Swannanoa, NC, USA", "grid": "EM85", "last_upload": "2026-11-22T02:26:51",
 "stats": {"activator": {"activations": 653, "parks": 163, "qsos": 14585}},
 "recent_activity": {"activations": [
   {"date": "2026-11-21", "reference": "US-6856", "park": "Vance Birthplace", "location": "US-NC", "cw": 119, "data": 0, "phone": 32, "total": 151},
   {"date": "2026-11-19", "reference": "US-4510", "park": "Pisgah National Forest", "location": "US-NC", "cw": 29, "data": 0, "phone": 0, "total": 29}],
  "hunter_qsos": 12}}"#;

const PSKR: &str = r#"<?xml version="1.0"?>
<receptionReports >
  <lastSequenceNumber value="75443549449"/>
  <receptionReport receiverCallsign="YO2KAR" receiverLocator="KN15kv90" senderCallsign="DK0WCY" frequency="10144000" flowStartSeconds="1796126245" mode="CW" sNR="3" />
  <receptionReport receiverCallsign="DL4XX" receiverLocator="JN48kg" senderCallsign="DK0WCY" frequency="7074000" flowStartSeconds="1796127245" mode="FT8" sNR="-12" />
</receptionReports>"#;

const HAMQTH: &str = r#"<?xml version="1.0"?>
<HamQTH version="2.8" xmlns="https://www.hamqth.com"><search>
<callsign>ok2cqr</callsign><nick>Petr</nick><qth>Neratovice</qth><country>Czech Republic</country>
<adif>503</adif><itu>28</itu><cq>15</cq><grid>jo70gg</grid><adr_name>Petr Hlozek</adr_name>
<adr_city>Neratovice</adr_city><adr_zip>27711</adr_zip><lotw>Y</lotw><qsl>Y</qsl><eqsl>N</eqsl>
<latitude>50.07</latitude><longitude>14.42</longitude><continent>EU</continent><utc_offset>-1</utc_offset>
</search></HamQTH>"#;

const QRZ: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<QRZDatabase version="1.34" xmlns="http://xmldata.qrz.com"><Callsign>
<call>AA7BQ</call><aliases>N6UFT,KJ6RK</aliases><dxcc>291</dxcc><fname>FRED L</fname><name>LLOYD</name>
<addr1>8711 E PINNACLE PEAK RD 193</addr1><addr2>SCOTTSDALE</addr2><zip>85014</zip><country>United States</country>
<lat>34.23456</lat><lon>-112.34356</lon><grid>DM32af</grid><class>E</class><qslmgr>NONE</qslmgr>
<image>https://files.qrz.com/q/aa7bq/aa7bq.jpg</image><eqsl>Y</eqsl><mqsl>Y</mqsl><lotw>Y</lotw>
<cqzone>3</cqzone><ituzone>2</ituzone><GMTOffset>-7</GMTOffset>
</Callsign><Session><Key>abc</Key></Session></QRZDatabase>"#;

#[test]
fn pota_profile_and_activations() {
    let r = parse_pota(POTA).unwrap().unwrap();
    assert_eq!(r.profile.name.as_deref(), Some("Thomas Witherspoon"));
    assert_eq!(r.profile.pota_activations, Some(653));
    assert_eq!(r.profile.other_calls.len(), 2);
    assert_eq!(r.activities.len(), 3);
    let act = r
        .activities
        .iter()
        .find(|a| a.kind == ActivityKind::PotaActivation)
        .unwrap();
    assert!(act.date_only);
    assert_eq!(act.reference.as_deref(), Some("US-6856"));
    assert_eq!(act.mode.as_deref(), Some("CW/SSB"));
    assert!(parse_pota("\"Callsign not found\"").unwrap().is_none());
    assert!(parse_pota("<html>").is_err());
}

#[test]
fn pskreporter_reports() {
    let r = parse_pskreporter(PSKR).unwrap();
    assert_eq!(r.activities.len(), 2);
    let newest = &r.activities[0];
    assert_eq!(newest.reference.as_deref(), Some("DL4XX"));
    assert_eq!(newest.band.as_deref(), Some("40m"));
    assert!(newest.title.contains("-12 dB"));
    assert!(parse_pskreporter("<receptionReports></receptionReports>").is_none());
}

#[test]
fn bulk_lists() {
    let lotw = parse_lotw_csv(b"1A0C,2026-07-27,15:21:03\nDL1ABC,2026-11-30,08:00:00\nbroken\n");
    assert_eq!(lotw.len(), 2);
    assert_eq!(lotw["DL1ABC"].format("%Y-%m-%d").to_string(), "2026-11-30");
    let ag = parse_eqsl_ag(b"List of AG members as of 31-Oct-2026\n108ct322\nDL1ABC\n\n");
    assert!(ag.contains("DL1ABC") && ag.contains("108CT322") && ag.len() == 2);
}

#[test]
fn hamqth_answers() {
    let HamQthAnswer::Found(r) = parse_hamqth(HAMQTH) else {
        panic!("not found")
    };
    assert_eq!(r.profile.name.as_deref(), Some("Petr"));
    assert_eq!(r.profile.dxcc, Some(503));
    assert_eq!(r.profile.lotw_user, Some(true));
    assert_eq!(r.profile.eqsl_user, Some(false));
    assert_eq!(r.profile.utc_offset, Some(1.0));
    assert!(r.profile.address.unwrap().contains("27711 Neratovice"));
    let nf = "<HamQTH><session><error>Callsign not found</error></session></HamQTH>";
    assert!(matches!(parse_hamqth(nf), HamQthAnswer::NotFound));
    let exp =
        "<HamQTH><session><error>Session does not exist or expired</error></session></HamQTH>";
    assert!(matches!(parse_hamqth(exp), HamQthAnswer::SessionExpired));
}

#[test]
fn qrz_answers() {
    let QrzAnswer::Found(r) = parse_qrz(QRZ) else {
        panic!("not found")
    };
    assert_eq!(r.profile.name.as_deref(), Some("FRED L LLOYD"));
    assert_eq!(r.profile.qsl_via, None);
    assert_eq!(r.profile.gridsquare.as_deref(), Some("DM32af"));
    assert_eq!(r.profile.other_calls, vec!["N6UFT", "KJ6RK"]);
    let nf = "<QRZDatabase><Session><Error>Not found: XX1XX</Error></Session></QRZDatabase>";
    assert!(matches!(parse_qrz(nf), QrzAnswer::NotFound));
    let to = "<QRZDatabase><Session><Error>Session Timeout</Error></Session></QRZDatabase>";
    assert!(matches!(parse_qrz(to), QrzAnswer::SessionExpired));
}

#[test]
fn assemble_prefers_callbooks_and_sorts_timeline() {
    let call = rapport360_core::callsign::parse("K4SWL/P").unwrap();
    let pota = parse_pota(POTA).unwrap().unwrap();
    let qrz = SourceResult {
        source: Source::Qrz,
        profile: PartialProfile {
            name: Some("Thomas W.".into()),
            gridsquare: Some("EM85qn".into()),
            ..Default::default()
        },
        activities: Vec::new(),
        fetched_at: Utc::now(),
    };
    let cty = SourceResult {
        source: Source::CountryFile,
        profile: PartialProfile {
            country: Some("United States".into()),
            lat: Some(37.6),
            lon: Some(-91.87),
            ..Default::default()
        },
        activities: Vec::new(),
        fetched_at: Utc::now(),
    };
    let r = assemble(&call, vec![cty, pota, qrz], Vec::new());
    assert_eq!(r.base_call, "K4SWL");
    assert_eq!(r.profile.data.name.as_deref(), Some("Thomas W."));
    assert_eq!(r.profile.field_sources["name"], Source::Qrz);
    assert_eq!(r.profile.field_sources["country"], Source::CountryFile);
    assert!(!r.profile.position_is_approximate);
    assert!(r.profile.data.lat.unwrap() > 35.0 && r.profile.data.lat.unwrap() < 36.0);
    assert_eq!(r.last_activity().unwrap().kind, ActivityKind::PotaLogUpload);
    assert!(r.timeline.windows(2).all(|w| w[0].at >= w[1].at));
}

// --- engine behaviour with a fake source and an in-memory cache

type CacheEntry = (String, DateTime<Utc>, DateTime<Utc>);

#[derive(Default)]
struct MemCache(Mutex<HashMap<(String, String), CacheEntry>>);

impl Cache for MemCache {
    fn get(&self, source: &str, key: &str, allow_stale: bool) -> Option<(String, DateTime<Utc>)> {
        let map = self.0.lock().unwrap();
        let (payload, fetched, expires) = map.get(&(source.into(), key.into()))?;
        (allow_stale || *expires > Utc::now()).then(|| (payload.clone(), *fetched))
    }
    fn put(&self, source: &str, key: &str, payload: &str, ttl: chrono::Duration) {
        let now = Utc::now();
        self.0.lock().unwrap().insert(
            (source.into(), key.into()),
            (payload.into(), now, now + ttl),
        );
    }
}

struct Fake {
    calls: Arc<AtomicUsize>,
    fail: Arc<std::sync::atomic::AtomicBool>,
    ttl: chrono::Duration,
}

#[async_trait::async_trait]
impl Provider for Fake {
    fn source(&self) -> Source {
        Source::Pota
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        Some(self.ttl)
    }
    async fn fetch(
        &self,
        _call: &callsign::Callsign,
        _ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.fail.load(Ordering::SeqCst) {
            return Err(LookupError::Service("down".into()));
        }
        Ok(parse_pota(POTA).unwrap())
    }
}

fn config() -> LookupConfig {
    LookupConfig {
        aprs_key: None,
        qrz: None,
        hamqth: None,
        data_dir: std::env::temp_dir(),
        timeout: Duration::from_secs(2),
        offline: false,
    }
}

#[tokio::test]
async fn engine_caches_and_falls_back_to_stale_data() {
    let calls = Arc::new(AtomicUsize::new(0));
    let fail = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let cache: Arc<dyn Cache> = Arc::new(MemCache::default());
    let fake = |ttl| -> Vec<Box<dyn Provider>> {
        vec![Box::new(Fake {
            calls: calls.clone(),
            fail: fail.clone(),
            ttl,
        })]
    };

    let engine = Engine::with_providers(
        config(),
        Some(cache.clone()),
        fake(chrono::Duration::hours(1)),
    )
    .unwrap();
    let r = engine.lookup("k4swl").await;
    assert_eq!(r.sources[0].state, SourceState::Fresh);
    let r = engine.lookup("K4SWL/P").await; // same base call → cache
    assert_eq!(r.sources[0].state, SourceState::Cached);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // Expired entry + failing source → stale data is shown, marked as such.
    let engine = Engine::with_providers(
        config(),
        Some(cache.clone()),
        fake(chrono::Duration::seconds(-1)),
    )
    .unwrap();
    engine.lookup("W1AW").await; // stores an already expired entry
    fail.store(true, Ordering::SeqCst);
    let r = engine.lookup("W1AW").await;
    assert_eq!(r.sources[0].state, SourceState::Stale);
    assert_eq!(r.profile.data.name.as_deref(), Some("Thomas Witherspoon"));

    // Offline mode never calls the network.
    let before = calls.load(Ordering::SeqCst);
    let mut cfg = config();
    cfg.offline = true;
    let engine =
        Engine::with_providers(cfg, Some(cache), fake(chrono::Duration::seconds(-1))).unwrap();
    let r = engine.lookup("DL9ZZZ").await;
    assert_eq!(r.sources[0].state, SourceState::Failed);
    assert_eq!(calls.load(Ordering::SeqCst), before);
}

#[tokio::test]
async fn unconfigured_callbooks_are_reported() {
    let engine = Engine::with_providers(
        config(),
        None,
        vec![Box::new(Qrz::default()), Box::new(HamQth::default())],
    )
    .unwrap();
    let r = engine.lookup("DL1ABC").await;
    assert!(
        r.sources
            .iter()
            .all(|s| s.state == SourceState::NotConfigured)
    );
}

/// `cargo test -p rapport360-lookup -- --ignored --nocapture` (needs internet).
#[tokio::test]
#[ignore = "queries the real services"]
async fn live_lookup() {
    let mut cfg = config();
    cfg.data_dir = std::env::temp_dir().join("rapport360-live-test");
    cfg.timeout = Duration::from_secs(30);
    let engine = Engine::new(cfg, None).unwrap();
    let r = engine.lookup("K4SWL").await;
    for s in &r.sources {
        println!("{:?}: {:?} {:?}", s.source, s.state, s.message);
    }
    println!("profile: {:#?}", r.profile.data);
    for a in r.timeline.iter().take(5) {
        println!("{} {:?} {}", a.at, a.source, a.title);
    }
    assert!(r.profile.data.country.is_some());
}

#[test]
fn wwff_spots_for_a_station() {
    let json = r#"[{"id":1,"activator":"DL1ABC/P","frequency_khz":7144,"mode":"SSB","reference":"DLFF-0123","reference_name":"Schwarzwald","remarks":"","spotter":"DK9XX","latitude":null,"longitude":null,"spot_time":1796212800,"spot_time_formatted":"2026-12-02 12:00:00"},
                   {"id":2,"activator":"OE3XYZ","frequency_khz":14244.5,"mode":"SSB","reference":"OEFF-0001","spot_time":1796212000}]"#;
    let spots = crate::providers::parse_wwff_spots(json).unwrap();
    let r = crate::providers::wwff_activities(&spots, "DL1ABC").unwrap();
    assert_eq!(r.activities.len(), 1);
    let a = &r.activities[0];
    assert_eq!(a.reference.as_deref(), Some("DLFF-0123"));
    assert_eq!(a.freq_hz, Some(7_144_000));
    assert_eq!(a.band.as_deref(), Some("40m"));
    assert!(crate::providers::wwff_activities(&spots, "DK9XX").is_none());
}

#[test]
fn aprs_last_position() {
    let json = r#"{"command":"get","result":"ok","what":"loc","found":2,"entries":[
        {"name":"DL1ABC-9","type":"l","time":"1796212700","lasttime":"1796212800","lat":"48.70","lng":"8.13","comment":"mobil"},
        {"name":"DL1ABC","type":"l","time":"1796200000","lasttime":"1796200000","lat":"48.70","lng":"8.13"}]}"#;
    let r = crate::providers::parse_aprs(json).unwrap().unwrap();
    let a = &r.activities[0];
    assert!(a.title.starts_with("APRS DL1ABC-9 JN48"), "{}", a.title);
    assert!(a.title.ends_with("mobil"));
    let fail = r#"{"command":"get","result":"fail","description":"authentication failed"}"#;
    assert!(crate::providers::parse_aprs(fail).is_err());
    let none = r#"{"command":"get","result":"ok","what":"loc","found":0,"entries":[]}"#;
    assert!(crate::providers::parse_aprs(none).unwrap().is_none());
}
