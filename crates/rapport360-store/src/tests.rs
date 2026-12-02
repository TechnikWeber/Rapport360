use super::*;
use chrono::TimeZone;
use rapport360_core::QsoDraft;

fn at(h: u32, m: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, h, m, 0).unwrap()
}

fn qso(call: &str, band: &str, mode: &str, start: DateTime<Utc>, grid: Option<&str>) -> Qso {
    let (q, _) = QsoDraft {
        call: call.into(),
        band: Some(band.into()),
        mode: Some(mode.into()),
        gridsquare: grid.map(str::to_string),
        start: Some(start),
        ..Default::default()
    }
    .into_qso(None, start)
    .unwrap();
    q
}

#[test]
fn insert_update_delete_and_undo() {
    let mut s = Store::open_in_memory().unwrap();
    let mut q = qso("DL1ABC", "40m", "SSB", at(12, 0), None);
    s.insert_qso(&q).unwrap();
    assert_eq!(s.count().unwrap(), 1);

    q.name = Some("Hans".into());
    s.update_qso(&q).unwrap();
    assert_eq!(
        s.get_qso(q.id).unwrap().unwrap().name.as_deref(),
        Some("Hans")
    );

    s.delete_qso(q.id).unwrap();
    assert_eq!(s.count().unwrap(), 0);

    // undo delete → back, undo update → name gone, undo insert → removed
    assert_eq!(s.undo().unwrap().unwrap().op, "delete");
    assert_eq!(s.count().unwrap(), 1);
    assert_eq!(s.undo().unwrap().unwrap().op, "update");
    assert_eq!(s.get_qso(q.id).unwrap().unwrap().name, None);
    assert_eq!(s.undo().unwrap().unwrap().op, "insert");
    assert_eq!(s.count().unwrap(), 0);
    assert!(s.undo().unwrap().is_none());
}

#[test]
fn shared_history_groups_portable_calls() {
    let mut s = Store::open_in_memory().unwrap();
    s.insert_qso(&qso("DL1ABC", "40m", "SSB", at(10, 0), None))
        .unwrap();
    s.insert_qso(&qso("DL1ABC/P", "20m", "CW", at(11, 0), None))
        .unwrap();
    s.insert_qso(&qso("OK1RR", "20m", "CW", at(11, 30), None))
        .unwrap();
    let h = s.history("dl1abc/p", 10).unwrap();
    assert_eq!(h.qso_count, 2);
    assert_eq!(h.last, Some(at(11, 0)));
    assert_eq!(h.first, Some(at(10, 0)));
    assert_eq!(h.slots, vec!["20m CW".to_string(), "40m LSB".to_string()]);
    assert_eq!(h.qsos[0].call, "DL1ABC/P");
}

#[test]
fn neighbors_and_dok() {
    let mut s = Store::open_in_memory().unwrap();
    let mut a = qso("DL4XX", "40m", "SSB", at(9, 0), Some("JN48KG"));
    a.dok = Some("P05".into());
    s.insert_qso(&a).unwrap();
    s.insert_qso(&qso("DL5YY", "40m", "SSB", at(9, 30), Some("JN48KF")))
        .unwrap();
    s.insert_qso(&qso("W1AW", "20m", "CW", at(10, 0), Some("FN31PR")))
        .unwrap();
    let mut b = qso("DK7ZZ", "80m", "SSB", at(10, 30), Some("JO62QM"));
    b.dok = Some("P05".into());
    s.insert_qso(&b).unwrap();

    let center = parse_locator("JN48KF").unwrap().center();
    let near = s.neighbors(center, 50.0, "DL5YY", 10).unwrap();
    assert_eq!(near.len(), 1);
    assert_eq!(near[0].call, "DL4XX");
    assert!(near[0].distance_km < 10.0);
    assert_eq!(
        s.same_dok("p05", "DL4XX", 10).unwrap(),
        vec!["DK7ZZ".to_string()]
    );
}

#[test]
fn import_export_round_trip_with_duplicates() {
    let mut s = Store::open_in_memory().unwrap();
    let adi = "header<EOH>\
        <CALL:6>DL1ABC<QSO_DATE:8>20261201<TIME_ON:4>1200<BAND:3>40m<MODE:3>SSB<EOR>\
        <CALL:5>OK1RR<QSO_DATE:8>20261201<TIME_ON:4>1210<FREQ:6>14.025<MODE:2>CW<EOR>\
        <CALL:4>W1AW<QSO_DATE:8>2026120<TIME_ON:4>1220<BAND:3>20m<MODE:2>CW<EOR>\
        <CALL:6>DL1ABC<QSO_DATE:8>20261201<TIME_ON:4>1202<BAND:3>40m<MODE:3>SSB<EOR>";
    let opts = ImportOptions {
        station: Some(StationProfile::new("Home", "DK9XX")),
        skip_duplicates: true,
    };
    let r = s.import_adif(adi.as_bytes(), &opts).unwrap();
    assert_eq!(r.records, 4);
    assert_eq!(r.imported, 2);
    assert_eq!(r.rejected.len(), 1); // invalid date
    assert_eq!(r.rejected[0].0, 2);
    assert_eq!(r.duplicates, 1); // the 4th record repeats the 1st within the same file
    assert_eq!(s.count().unwrap(), 2);

    // Re-importing the export changes nothing: ids are carried in APP_RAPPORT360_QSO_ID.
    let exported = s.export_adif(Charset::AsciiTransliterate).unwrap();
    let r2 = s.import_adif(exported.as_bytes(), &opts).unwrap();
    assert_eq!((r2.imported, r2.duplicates), (0, 2));
    assert!(exported.contains("<STATION_CALLSIGN:5>DK9XX"));

    // A second copy of the original file is recognised by call/band/mode/time.
    let r3 = s.import_adif(adi.as_bytes(), &opts).unwrap();
    assert_eq!((r3.imported, r3.duplicates), (0, 3));
}

#[test]
fn station_profiles_settings_and_cache() {
    let mut s = Store::open_in_memory().unwrap();
    let home = StationProfile::new("Home", "DK9XX");
    let portable = StationProfile::new("Portable", "DK9XX/P");
    s.save_station(&home, true).unwrap();
    s.save_station(&portable, false).unwrap();
    assert_eq!(s.default_station().unwrap().unwrap().name, "Home");
    s.save_station(&portable, true).unwrap();
    assert_eq!(s.default_station().unwrap().unwrap().name, "Portable");
    assert_eq!(s.stations().unwrap().len(), 2);

    s.set_setting("language", "de").unwrap();
    assert_eq!(s.setting("language").unwrap().as_deref(), Some("de"));

    s.cache_put("pota", "DL1ABC", "{}", Duration::hours(1))
        .unwrap();
    assert!(s.cache_get("pota", "DL1ABC", false).unwrap().is_some());
    s.cache_put("pota", "OLD", "{}", Duration::hours(-1))
        .unwrap();
    assert!(s.cache_get("pota", "OLD", false).unwrap().is_none());
    assert!(s.cache_get("pota", "OLD", true).unwrap().is_some());
}

#[test]
fn file_database_survives_reopen_and_backup() {
    let dir = std::env::temp_dir().join(format!("r360-test-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log.sqlite");
    let device;
    {
        let mut s = Store::open(&path).unwrap();
        device = s.device_id().to_string();
        s.insert_qso(&qso("DL1ABC", "40m", "SSB", at(12, 0), None))
            .unwrap();
        s.backup_to(&dir.join("backup.sqlite")).unwrap();
    }
    let s = Store::open(&path).unwrap();
    assert_eq!(s.device_id(), device);
    assert_eq!(s.count().unwrap(), 1);
    let b = Store::open(&dir.join("backup.sqlite")).unwrap();
    assert_eq!(b.count().unwrap(), 1);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn upload_queue_lifecycle() {
    let mut s = Store::open_in_memory().unwrap();
    let a = qso("DL1ABC", "40m", "SSB", at(10, 0), None);
    let b = qso("OK1RR", "20m", "CW", at(11, 0), None);
    s.insert_qso(&a).unwrap();
    s.insert_qso(&b).unwrap();

    assert_eq!(s.enqueue("qrz", &[a.id]).unwrap(), 1);
    assert_eq!(s.enqueue("qrz", &[a.id]).unwrap(), 0); // already queued
    assert_eq!(
        s.enqueue_backlog("qrz", "QRZCOM_QSO_UPLOAD_STATUS")
            .unwrap(),
        1
    );
    let now = Utc::now();
    assert_eq!(s.due("qrz", now, 10).unwrap(), vec![a.id, b.id]);

    s.mark_sent("qrz", a.id, None).unwrap();
    s.mark_retry("qrz", b.id, "timeout").unwrap();
    // b waits for its retry delay now
    assert!(s.due("qrz", now, 10).unwrap().is_empty());
    let c = s.queue_counts("qrz").unwrap();
    assert_eq!((c.pending, c.retrying, c.sent, c.failed), (1, 1, 1, 0));
    assert_eq!(c.last_error.as_deref(), Some("timeout"));
    assert!(c.next_attempt.unwrap() > now);

    s.mark_failed("qrz", b.id, "wrong API key").unwrap();
    let f = s.queue_failures("qrz", 10).unwrap();
    assert_eq!(
        (f[0].call.as_str(), f[0].error.as_str()),
        ("OK1RR", "wrong API key")
    );
    assert_eq!(s.retry_now("qrz").unwrap(), 1);
    assert_eq!(s.due("qrz", Utc::now(), 10).unwrap(), vec![b.id]);

    // service fields are stored but not part of undo
    assert!(
        s.set_service_fields(a.id, &[("QRZCOM_QSO_UPLOAD_STATUS", "Y".into())])
            .unwrap()
    );
    assert_eq!(
        s.get_qso(a.id)
            .unwrap()
            .unwrap()
            .extra
            .get("QRZCOM_QSO_UPLOAD_STATUS")
            .map(String::as_str),
        Some("Y")
    );
    assert_eq!(s.undo().unwrap().unwrap().call, "OK1RR"); // the last *user* action: insert of b
    assert_eq!(backoff(1), Duration::minutes(1));
    assert_eq!(backoff(9), Duration::hours(12));
}

#[test]
fn worked_calls_and_confirmation_match() {
    let mut s = Store::open_in_memory().unwrap();
    let mut a = qso("DL1ABC/P", "40m", "SSB", at(10, 0), None);
    a.name = Some("Hans".into());
    s.insert_qso(&a).unwrap();
    s.insert_qso(&qso("DL1ABC", "20m", "CW", at(12, 0), None))
        .unwrap();
    let worked = s.worked_calls().unwrap();
    assert_eq!(worked.len(), 1);
    assert_eq!(
        (worked[0].call.as_str(), worked[0].qso_count),
        ("DL1ABC", 2)
    );
    assert_eq!(worked[0].last, Some(at(12, 0)));

    use rapport360_core::mode::ModeCategory;
    let m = s
        .find_confirmation_match("DL1ABC", at(10, 7), Some("40m"), ModeCategory::Phone)
        .unwrap()
        .unwrap();
    assert_eq!(m.id, a.id);
    assert!(
        s.find_confirmation_match("DL1ABC", at(10, 7), Some("40m"), ModeCategory::Cw)
            .unwrap()
            .is_none()
    );
}

#[test]
fn import_keeps_and_merges_upload_states() {
    let mut s = Store::open_in_memory().unwrap();
    let opts = ImportOptions {
        station: None,
        skip_duplicates: true,
    };
    // From another logger: one QSO at LoTW and confirmed there (sent flag missing), one at Club Log.
    let log = "<EOH>\n<CALL:6>DL1ABC<QSO_DATE:8>20261201<TIME_ON:4>1200<BAND:3>20m<MODE:3>SSB<LOTW_QSL_RCVD:1>y<eor>\n\
               <CALL:6>OE3XYZ<QSO_DATE:8>20261201<TIME_ON:4>1210<BAND:3>40m<MODE:2>CW<CLUBLOG_QSO_UPLOAD_STATUS:1>Y<eor>\n";
    let r = s.import_adif(log.as_bytes(), &opts).unwrap();
    assert_eq!(r.imported, 2);
    assert_eq!(r.already_uploaded.get("LOTW_QSL_SENT"), Some(&1));
    assert_eq!(
        r.already_uploaded.get("CLUBLOG_QSO_UPLOAD_STATUS"),
        Some(&1)
    );
    // nothing to upload to LoTW for the confirmed one
    assert_eq!(s.enqueue_backlog("lotw", "LOTW_QSL_SENT").unwrap(), 1);

    // A LoTW report afterwards: the duplicate brings the confirmation into the log.
    let report = "<EOH>\n<CALL:6>OE3XYZ<QSO_DATE:8>20261201<TIME_ON:6>121000<BAND:3>40M<MODE:2>CW<LOTW_QSL_SENT:1>Y<LOTW_QSL_RCVD:1>Y<LOTW_QSLRDATE:8>20261202<eor>\n";
    let r2 = s.import_adif(report.as_bytes(), &opts).unwrap();
    assert_eq!((r2.imported, r2.duplicates, r2.merged), (0, 1, 1));
    let oe = s
        .recent(10)
        .unwrap()
        .into_iter()
        .find(|q| q.call == "OE3XYZ")
        .unwrap();
    assert_eq!(oe.extra.get("LOTW_QSL_RCVD").map(String::as_str), Some("Y"));
    assert_eq!(
        oe.extra.get("LOTW_QSLRDATE").map(String::as_str),
        Some("20261202")
    );
    assert_eq!(
        oe.extra
            .get("CLUBLOG_QSO_UPLOAD_STATUS")
            .map(String::as_str),
        Some("Y")
    );
}
