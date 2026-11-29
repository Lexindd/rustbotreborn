//! Auth kalıcılığı — kullanıcı bir kez giriş yaptığında token'ları diske
//! kaydeder, sonraki açılışlarda otomatik yükler.
//!
//! PixelPlace auth cookie'leri sunucu tarafında uzun süre geçerlidir;
//! kullanıcının BROWSER oturumu kapansa bile bu token'lar çalışmaya
//! devam eder. Bu yüzden uygulama her açılışta otomatik bağlanabilir.

use crate::net::http::AuthData;
use std::path::PathBuf;

fn auth_file_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
        .join("bot-auth.json")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredAuth {
    #[serde(rename = "authKey")]
    auth_key: String,
    #[serde(rename = "authToken")]
    auth_token: String,
    #[serde(rename = "authId")]
    auth_id: String,
    #[serde(rename = "cfClearance", skip_serializing_if = "Option::is_none")]
    cf_clearance: Option<String>,
    #[serde(rename = "userAgent", skip_serializing_if = "Option::is_none")]
    user_agent: Option<String>,
    /// Son başarili bağlantının zaman damgası
    #[serde(rename = "lastConnected")]
    last_connected: u64,
}

/// Auth verisini diske kaydet.
pub fn save_auth(auth: &AuthData) {
    let stored = StoredAuth {
        auth_key: auth.auth_key.clone(),
        auth_token: auth.auth_token.clone(),
        auth_id: auth.auth_id.clone(),
        cf_clearance: auth.cf_clearance.clone(),
        user_agent: Some(auth.user_agent.clone()),
        last_connected: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    };
    match serde_json::to_string_pretty(&stored) {
        Ok(json) => {
            if let Err(e) = std::fs::write(auth_file_path(), json) {
                log::warn!("auth kaydetme hatası: {e}");
            }
        }
        Err(e) => log::warn!("auth serialize hatası: {e}"),
    }
}

/// Kayıtlı auth'u diskten yükle.
pub fn load_auth() -> Option<AuthData> {
    let path = auth_file_path();
    let text = std::fs::read_to_string(&path).ok()?;
    let stored: StoredAuth = serde_json::from_str(&text).ok()?;

    if stored.auth_key.is_empty() || stored.auth_id.is_empty() || stored.auth_token.is_empty() {
        return None;
    }

    Some(AuthData {
        auth_key: stored.auth_key,
        auth_token: stored.auth_token,
        auth_id: stored.auth_id,
        cf_clearance: stored.cf_clearance,
        user_agent: stored.user_agent.unwrap_or_default(),
    })
}

/// Kayıtlı auth var mı? (dosya varlık kontrolü, içerik doğrulaması yapmaz)
#[allow(dead_code)]
pub fn has_saved_auth() -> bool {
    auth_file_path().exists()
}

/// Kayıtlı auth'u sil (logout).
#[allow(dead_code)]
pub fn clear_auth() {
    let _ = std::fs::remove_file(auth_file_path());
}
