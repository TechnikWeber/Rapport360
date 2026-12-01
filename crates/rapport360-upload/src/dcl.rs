//! DARC Community Logbook (DCL).
//!
//! Access works with a token that DCL hands out after logging in with the DARC
//! account: the browser is sent to `get-token?wohin=<return address>` and comes
//! back with `?token=…&sig=…`. Rapport360 receives that on a short-lived local
//! address, so nothing has to be copied by hand (pasting the token works too).
//! Logs are uploaded as JSON `{ "key": token, "adif": "…" }`.

use std::time::Duration;

use rapport360_core::Qso;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::{BatchError, Ctx, ItemResult};

const API: &str = "https://api.dcl.darc.de/api/v1";

pub async fn upload(ctx: &Ctx<'_>, qsos: &[Qso]) -> Result<Vec<ItemResult>, BatchError> {
    let token = ctx
        .credentials
        .as_ref()
        .map(|c| c.password.trim().to_string())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| BatchError::Account("not connected to DCL".into()))?;
    let records = crate::adif_records(qsos, |_, _| {});
    let adif = crate::adif_text(&records);
    let resp = ctx
        .http
        .post(format!("{API}/adif-import"))
        .header(reqwest::header::ACCEPT, "application/json")
        .json(&serde_json::json!({ "key": token, "adif": adif }))
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(crate::transport_error)?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if status.is_success() {
        return Ok(vec![ItemResult::Sent(None); qsos.len()]);
    }
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(BatchError::Account(
            "DCL did not accept the token – connect again".into(),
        ));
    }
    if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(BatchError::Unavailable(format!("DCL: HTTP {status}")));
    }
    let reason: String = body.chars().take(300).collect();
    Ok(vec![
        ItemResult::Rejected(format!(
            "DCL: HTTP {status} {reason}"
        ));
        qsos.len()
    ])
}

/// Callsigns a token is valid for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenInfo {
    pub callsigns: Vec<String>,
}

pub async fn token_info(http: &reqwest::Client, token: &str) -> Result<TokenInfo, BatchError> {
    let resp = http
        .get(format!("{API}/get-userinfo/{token}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(crate::transport_error)?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(crate::status_error(status, &body));
    }
    let v: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| BatchError::Account("DCL: token not accepted".into()))?;
    let callsigns = v
        .get("Callsigns")
        .and_then(|c| c.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|c| {
                    c.get("Callsign")
                        .or_else(|| c.get("callsign"))
                        .and_then(|s| s.as_str())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(TokenInfo { callsigns })
}

/// Starts the DCL login: returns the address to open in the browser and a
/// future that resolves with the token once DCL sends the browser back.
pub async fn begin_login() -> std::io::Result<(String, tokio::task::JoinHandle<Option<String>>)> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let back = format!("http://127.0.0.1:{port}/dcl");
    let url = format!("{API}/get-token?wohin={}", urlencode(&back));
    let task = tokio::spawn(async move {
        let wait = tokio::time::timeout(Duration::from_secs(600), accept_token(listener));
        wait.await.ok().flatten()
    });
    Ok((url, task))
}

async fn accept_token(listener: TcpListener) -> Option<String> {
    loop {
        let (mut stream, _) = listener.accept().await.ok()?;
        let mut buf = vec![0u8; 8192];
        let n = stream.read(&mut buf).await.ok()?;
        let request = String::from_utf8_lossy(&buf[..n]);
        let target = request
            .lines()
            .next()?
            .split_whitespace()
            .nth(1)?
            .to_string();
        let token = query_param(&target, "token");
        let page = if token.is_some() {
            "<h1>Rapport360</h1><p>Mit DCL verbunden – du kannst dieses Fenster schließen.<br>Connected to DCL – you can close this window.</p>"
        } else {
            "<h1>Rapport360</h1><p>Kein Token erhalten. / No token received.</p>"
        };
        let html = format!("<!doctype html><meta charset=utf-8><title>Rapport360</title>{page}");
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
            html.len()
        );
        let _ = stream.write_all(response.as_bytes()).await;
        if token.is_some() {
            return token;
        }
    }
}

fn query_param(target: &str, name: &str) -> Option<String> {
    let query = target.split_once('?')?.1;
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| urldecode(v))
        .filter(|v| !v.is_empty())
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn urldecode(s: &str) -> String {
    let s = s.replace('+', " ");
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_and_encoding() {
        assert_eq!(
            query_param("/dcl?token=abc%2D1&sig=x", "token").as_deref(),
            Some("abc-1")
        );
        assert_eq!(query_param("/dcl?sig=x", "token"), None);
        assert_eq!(
            urlencode("http://127.0.0.1:5/dcl"),
            "http%3A%2F%2F127.0.0.1%3A5%2Fdcl"
        );
    }

    #[tokio::test]
    async fn login_receives_token_from_browser_redirect() {
        let (url, task) = begin_login().await.unwrap();
        let back = urldecode(url.split("wohin=").nth(1).unwrap());
        let addr = back
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap()
            .to_string();
        let mut s = tokio::net::TcpStream::connect(&addr).await.unwrap();
        s.write_all(b"GET /dcl?token=t0k3n&sig=abc HTTP/1.1\r\nHost: x\r\n\r\n")
            .await
            .unwrap();
        let mut reply = String::new();
        s.read_to_string(&mut reply).await.unwrap();
        assert!(reply.contains("200 OK"));
        assert_eq!(task.await.unwrap().as_deref(), Some("t0k3n"));
    }
}
