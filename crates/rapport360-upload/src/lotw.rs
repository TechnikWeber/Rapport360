//! Logbook of The World: signing and uploading with ARRL's TQSL program,
//! downloading confirmations with the LoTW website account.
//!
//! TQSL holds the user's certificate and station locations; Rapport360 only
//! calls it in batch mode (`tqsl -q -d -a compliant -u -l LOCATION file.adi`)
//! and interprets its documented status codes.

use std::path::PathBuf;
use std::time::Duration;

use chrono::NaiveDate;
use rapport360_adif::Record;
use rapport360_core::Qso;
use serde::{Deserialize, Serialize};

use crate::{BatchError, Ctx, ItemResult};

/// Finds the `tqsl` program: the configured path, the `PATH`, then the
/// standard install locations of Windows and macOS.
pub fn find_tqsl(configured: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = configured.map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let exe = if cfg!(windows) { "tqsl.exe" } else { "tqsl" };
    if let Some(paths) = std::env::var_os("PATH") {
        if let Some(p) = std::env::split_paths(&paths)
            .map(|d| d.join(exe))
            .find(|p| p.is_file())
        {
            return Some(p);
        }
    }
    let candidates: &[&str] = if cfg!(windows) {
        &[
            r"C:\Program Files (x86)\TrustedQSL\tqsl.exe",
            r"C:\Program Files\TrustedQSL\tqsl.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "/Applications/TrustedQSL/tqsl.app/Contents/MacOS/tqsl",
            "/Applications/tqsl.app/Contents/MacOS/tqsl",
        ]
    } else {
        &["/usr/bin/tqsl", "/usr/local/bin/tqsl"]
    };
    candidates.iter().map(PathBuf::from).find(|p| p.is_file())
}

/// Where TQSL keeps its station locations.
fn station_data_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        out.push(
            PathBuf::from(appdata)
                .join("TrustedQSL")
                .join("station_data"),
        );
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        out.push(home.join(".tqsl").join("station_data"));
        out.push(home.join("Library/Application Support/TrustedQSL/station_data"));
    }
    out
}

/// Names of the station locations defined in TQSL.
pub fn station_locations() -> Vec<StationLocation> {
    station_data_paths()
        .into_iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .flat_map(|xml| parse_station_data(&xml))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationLocation {
    pub name: String,
    pub call: Option<String>,
    pub grid: Option<String>,
}

pub fn parse_station_data(xml: &str) -> Vec<StationLocation> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<StationData") {
        let after = &rest[start..];
        let Some(end) = after.find("</StationData>") else {
            break;
        };
        let block = &after[..end];
        let name = rapport360_lookup::xml::tags_with_attributes(block, "StationData")
            .into_iter()
            .next()
            .and_then(|a| a.get("name").cloned());
        if let Some(name) = name {
            out.push(StationLocation {
                name,
                call: rapport360_lookup::xml::child_text(block, "CALL"),
                grid: rapport360_lookup::xml::child_text(block, "GRIDSQUARE"),
            });
        }
        rest = &after[end..];
    }
    out
}

/// What a TQSL status code means for the uploaded QSOs.
pub fn interpret_status(code: Option<i32>, stderr: &str) -> Result<Option<String>, BatchError> {
    let detail = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string();
    match code {
        Some(0) => Ok(None),
        Some(8) => Ok(Some(
            "already at LoTW (duplicates) or outside the date range".into(),
        )),
        Some(9) => Ok(Some("partly duplicates at LoTW".into())),
        Some(11) => Err(BatchError::Unavailable("LoTW not reachable".into())),
        Some(3) => Err(BatchError::Unavailable(format!(
            "unexpected answer from LoTW: {detail}"
        ))),
        Some(2) => Err(BatchError::Account(format!(
            "LoTW rejected the log: {detail}"
        ))),
        Some(1) => Err(BatchError::Account(
            "TQSL was cancelled (certificate password dialog?)".into(),
        )),
        Some(4) | Some(5) => Err(BatchError::Account(format!(
            "TQSL error – check certificate and station location: {detail}"
        ))),
        Some(6) | Some(7) => Err(BatchError::Unavailable(format!(
            "TQSL could not access the file: {detail}"
        ))),
        Some(10) => Err(BatchError::Account(format!("TQSL command error: {detail}"))),
        Some(c) => Err(BatchError::Unavailable(format!(
            "TQSL ended with status {c}: {detail}"
        ))),
        None => Err(BatchError::Unavailable("TQSL was stopped".into())),
    }
}

pub async fn upload(ctx: &Ctx<'_>, qsos: &[Qso]) -> Result<Vec<ItemResult>, BatchError> {
    let tqsl = find_tqsl(ctx.settings.tqsl_path.as_deref()).ok_or_else(|| {
        BatchError::Account("TQSL not found – install TrustedQSL from the ARRL".into())
    })?;
    let location = ctx
        .settings
        .station_location
        .clone()
        .filter(|l| !l.trim().is_empty())
        .ok_or_else(|| BatchError::Account("no TQSL station location selected".into()))?;

    let records = crate::adif_records(qsos, |_, _| {});
    let text = crate::adif_text(&records);
    std::fs::create_dir_all(&ctx.temp_dir).map_err(|e| BatchError::Unavailable(e.to_string()))?;
    let file = ctx
        .temp_dir
        .join(format!("lotw-{}.adi", uuid::Uuid::now_v7()));
    std::fs::write(&file, text).map_err(|e| BatchError::Unavailable(e.to_string()))?;

    let mut cmd = tokio::process::Command::new(&tqsl);
    cmd.args(["-q", "-d", "-a", "compliant", "-u", "-l", &location]);
    if let Some(pw) = ctx
        .credentials
        .as_ref()
        .and_then(|c| c.extra.get("certificate_password"))
        .filter(|p| !p.is_empty())
    {
        cmd.args(["-p", pw]);
    }
    cmd.arg(&file);
    cmd.stdin(std::process::Stdio::null());
    cmd.kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(600), cmd.output()).await;
    let _ = std::fs::remove_file(&file);
    let output = match output {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => {
            return Err(BatchError::Account(format!(
                "TQSL could not be started: {e}"
            )));
        }
        Err(_) => {
            return Err(BatchError::Unavailable(
                "TQSL did not finish within 10 minutes".into(),
            ));
        }
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    let code = output.status.code().or_else(|| final_status_code(&stderr));
    let note = interpret_status(code, &stderr)?;
    Ok(vec![ItemResult::Sent(note); qsos.len()])
}

/// The code in TQSL's last status line: `… Final Status: Success (0)`.
fn final_status_code(stderr: &str) -> Option<i32> {
    let line = stderr.lines().rev().find(|l| l.contains("Final Status"))?;
    let open = line.rfind('(')?;
    let close = line.rfind(')')?;
    line.get(open + 1..close)?.trim().parse().ok()
}

/// Confirmations from LoTW (login with the LoTW website account).
pub async fn download_confirmations(
    http: &reqwest::Client,
    username: &str,
    password: &str,
    since: Option<NaiveDate>,
) -> Result<Vec<Record>, BatchError> {
    let since = since
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(1945, 1, 1).unwrap_or_default())
        .format("%Y-%m-%d")
        .to_string();
    let resp = http
        .get("https://lotw.arrl.org/lotwuser/lotwreport.adi")
        .query(&[
            ("login", username),
            ("password", password),
            ("qso_query", "1"),
            ("qso_qsl", "yes"),
            ("qso_qsldetail", "yes"),
            ("qso_qslsince", since.as_str()),
        ])
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(crate::transport_error)?;
    let status = resp.status();
    let body = resp.bytes().await.map_err(crate::transport_error)?;
    if !status.is_success() {
        return Err(crate::status_error(status, &String::from_utf8_lossy(&body)));
    }
    let text = String::from_utf8_lossy(&body);
    if !text.to_ascii_lowercase().contains("<eoh>") {
        let lower = text.to_ascii_lowercase();
        return Err(if lower.contains("password") || lower.contains("login") {
            BatchError::Account("LoTW login failed (website username/password)".into())
        } else {
            BatchError::Unavailable("unexpected answer from LoTW".into())
        });
    }
    Ok(rapport360_adif::read_adi(&body).records)
}

/// TQSL found and its locations, for the settings screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TqslInfo {
    pub path: Option<String>,
    pub locations: Vec<StationLocation>,
}

pub fn tqsl_info(configured: Option<&str>) -> TqslInfo {
    TqslInfo {
        path: find_tqsl(configured).map(|p| p.display().to_string()),
        locations: station_locations(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn station_locations_from_tqsl_file() {
        let xml = r#"<?xml version="1.0"?>
<StationDataFile>
  <StationData name="Home">
    <CALL>DL4PW</CALL>
    <DXCC>230</DXCC>
    <GRIDSQUARE>JN48</GRIDSQUARE>
  </StationData>
  <StationData name="Portable &amp; SOTA">
    <CALL>DL4PW/P</CALL>
  </StationData>
</StationDataFile>"#;
        let locs = parse_station_data(xml);
        assert_eq!(locs.len(), 2);
        assert_eq!(locs[0].name, "Home");
        assert_eq!(locs[0].grid.as_deref(), Some("JN48"));
        assert_eq!(locs[1].name, "Portable & SOTA");
        assert_eq!(locs[1].call.as_deref(), Some("DL4PW/P"));
    }

    #[test]
    fn status_codes() {
        assert_eq!(interpret_status(Some(0), ""), Ok(None));
        assert!(interpret_status(Some(8), "").unwrap().is_some());
        assert!(matches!(
            interpret_status(Some(11), ""),
            Err(BatchError::Unavailable(_))
        ));
        assert!(matches!(
            interpret_status(Some(2), "x"),
            Err(BatchError::Account(_))
        ));
        assert!(matches!(
            interpret_status(None, ""),
            Err(BatchError::Unavailable(_))
        ));
        assert_eq!(
            final_status_code("10:01:02 AM Final Status: Success (0)\n"),
            Some(0)
        );
        assert_eq!(
            final_status_code("Final Status: No QSOs were processed (8)"),
            Some(8)
        );
    }
}
