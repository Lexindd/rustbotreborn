//! HTTP client for PixelPlace APIs.
//! Mirrors `util/NetUtil.js` + `PixelPlace.setCFClearance` header sets and
//! `Connection.generateAuthCookie`.

use crate::pixel::canvas::PaintingInfo;
use anyhow::Context;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;

/// Auth cookies captured from the embedded browser session.
#[derive(Debug, Clone, Default)]
pub struct AuthData {
    pub auth_key: String,
    pub auth_token: String,
    pub auth_id: String,
    pub cf_clearance: Option<String>,
    /// UA of the embedded WebView — reused for bot requests so the site sees
    /// a consistent client (electron.js cleans its UA for the same reason).
    pub user_agent: String,
}

impl AuthData {
    /// JS `generateAuthCookie` (+ optional cf_clearance).
    pub fn cookie_header(&self) -> String {
        let mut c = String::new();
        if !self.auth_id.is_empty() {
            c += &format!("authId={};", self.auth_id);
        }
        if !self.auth_token.is_empty() {
            c += &format!("authToken={};", self.auth_token);
        }
        if !self.auth_key.is_empty() {
            c += &format!("authKey={};", self.auth_key);
        }
        if let Some(cf) = &self.cf_clearance {
            c += &format!("cf_clearance={cf};");
        }
        c
    }

    pub fn is_complete(&self) -> bool {
        !self.auth_key.is_empty() && !self.auth_id.is_empty() && !self.auth_token.is_empty()
    }
}

pub struct HttpClient {
    http: reqwest::Client,
    auth: std::sync::RwLock<AuthData>,
    board_id: u32,
    painting_url: String,
    canvas_url: String,
    relog_url: String,
}

impl HttpClient {
    pub fn new(
        auth: AuthData,
        board_id: u32,
        conn: &crate::config::ConnectionConfig,
    ) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder().gzip(true).build()?;
        Ok(Self {
            http,
            auth: std::sync::RwLock::new(auth),
            board_id,
            painting_url: conn.painting_api_url.clone(),
            canvas_url: conn.canvas_image_url.clone(),
            relog_url: conn.relog_url.clone(),
        })
    }

    pub fn set_auth(&self, auth: AuthData) {
        *self.auth.write().unwrap() = auth;
    }

    pub fn get_auth(&self) -> AuthData {
        self.auth.read().unwrap().clone()
    }

    fn base_headers(&self) -> HeaderMap {
        let auth = self.auth.read().unwrap();
        let mut h = HeaderMap::new();
        let mut mk = |k: &str, v: &str| {
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                h.insert(name, val);
            }
        };
        mk("accept-language", "en-US,en;q=0.8");
        mk("priority", "i");
        mk(
            "sec-ch-ua",
            "\"Not)A;Brand\";v=\"8\", \"Chromium\";v=\"138\", \"Brave\";v=\"138\"",
        );
        mk("sec-ch-ua-arch", "\"x86\"");
        mk("sec-ch-ua-bitness", "\"64\"");
        mk(
            "sec-ch-ua-full-version-list",
            "\"Not)A;Brand\";v=\"8.0.0.0\", \"Chromium\";v=\"138.0.0.0\", \"Brave\";v=\"138.0.0.0\"",
        );
        mk("sec-ch-ua-mobile", "?0");
        mk("sec-ch-ua-model", "\"\"");
        mk("sec-ch-ua-platform", "\"Windows\"");
        mk("sec-ch-ua-platform-version", "\"10.0.0\"");
        mk("sec-fetch-site", "same-origin");
        mk("sec-gpc", "1");
        mk("cookie", &auth.cookie_header());
        if !auth.user_agent.is_empty() {
            mk("User-Agent", &auth.user_agent);
        }
        mk(
            "Referer",
            &format!("https://pixelplace.io/{}", self.board_id),
        );
        h
    }

    fn json_headers(&self) -> HeaderMap {
        let mut h = self.base_headers();
        h.insert(
            "accept",
            HeaderValue::from_static("application/json, text/javascript, */*; q=0.01"),
        );
        h.insert("sec-fetch-dest", HeaderValue::from_static("empty"));
        h.insert("sec-fetch-mode", HeaderValue::from_static("cors"));
        h.insert(
            "x-requested-with",
            HeaderValue::from_static("XMLHttpRequest"),
        );
        h.insert("priority", HeaderValue::from_static("u=1, i"));
        h
    }

    fn image_headers(&self) -> HeaderMap {
        let mut h = self.base_headers();
        h.insert(
            "accept",
            HeaderValue::from_static(
                "image/avif,image/webp,image/apng,image/svg+xml,image/*,*/*;q=0.8",
            ),
        );
        h.insert("sec-fetch-dest", HeaderValue::from_static("image"));
        h.insert("sec-fetch-mode", HeaderValue::from_static("no-cors"));
        h
    }

    async fn check(resp: reqwest::Response) -> anyhow::Result<reqwest::Response> {
        if !resp.status().is_success() {
            let text = resp.text().await.unwrap_or_default();
            if text.contains("Just a moment...") {
                anyhow::bail!("Cloudflare authentication is invalid (cf_clearance)");
            }
            anyhow::bail!("HTTP error response: {text}");
        }
        Ok(resp)
    }

    /// JS `NetUtil.getPaintingData`.
    pub async fn get_painting(&self, board_id: u32) -> anyhow::Result<PaintingInfo> {
        let url = format!(
            "{}?id={board}&connected=1",
            self.painting_url,
            board = board_id
        );
        let resp = self
            .http
            .get(&url)
            .headers(self.json_headers())
            .send()
            .await
            .context("get-painting request")?;
        let resp = Self::check(resp).await?;
        let data: Value = resp.json().await.context("get-painting json")?;

        let painting = &data["painting"];
        let user = &data["user"];
        Ok(PaintingInfo {
            width: painting["width"].as_u64().unwrap_or(1) as usize,
            height: painting["height"].as_u64().unwrap_or(1) as usize,
            template: crate::pixel::canvas::BoardTemplate::from_id(
                painting["template"].as_i64().unwrap_or(0),
            ),
            user_id: user["id"].as_i64().unwrap_or(0),
            username: user["name"].as_str().unwrap_or("Guest").to_string(),
            premium: user["premium"]["active"].as_bool().unwrap_or(false),
        })
    }

    /// JS `Canvas.loadCanvasPicture` image fetch.
    pub async fn get_canvas_image(&self, board_id: u32) -> anyhow::Result<Vec<u8>> {
        let url = format!(
            "{}/{}.png?t200000={}",
            self.canvas_url,
            board_id,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        );
        let resp = self
            .http
            .get(&url)
            .headers(self.image_headers())
            .send()
            .await
            .context("canvas image request")?;
        let resp = Self::check(resp).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// JS `Connection.relog` — refreshes auth cookies via relog.php.
    /// Returns the new auth data when successful.
    pub async fn relog(&self) -> anyhow::Result<Option<AuthData>> {
        log::info!("~~Refreshing auth data~~");
        let resp = self
            .http
            .get(&self.relog_url)
            .headers(self.json_headers())
            .send()
            .await
            .context("relog request")?;

        let mut new_auth = self.get_auth();
        let mut found = false;
        for cookie in resp.headers().get_all(reqwest::header::SET_COOKIE) {
            let first = cookie
                .to_str()
                .unwrap_or("")
                .split(';')
                .next()
                .unwrap_or("");
            if first.starts_with("authKey=deleted") || first.is_empty() {
                continue;
            }
            if let Some((k, v)) = first.split_once('=') {
                match k {
                    "authId" => {
                        new_auth.auth_id = v.to_string();
                        found = true;
                    }
                    "authToken" => {
                        new_auth.auth_token = v.to_string();
                        found = true;
                    }
                    "authKey" => {
                        new_auth.auth_key = v.to_string();
                        found = true;
                    }
                    _ => {}
                }
            }
        }
        if !found {
            log::warn!("Could not relog. Get new auth data and try again.");
            return Ok(None);
        }
        self.set_auth(new_auth.clone());
        Ok(Some(new_auth))
    }
}
