//! The built-in LAN logging page: a tiny HTTP server that serves the same UI
//! and a JSON API, so a phone or tablet in the same network can log into this
//! computer's logbook — without installing or configuring a server.
//!
//! Security model (home network):
//! * every API call needs the random key that is part of the shared link/QR code,
//! * only logging-related commands are exposed; nothing that runs programs on
//!   the host (clock fixes), touches files (import/export) or changes accounts.

use std::net::IpAddr;
use std::sync::Arc;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::post,
};
use rapport360_core::QsoDraft;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::{CmdError, CmdResult, Core};

/// Returns the bytes and MIME type of a UI file (e.g. from Tauri's embedded assets
/// or from a `dist/` directory), `None` if it does not exist.
pub type AssetFn = Arc<dyn Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync>;

#[derive(Clone)]
struct HttpState {
    core: Arc<Core>,
    token: Arc<String>,
    assets: AssetFn,
}

/// Information shown in the UI after sharing was switched on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanInfo {
    pub port: u16,
    pub urls: Vec<String>,
    /// QR code (SVG) for the first URL.
    pub qr_svg: Option<String>,
}

pub struct LanServer {
    pub info: LanInfo,
    /// The access key contained in the shared links.
    pub token: String,
    shutdown: Option<oneshot::Sender<()>>,
}

impl LanServer {
    pub fn stop(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for LanServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

/// Starts the LAN server on `port` (0 = any free port).
pub async fn start(core: Arc<Core>, port: u16, assets: AssetFn) -> CmdResult<LanServer> {
    let token = Uuid::new_v4().simple().to_string();
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    let port = listener.local_addr()?.port();
    let state = HttpState {
        core,
        token: Arc::new(token.clone()),
        assets,
    };
    let app = Router::new()
        .route("/api/{command}", post(api))
        .fallback(static_file)
        .with_state(state);
    let (tx, rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await;
    });
    let urls = local_urls(port, &token);
    let qr_svg = urls.first().map(|u| qr_svg(u));
    Ok(LanServer {
        info: LanInfo { port, urls, qr_svg },
        token,
        shutdown: Some(tx),
    })
}

fn local_urls(port: u16, token: &str) -> Vec<String> {
    let mut ips: Vec<IpAddr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .map(|i| i.ip())
        .filter(|ip| match ip {
            IpAddr::V4(v4) => v4.is_private(),
            IpAddr::V6(_) => false,
        })
        .collect();
    ips.sort();
    ips.dedup();
    ips.into_iter()
        .map(|ip| format!("http://{ip}:{port}/?token={token}#log"))
        .collect()
}

/// QR code as an SVG string.
pub fn qr_svg(text: &str) -> String {
    match qrcode::QrCode::new(text.as_bytes()) {
        Ok(code) => code
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(220, 220)
            .quiet_zone(true)
            .build(),
        Err(_) => String::new(),
    }
}

fn equal_constant_time(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

async fn api(
    State(st): State<HttpState>,
    Path(command): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let authorized = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|t| equal_constant_time(t, &st.token));
    if !authorized {
        return (
            StatusCode::UNAUTHORIZED,
            Json(CmdError::msg("unauthorized")),
        )
            .into_response();
    }
    let args: Value = if body.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(e) => {
                return (StatusCode::BAD_REQUEST, Json(CmdError::msg(e.to_string())))
                    .into_response();
            }
        }
    };
    match dispatch(&st.core, &command, args).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(e)).into_response(),
    }
}

fn parse<T: DeserializeOwned>(args: Value) -> CmdResult<T> {
    serde_json::from_value(if args.is_null() {
        Value::Object(Default::default())
    } else {
        args
    })
    .map_err(|e| CmdError::msg(format!("invalid arguments: {e}")))
}

fn json<T: Serialize>(v: T) -> CmdResult<Value> {
    serde_json::to_value(v).map_err(|e| CmdError::msg(e.to_string()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrefillArgs {
    freq: Option<String>,
    band: Option<String>,
    mode: Option<String>,
    submode: Option<String>,
}

#[derive(Deserialize)]
struct LogArgs {
    draft: QsoDraft,
}

#[derive(Deserialize)]
struct LimitArgs {
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct NoveltyWrap {
    args: crate::NoveltyArgs,
}

#[derive(Deserialize)]
struct IdsArgs {
    ids: Vec<Uuid>,
}

#[derive(Deserialize)]
struct IdArgs {
    id: Uuid,
}

#[derive(Deserialize)]
struct LookupArgs {
    callsign: String,
}

#[derive(Deserialize)]
struct SuggestArgs {
    prefix: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct QsoArgs {
    qso: rapport360_core::Qso,
}

/// Commands available over the network (an allow-list).
pub async fn dispatch(core: &Arc<Core>, command: &str, args: Value) -> CmdResult<Value> {
    match command {
        "app_info" => json(core.app_info()?),
        "prefill" => {
            let a: PrefillArgs = parse(args)?;
            json(core.prefill(
                a.freq.as_deref(),
                a.band.as_deref(),
                a.mode.as_deref(),
                a.submode.as_deref(),
            ))
        }
        "log_qso" => json(core.log_qso(parse::<LogArgs>(args)?.draft)?),
        "recent" => json(core.recent(parse::<LimitArgs>(args)?.limit.unwrap_or(50))?),
        "delete_qso" => json(core.delete_qso(parse::<IdArgs>(args)?.id)?),
        "undo" => json(core.undo()?),
        "lookup" => json(core.lookup(&parse::<LookupArgs>(args)?.callsign).await?),
        "time_status" => json(core.time_status().await),
        "map_data" => json(core.map_data()?),
        "suggest_calls" => {
            let a: SuggestArgs = parse(args)?;
            json(core.suggest_calls(&a.prefix, a.limit.unwrap_or(8)))
        }
        "live_state" => json(core.live_state()),
        "get_qso" => json(core.get_qso(parse::<IdArgs>(args)?.id)?),
        "novelty" => json(core.novelty(parse::<NoveltyWrap>(args)?.args)?),
        "upload_states" => json(core.upload_states(&parse::<IdsArgs>(args)?.ids)?),
        "update_qso" => json(core.update_qso(parse::<QsoArgs>(args)?.qso)?),
        "time_fix_steps" => json(Vec::<rapport360_timeguard::FixStep>::new()),
        other => Err(CmdError::msg(format!(
            "'{other}' is only available in the desktop app"
        ))),
    }
}

async fn static_file(State(st): State<HttpState>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let found = (st.assets)(path).or_else(|| {
        // Single-page app: unknown paths get the index page.
        (!path.starts_with("assets/"))
            .then(|| (st.assets)("index.html"))
            .flatten()
    });
    match found {
        Some((bytes, mime)) => {
            let mut resp = bytes.into_response();
            let h = resp.headers_mut();
            if let Ok(v) = HeaderValue::from_str(&mime) {
                h.insert(header::CONTENT_TYPE, v);
            }
            h.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            h.insert(
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            );
            if path.starts_with("assets/") {
                h.insert(
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=31536000, immutable"),
                );
            }
            resp
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Serves UI files from a directory (for the CLI / headless use).
pub fn dir_assets(root: std::path::PathBuf) -> AssetFn {
    Arc::new(move |path: &str| {
        if path.contains("..") {
            return None;
        }
        let file = root.join(path);
        let bytes = std::fs::read(&file).ok()?;
        let mime = match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
            "html" => "text/html; charset=utf-8",
            "js" => "text/javascript; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "svg" => "image/svg+xml",
            "json" => "application/json",
            "png" => "image/png",
            "ico" => "image/x-icon",
            "woff2" => "font/woff2",
            _ => "application/octet-stream",
        };
        Some((bytes, mime.to_string()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryCredentials;

    #[tokio::test]
    async fn lan_server_requires_token_and_blocks_host_commands() {
        let dir = std::env::temp_dir().join(format!("r360-http-{}", Uuid::now_v7()));
        let core = Core::open(dir.clone(), Arc::new(MemoryCredentials::default())).unwrap();
        let assets: AssetFn = Arc::new(|p: &str| {
            (p == "index.html").then(|| (b"<html>ok</html>".to_vec(), "text/html".to_string()))
        });
        let server = start(core, 0, assets).await.unwrap();
        let port = server.info.port;

        let client = |path: &str, auth: Option<&str>, body: &str| {
            let path = path.to_string();
            let auth = auth.map(str::to_string);
            let body = body.to_string();
            async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
                    .await
                    .unwrap();
                let auth = auth
                    .map(|a| format!("Authorization: Bearer {a}\r\n"))
                    .unwrap_or_default();
                let req = format!(
                    "POST {path} HTTP/1.1\r\nHost: x\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(req.as_bytes()).await.unwrap();
                let mut out = String::new();
                s.read_to_string(&mut out).await.unwrap();
                out
            }
        };

        let unauth = client("/api/app_info", None, "").await;
        assert!(unauth.starts_with("HTTP/1.1 401"), "{unauth}");

        let secret = server.token.clone();
        assert!(server.info.urls.iter().all(|u| u.contains(&secret)));
        let ok = client("/api/prefill", Some(&secret), r#"{"freq":"14,074"}"#).await;
        assert!(
            ok.starts_with("HTTP/1.1 200") && ok.contains("\"FT8\""),
            "{ok}"
        );
        let blocked = client("/api/time_fix", Some(&secret), r#"{"stepId":"sync_now"}"#).await;
        assert!(
            blocked.starts_with("HTTP/1.1 400") && blocked.contains("desktop app"),
            "{blocked}"
        );

        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }
}
