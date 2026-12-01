//! Club Log: a single QSO goes to `realtime.php`, several at once as a file to
//! `putlogs.php`. Every request carries the account (e-mail, application
//! password), the station callsign and the application's API key. Club Log
//! blocks clients that keep sending bad logins, so an access error stops the
//! service immediately.

use rapport360_core::Qso;

use crate::{BatchError, Ctx, ItemResult};

const REALTIME: &str = "https://clublog.org/realtime.php";
const PUTLOGS: &str = "https://clublog.org/putlogs.php";

pub fn interpret_realtime(status: u16, body: &str) -> Result<ItemResult, BatchError> {
    let text = body.trim();
    let has = |w: &str| {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|t| t == w)
    };
    if status == 403 || text.starts_with("Login rejected") {
        return Err(BatchError::Account(format!(
            "Club Log refused access – check e-mail, application password, callsign and API key ({})",
            text.chars().take(120).collect::<String>()
        )));
    }
    if has("OK") || text.contains("Updated QSO") {
        return Ok(ItemResult::Sent(None));
    }
    if has("Dupe") {
        return Ok(ItemResult::Sent(Some("already in Club Log".into())));
    }
    if (500..600).contains(&status) {
        return Ok(ItemResult::Retry(format!("HTTP {status}")));
    }
    Ok(ItemResult::Rejected(text.chars().take(300).collect()))
}

pub async fn upload(ctx: &Ctx<'_>, qsos: &[Qso]) -> Result<Vec<ItemResult>, BatchError> {
    let creds = ctx
        .credentials
        .as_ref()
        .filter(|c| !c.username.is_empty() && !c.password.is_empty())
        .ok_or_else(|| {
            BatchError::Account("Club Log e-mail or application password missing".into())
        })?;
    let api = creds
        .extra
        .get("api_key")
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| BatchError::Account("Club Log API key missing".into()))?;

    // Club Log expects one upload per station callsign.
    let mut results = vec![ItemResult::Retry(String::new()); qsos.len()];
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, q) in qsos.iter().enumerate() {
        let call = q.station_callsign.clone().unwrap_or_default();
        match groups.iter_mut().find(|(c, _)| *c == call) {
            Some((_, idx)) => idx.push(i),
            None => groups.push((call, vec![i])),
        }
    }
    for (call, idx) in groups {
        if call.is_empty() {
            for i in idx {
                results[i] = ItemResult::Rejected("no station callsign in the QSO".into());
            }
            continue;
        }
        let batch: Vec<Qso> = idx.iter().map(|&i| qsos[i].clone()).collect();
        let records = crate::adif_records(&batch, |_, _| {});
        let text = crate::adif_text(&records);
        if batch.len() == 1 {
            let record = text
                .split_once("<EOH>")
                .map_or(text.as_str(), |(_, r)| r)
                .trim()
                .to_string();
            let form = [
                ("email", creds.username.as_str()),
                ("password", creds.password.as_str()),
                ("callsign", call.as_str()),
                ("adif", record.as_str()),
                ("api", api.as_str()),
            ];
            let resp = match ctx.http.post(REALTIME).form(&form).send().await {
                Ok(r) => r,
                Err(e) => {
                    results[idx[0]] = ItemResult::Retry(crate::transport_error(e).to_string());
                    continue;
                }
            };
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            results[idx[0]] = interpret_realtime(status, &body)?;
        } else {
            let part = reqwest::multipart::Part::text(text)
                .file_name("rapport360.adi")
                .mime_str("text/plain")
                .map_err(|e| BatchError::Unavailable(e.to_string()))?;
            let form = reqwest::multipart::Form::new()
                .text("email", creds.username.clone())
                .text("password", creds.password.clone())
                .text("callsign", call.clone())
                .text("api", api.clone())
                .part("file", part);
            let outcome = match ctx.http.post(PUTLOGS).multipart(form).send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let body = resp.text().await.unwrap_or_default();
                    if status == 403 || body.starts_with("Login rejected") {
                        return Err(BatchError::Account(format!(
                            "Club Log refused access ({})",
                            body.chars().take(120).collect::<String>()
                        )));
                    }
                    if status == 200 || body.to_ascii_lowercase().contains("accepted") {
                        ItemResult::Sent(None)
                    } else if (500..600).contains(&status) {
                        ItemResult::Retry(format!("HTTP {status}"))
                    } else {
                        ItemResult::Rejected(body.chars().take(300).collect())
                    }
                }
                Err(e) => ItemResult::Retry(crate::transport_error(e).to_string()),
            };
            for i in idx {
                results[i] = outcome.clone();
            }
        }
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realtime_answers() {
        assert_eq!(
            interpret_realtime(200, "OK").unwrap(),
            ItemResult::Sent(None)
        );
        assert!(matches!(
            interpret_realtime(200, "Dupe").unwrap(),
            ItemResult::Sent(Some(_))
        ));
        assert_eq!(
            interpret_realtime(200, "Updated QSO").unwrap(),
            ItemResult::Sent(None)
        );
        assert!(interpret_realtime(403, "Access denied").is_err());
        assert!(interpret_realtime(200, "Login rejected: bad password").is_err());
        assert!(matches!(
            interpret_realtime(503, "").unwrap(),
            ItemResult::Retry(_)
        ));
        assert!(matches!(
            interpret_realtime(400, "Invalid ADIF").unwrap(),
            ItemResult::Rejected(_)
        ));
        // "OK" must be a word, not part of another one.
        assert!(matches!(
            interpret_realtime(400, "TOKEN invalid").unwrap(),
            ItemResult::Rejected(_)
        ));
    }
}
