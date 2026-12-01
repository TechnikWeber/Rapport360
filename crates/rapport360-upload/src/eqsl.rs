//! eQSL.cc: one QSO per request to `importADIF.cfm`, the account in the ADIF
//! header (`EQSL_USER`, `EQSL_PSWD`). The answer is a short HTML text such as
//! "Result: 1 out of 1 records added".

use std::time::Duration;

use rapport360_core::Qso;

use crate::{BatchError, Ctx, ItemResult};

const URL: &str = "https://www.eqsl.cc/qslcard/importADIF.cfm";

/// What eQSL answered for one record.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Added,
    Duplicate,
    BadLogin,
    BadNickname,
    Rejected(String),
    Unknown(String),
}

pub fn interpret(body: &str) -> Answer {
    let text = strip_tags(body);
    let lower = text.to_ascii_lowercase();
    if lower.contains("no match on eqsl_user/eqsl_pswd") {
        Answer::BadLogin
    } else if lower.contains("no match on app_eqsl_qth_nickname") {
        Answer::BadNickname
    } else if lower.contains("bad record: duplicate") {
        Answer::Duplicate
    } else if lower.contains("result: 1 out of 1 records added") {
        Answer::Added
    } else if lower.contains("out of 1 records added")
        || lower.contains("bad record")
        || lower.contains("error:")
    {
        Answer::Rejected(text.chars().take(300).collect())
    } else {
        Answer::Unknown(text.chars().take(300).collect())
    }
}

fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn record_text(ctx: &Ctx<'_>, user: &str, password: &str, qso: &Qso) -> String {
    let mut fields: Vec<(&str, String)> = vec![
        ("QSO_DATE", qso.start.format("%Y%m%d").to_string()),
        ("TIME_ON", qso.start.format("%H%M").to_string()),
        ("CALL", qso.call.clone()),
        ("MODE", qso.mode.clone()),
    ];
    if let Some(s) = &qso.submode {
        fields.push(("SUBMODE", s.clone()));
    }
    if let Some(b) = &qso.band {
        fields.push(("BAND", b.clone()));
    }
    if let Some(r) = &qso.rst_sent {
        fields.push(("RST_SENT", r.clone()));
    }
    if let Some(p) = &qso.prop_mode {
        fields.push(("PROP_MODE", p.clone()));
    }
    if let Some(s) = &qso.sat_name {
        fields.push(("SAT_NAME", s.clone()));
    }
    if let Some(n) = ctx
        .settings
        .qth_nickname
        .as_ref()
        .filter(|n| !n.trim().is_empty())
    {
        fields.push(("APP_EQSL_QTH_NICKNAME", n.trim().to_string()));
    }
    let mut out = String::from("Rapport360 upload ");
    let mut push = |name: &str, value: &str| {
        let value = rapport360_adif::transliterate(value);
        out.push_str(&format!("<{name}:{}>{value} ", value.chars().count()));
    };
    push("ADIF_VER", "3.1.8");
    push("EQSL_USER", user);
    push("EQSL_PSWD", password);
    out.push_str("<EOH> ");
    for (name, value) in &fields {
        out.push_str(&format!("<{name}:{}>{value} ", value.chars().count()));
    }
    out.push_str("<EOR>");
    out
}

pub async fn upload(ctx: &Ctx<'_>, qsos: &[Qso]) -> Result<Vec<ItemResult>, BatchError> {
    let creds = ctx
        .credentials
        .as_ref()
        .filter(|c| !c.username.is_empty() && !c.password.is_empty())
        .ok_or_else(|| BatchError::Account("eQSL username or password missing".into()))?;
    let mut results = Vec::with_capacity(qsos.len());
    for (i, qso) in qsos.iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        let adif = record_text(ctx, &creds.username, &creds.password, qso);
        let resp = match ctx.http.get(URL).query(&[("ADIFData", adif)]).send().await {
            Ok(r) => r,
            Err(e) => {
                // Network trouble: everything not done yet waits for the next run.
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
        results.push(match interpret(&body) {
            Answer::Added => ItemResult::Sent(None),
            Answer::Duplicate => ItemResult::Sent(Some("already at eQSL".into())),
            Answer::BadLogin => {
                return Err(BatchError::Account(
                    "eQSL: wrong username or password".into(),
                ));
            }
            Answer::BadNickname => {
                return Err(BatchError::Account(
                    "eQSL: the QTH nickname does not exist in this account".into(),
                ));
            }
            Answer::Rejected(reason) => ItemResult::Rejected(reason),
            Answer::Unknown(text) => ItemResult::Retry(format!("unexpected answer: {text}")),
        });
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        assert_eq!(
            interpret("<html><body>Result: 1 out of 1 records added<br></body></html>"),
            Answer::Added
        );
        assert_eq!(
            interpret("Warning: Y=2026 Bad record: Duplicate<br>Result: 0 out of 1 records added"),
            Answer::Duplicate
        );
        assert_eq!(
            interpret("Error: No match on eQSL_User/eQSL_Pswd"),
            Answer::BadLogin
        );
        assert_eq!(
            interpret("Error: No match on APP_EQSL_QTH_NICKNAME"),
            Answer::BadNickname
        );
        assert!(matches!(
            interpret("Result: 0 out of 1 records added"),
            Answer::Rejected(_)
        ));
        assert!(matches!(
            interpret("<html>maintenance</html>"),
            Answer::Unknown(_)
        ));
    }
}
