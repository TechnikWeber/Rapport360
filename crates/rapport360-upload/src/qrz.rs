//! QRZ.com Logbook API: `POST https://logbook.qrz.com/api` with the logbook's
//! API key, `ACTION=INSERT` and one ADIF record. Answers are form-encoded,
//! e.g. `RESULT=OK&LOGID=123&COUNT=1` or `RESULT=FAIL&REASON=…`.

use std::collections::HashMap;
use std::time::Duration;

use rapport360_core::Qso;

use crate::{BatchError, Ctx, ItemResult};

const URL: &str = "https://logbook.qrz.com/api";

fn parse_answer(body: &str) -> HashMap<String, String> {
    body.trim()
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.trim().to_ascii_uppercase(), decode(v)))
        .collect()
}

fn decode(v: &str) -> String {
    let bytes = v.replace('+', " ");
    let mut out = Vec::with_capacity(bytes.len());
    let b = bytes.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&bytes[i + 1..i + 3], 16) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Outcome of one INSERT.
pub fn interpret(body: &str) -> Result<ItemResult, BatchError> {
    let a = parse_answer(body);
    let result = a.get("RESULT").map(String::as_str).unwrap_or("");
    let status = a.get("STATUS").map(String::as_str).unwrap_or("");
    let reason = a.get("REASON").cloned().unwrap_or_default();
    if result == "AUTH"
        || status == "AUTH"
        || reason.to_ascii_lowercase().contains("invalid api key")
    {
        return Err(BatchError::Account(format!(
            "QRZ.com: API key not accepted{}",
            if reason.is_empty() {
                String::new()
            } else {
                format!(" ({reason})")
            }
        )));
    }
    Ok(match result {
        "OK" | "REPLACE" => ItemResult::Sent(None),
        _ if reason.to_ascii_lowercase().contains("duplicate") => {
            ItemResult::Sent(Some("already in the QRZ.com logbook".into()))
        }
        "FAIL" => ItemResult::Rejected(if reason.is_empty() {
            "rejected".into()
        } else {
            reason
        }),
        _ => ItemResult::Retry(format!(
            "unexpected answer: {}",
            body.chars().take(200).collect::<String>()
        )),
    })
}

pub async fn upload(ctx: &Ctx<'_>, qsos: &[Qso]) -> Result<Vec<ItemResult>, BatchError> {
    let key = ctx
        .credentials
        .as_ref()
        .map(|c| c.password.trim().to_string())
        .filter(|k| !k.is_empty())
        .ok_or_else(|| BatchError::Account("QRZ.com logbook API key missing".into()))?;
    let records = crate::adif_records(qsos, |_, _| {});
    let mut results = Vec::with_capacity(qsos.len());
    for (i, rec) in records.iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        // Only the record itself, without file header.
        let text = crate::adif_text(std::slice::from_ref(rec));
        let record = text
            .split_once("<EOH>")
            .map_or(text.as_str(), |(_, r)| r)
            .trim()
            .to_string();
        let form = [
            ("KEY", key.as_str()),
            ("ACTION", "INSERT"),
            // A QSO that is there already is replaced, so corrections reach QRZ.com.
            ("OPTION", "REPLACE"),
            ("ADIF", record.as_str()),
        ];
        let resp = match ctx.http.post(URL).form(&form).send().await {
            Ok(r) => r,
            Err(e) => {
                let err = crate::transport_error(e).to_string();
                results.extend((i..qsos.len()).map(|_| ItemResult::Retry(err.clone())));
                return Ok(results);
            }
        };
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            let err = crate::status_error(status, &body);
            if let BatchError::Account(_) = err {
                return Err(err);
            }
            results.extend((i..qsos.len()).map(|_| ItemResult::Retry(err.to_string())));
            return Ok(results);
        }
        results.push(interpret(&body)?);
    }
    Ok(results)
}

/// Checks a logbook API key (`ACTION=STATUS`); returns the logbook's callsign.
pub async fn check_key(http: &reqwest::Client, key: &str) -> Result<String, BatchError> {
    let resp = http
        .post(URL)
        .form(&[("KEY", key), ("ACTION", "STATUS")])
        .send()
        .await
        .map_err(crate::transport_error)?;
    let body = resp.text().await.map_err(crate::transport_error)?;
    let a = parse_answer(&body);
    match a.get("RESULT").map(String::as_str) {
        Some("OK") => Ok(a.get("CALLSIGN").cloned().unwrap_or_default()),
        _ => Err(BatchError::Account(
            a.get("REASON")
                .cloned()
                .unwrap_or_else(|| "API key not accepted".into()),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        assert_eq!(
            interpret("RESULT=OK&LOGID=130877825&COUNT=1").unwrap(),
            ItemResult::Sent(None)
        );
        assert!(matches!(
            interpret(
                "STATUS=FAIL&RESULT=FAIL&REASON=Unable to add QSO to database: duplicate&EXTENDED="
            )
            .unwrap(),
            ItemResult::Sent(Some(_))
        ));
        assert_eq!(
            interpret("RESULT=FAIL&REASON=missing+band").unwrap(),
            ItemResult::Rejected("missing band".into())
        );
        assert!(interpret("RESULT=AUTH&REASON=invalid api key").is_err());
        assert!(matches!(interpret("<html>").unwrap(), ItemResult::Retry(_)));
        assert_eq!(decode("a%20b%26c"), "a b&c");
    }
}
