//! flrig's XML-RPC interface (default port 12345): `rig.get_vfo`,
//! `rig.get_mode`, `rig.get_xcvr`, `rig.get_ptt`, `rig.set_vfo`, `rig.set_mode`.

use std::time::Duration;

use crate::RigError;

pub struct Flrig {
    http: reqwest::Client,
    url: String,
}

impl Flrig {
    pub fn new(host: &str, port: u16) -> Result<Self, RigError> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(3))
                .build()?,
            url: format!("http://{host}:{port}/RPC2"),
        })
    }

    async fn call(&self, method: &str, params: &str) -> Result<String, RigError> {
        let body = format!(
            "<?xml version=\"1.0\"?><methodCall><methodName>{method}</methodName><params>{params}</params></methodCall>"
        );
        let resp = self
            .http
            .post(&self.url)
            .header("Content-Type", "text/xml")
            .body(body)
            .send()
            .await?;
        let text = resp.text().await?;
        parse_response(&text)
    }

    pub async fn frequency(&self) -> Result<u64, RigError> {
        let v = self.call("rig.get_vfo", "").await?;
        let t = v.trim();
        t.split('.')
            .next()
            .unwrap_or(t)
            .parse()
            .map_err(|_| RigError::Protocol(format!("unexpected frequency {t:?}")))
    }

    pub async fn mode(&self) -> Result<String, RigError> {
        self.call("rig.get_mode", "").await
    }

    pub async fn name(&self) -> Result<String, RigError> {
        self.call("rig.get_xcvr", "").await
    }

    pub async fn ptt(&self) -> Result<bool, RigError> {
        Ok(self.call("rig.get_ptt", "").await?.trim() == "1")
    }

    pub async fn set_frequency(&self, hz: u64) -> Result<(), RigError> {
        self.call(
            "rig.set_vfo",
            &format!("<param><value><double>{hz}</double></value></param>"),
        )
        .await
        .map(|_| ())
    }

    pub async fn set_mode(&self, mode: &str) -> Result<(), RigError> {
        self.call(
            "rig.set_mode",
            &format!("<param><value><string>{mode}</string></value></param>"),
        )
        .await
        .map(|_| ())
    }
}

/// The first `<value>` of a method response (type tags removed), or the fault string.
pub fn parse_response(xml: &str) -> Result<String, RigError> {
    if xml.contains("<fault>") {
        let msg =
            rapport360_lookup::xml::child_text(xml, "string").unwrap_or_else(|| "fault".into());
        return Err(RigError::Protocol(format!("flrig: {msg}")));
    }
    let inner = rapport360_lookup::xml::section(xml, "value")
        .ok_or_else(|| RigError::Protocol("flrig: empty answer".into()))?;
    for ty in ["string", "i4", "int", "double", "boolean"] {
        if let Some(v) = rapport360_lookup::xml::child_text(inner, ty) {
            return Ok(v);
        }
    }
    Ok(rapport360_lookup::xml::unescape(inner.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responses() {
        let ok = "<?xml version=\"1.0\"?><methodResponse><params><param><value><string>14074000</string></value></param></params></methodResponse>";
        assert_eq!(parse_response(ok).unwrap(), "14074000");
        let bare =
            "<methodResponse><params><param><value>USB</value></param></params></methodResponse>";
        assert_eq!(parse_response(bare).unwrap(), "USB");
        let int = "<methodResponse><params><param><value><i4>1</i4></value></param></params></methodResponse>";
        assert_eq!(parse_response(int).unwrap(), "1");
        let fault = "<methodResponse><fault><value><struct><member><name>faultString</name><value><string>no rig</string></value></member></struct></value></fault></methodResponse>";
        assert!(parse_response(fault).is_err());
    }
}
