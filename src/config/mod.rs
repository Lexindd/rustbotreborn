//! Central configuration system.
//!
//! Every value here mirrors the JavaScript bot's behaviour/constants
//! (referansbotu/resources/app/dist/**). Values are intentionally kept at the
//! same defaults as the JS implementation; see comments for the JS source.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// PixelQueue.js -> `_LoadPresets` / electron.js -> `ProtectPreset`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadPreset {
    pub barriers: Vec<f64>,
    pub increases: Vec<f64>,
    pub reset: f64,
    pub zero_after: f64,
    /// JS: `failSafe: 1000 / 5` (= 200 packets/s hard limit -> process exit)
    pub fail_safe: f64,
}

impl Default for LoadPreset {
    fn default() -> Self {
        Self::fast()
    }
}

impl LoadPreset {
    /// PixelQueue.js `LoadPresets.FAST`
    pub fn fast() -> Self {
        Self {
            barriers: vec![0.0, 30.0, 80.0, 100.0],
            increases: vec![-3.0, 0.0, 1.0, 2.0],
            reset: 800.0,
            zero_after: 100.0,
            fail_safe: 1000.0 / 5.0,
        }
    }
    /// electron.js `ProtectPreset` (aggressive repair preset)
    pub fn protect() -> Self {
        Self {
            barriers: vec![0.0, 100.0, 300.0],
            increases: vec![-12.0, 0.0, 1.0],
            reset: 500.0,
            zero_after: 100.0,
            fail_safe: 1000.0 / 5.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PacerConfig {
    /// PixelQueue.js `_targetPps` — sustained send rate the pacer locks onto.
    pub target_pps: f64,
    /// PixelQueue.js `_minPps` — band lower bound (real interval may not be slower).
    pub min_pps: f64,
    /// PixelQueue.js `_maxPps` — band upper bound (real interval may not be faster).
    pub max_pps: f64,
    /// PixelQueue.js `_paceOverhead` initial estimate (ms of processing overhead per pixel).
    pub initial_overhead_ms: f64,
    /// Rolling burst-guard window (ms). JS `_burstWindowMs`.
    pub burst_window_ms: u64,
    /// Hard cap for burst guard allowance. JS ADIM 175 (`Math.min(120, ...)`).
    pub burst_guard_max_pps: f64,
    /// Send-timestamp buffer safety trim. JS: `if (ts.length > 512) splice(0, 256)`.
    pub timestamps_cap: usize,
    pub timestamps_trim: usize,
    /// Phase reset threshold: gaps larger than this restart the pacing phase. JS ADIM 74.
    pub phase_reset_gap_ms: f64,
    /// Absolute minimum real interval floor used by the pacer. JS: `max(..., 8.0)`.
    pub min_interval_floor_ms: f64,
    /// ---- SERT TABAN KURALI ----
    /// Kuyrukta piksel oldugu surece gonderim araligi ASLA bu degerin
    /// uzerine cikamaz (1000/hard_min_pps ms). Ratelimit yavaslama, lag
    /// beklemesi, burst guard fazlalari dahil her seyi ezer.
    pub hard_min_pps: f64,
    pub enforce_hard_floor: bool,
    /// JS lag tespiti coklu-saniye duraklatmasi (varsayilan kapali — sert taban).
    pub lag_stall_enabled: bool,
    /// Aggressive mode: ON = 100pps hedef, OFF = 84pps (hard_min_pps).
    pub aggressive_mode: bool,
}

impl Default for PacerConfig {
    fn default() -> Self {
        Self {
            target_pps: 84.0,
            min_pps: 84.0,
            max_pps: 86.0,
            initial_overhead_ms: 2.5,
            burst_window_ms: 1000,
            burst_guard_max_pps: 120.0,
            timestamps_cap: 512,
            timestamps_trim: 256,
            phase_reset_gap_ms: 50.0,
            min_interval_floor_ms: 8.0,
            hard_min_pps: 84.0,
            enforce_hard_floor: true,
            lag_stall_enabled: false,
            aggressive_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RateLimitConfig {
    /// Exponential backoff table (ms). JS `_rlBackoffTable`.
    pub backoff_table_ms: Vec<f64>,
    /// Max strike count. JS: `min(strikes+1, 6)`.
    pub max_strikes: u32,
    /// Clean time required to drop one strike (ms). JS `_rlDecayMs`.
    pub decay_ms: u64,
    /// Residual penalty per remaining strike (ms). JS: `strikes * 15`.
    pub residual_penalty_per_strike_ms: f64,
    /// Window that de-duplicates consecutive ratelimit hits (ms). JS: `> 500`.
    pub hit_dedup_ms: u64,
    /// Minimum pixel speed while ratelimited (ms). JS: `max(speed, 250)`.
    pub ratelimited_min_speed_ms: f64,
    /// Extra wait after the announced ratelimit duration ends. JS: `+3000`.
    pub ratelimit_clear_extra_ms: u64,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            backoff_table_ms: vec![100.0, 200.0, 400.0, 800.0, 1600.0, 2500.0],
            max_strikes: 6,
            decay_ms: 8000,
            residual_penalty_per_strike_ms: 15.0,
            hit_dedup_ms: 500,
            ratelimited_min_speed_ms: 250.0,
            ratelimit_clear_extra_ms: 3000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfirmConfig {
    /// PIXEL packet inter-arrival considered "not lagging". JS `PIXEL_PACKET_TIME` (+20).
    pub pixel_packet_time_ms: f64,
    /// Confirm samples used for the median filter. JS `CONFIRM_CHECKS`.
    pub confirm_checks: usize,
    /// Lag threshold above median ping. JS `ABOVE_AVG`.
    pub above_avg_ms: f64,
    /// confirmPing clamp range. JS: `max(10, min(500, x))`.
    pub ping_clamp_min_ms: f64,
    pub ping_clamp_max_ms: f64,
    /// Periodic timeout scan interval. JS InternalListeners ADIM 114 (100ms).
    pub timeout_scan_interval_ms: u64,
    /// Base timeout for unconfirmed pixels. JS ADIM 140 (500ms).
    pub pixel_timeout_base_ms: f64,
    /// Timeout = max(base, confirmPing * factor). JS ADIM 115 (*2).
    pub pixel_timeout_ping_factor: f64,
    /// ---- HIZLI TAMIR RETRY (korumayi guclendirme #2) ----
    /// Tamir piksellerinin (protect=true) onay suresi asilirsa bu kisa
    /// sureyle kuyruga geri doner; genel pikseller normal timeout'u kullanir.
    /// Saldiri altinda duzeltme dongusunu ~2.5x hizlandirir.
    pub repair_retry_timeout_ms: f64,
    /// Requeued (timed-out) pixels get `speed = max(speed, rate + 3)`. JS.
    pub requeue_speed_rate_add_ms: f64,
    /// Null-canvas-data retries before dropping a pixel. JS ADIM 111 (>5 drops).
    pub null_retries_max: u32,
    /// Null-retry backoff: `min(100 * attempt, 2000)`. JS.
    pub null_retry_base_ms: f64,
    pub null_retry_cap_ms: f64,
    /// Skip-ahead batch scan size. JS: `_skipBatch < 24`.
    pub skip_ahead_batch: usize,
}

impl Default for ConfirmConfig {
    fn default() -> Self {
        Self {
            pixel_packet_time_ms: 50.0,
            confirm_checks: 6,
            above_avg_ms: 20.0,
            ping_clamp_min_ms: 10.0,
            ping_clamp_max_ms: 500.0,
            timeout_scan_interval_ms: 100,
            pixel_timeout_base_ms: 500.0,
            pixel_timeout_ping_factor: 2.0,
            repair_retry_timeout_ms: 200.0,
            requeue_speed_rate_add_ms: 3.0,
            null_retries_max: 5,
            null_retry_base_ms: 100.0,
            null_retry_cap_ms: 2000.0,
            skip_ahead_batch: 24,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueConfig {
    /// Bot.js `maxPixelWait` — upper clamp for a pixel's pre-send delay.
    pub max_pixel_wait_ms: f64,
    /// Default placement speed value (JS `userDefPlaceSpeed = () => 16`).
    pub default_place_speed_ms: f64,
    /// Queue idle detection window. JS goThroughPixels (`> 400`).
    pub lag_queue_idle_ms: f64,
    /// Confirm silence considered lagging. JS (`> 1000` since last PIXEL packet).
    pub lag_confirm_silence_ms: f64,
    /// Wait applied while lagging: `lagCount * 2000`. JS.
    pub lag_wait_per_count_ms: f64,
    /// Burst toggle (electron.js ADIM 147): period between gaps / gap length.
    pub burst_period_ms: u64,
    pub burst_off_ms: f64,
    /// Input validation bounds. JS `validateCoord` (< 10000).
    pub max_coord: i64,
}

impl Default for QueueConfig {
    fn default() -> Self {
        Self {
            max_pixel_wait_ms: 100.0,
            default_place_speed_ms: 16.0,
            lag_queue_idle_ms: 400.0,
            lag_confirm_silence_ms: 1000.0,
            lag_wait_per_count_ms: 2000.0,
            burst_period_ms: 2000,
            burst_off_ms: 65.0,
            max_coord: 10000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProtectionConfig {
    /// Repair cooldown clamp derived from confirm ping. JS Protector ADIM 171.
    pub repair_cooldown_min_ms: f64,
    pub repair_cooldown_max_ms: f64,
    pub repair_cooldown_ping_factor: f64,
    /// LRU bound for the repair cooldown map. JS ADIM 175 (10000).
    pub repair_map_max_entries: usize,
    /// Repairs are queued on this side. electron.js: `setProtectSide(QueueSide.FRONT)`.
    pub front_repairs: bool,
    /// ---- CEKISME COZUMLEME (tug-of-war fix) ----
    /// Ayni koordinat window icinde flap_threshold kez yikilirsa "cekismeli"
    /// sayilir: tamir gecici olarak birakilir (slot yakma durur), saldiri
    /// dinince otomatik geri alinir.
    pub contest_enabled: bool,
    pub contest_flip_threshold: u32,
    pub contest_window_ms: f64,
    /// ---- SAVUNMA MODU ----
    /// Cekismeli piksel sayisi bu esigi asinca YENI CIIZIM duraklatilir,
    /// tum bant tamire verilir (asla toprak kaybetme).
    pub defense_mode_enabled: bool,
    pub defense_enter_contested: u32,
    pub defense_exit_contested: u32,
    /// Savunma modunda her N slot'ta bir cizim pikseli gecer.
    /// 3 = %75 tamir / %25 cizim | 2 = %66/%33 | 1 = yar yarinya
    pub defense_draw_ratio: u32,
}

impl Default for ProtectionConfig {
    fn default() -> Self {
        Self {
            repair_cooldown_min_ms: 4.0,
            repair_cooldown_max_ms: 20.0,
            repair_cooldown_ping_factor: 1.5,
            repair_map_max_entries: 10000,
            front_repairs: true,
            contest_enabled: true,
            contest_flip_threshold: 3,
            contest_window_ms: 15000.0,
            defense_mode_enabled: true,
            defense_enter_contested: 5,
            defense_exit_contested: 1,
            defense_draw_ratio: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionConfig {
    /// socket.io endpoint.
    pub ws_url: String,
    /// verify(): how long to wait for an open socket (ms) and poll interval. JS.
    pub verify_timeout_ms: u64,
    pub verify_poll_ms: u64,
    /// Heartbeat: first hb after connect (+120s), then random 73..93s, checked every 5s. JS.
    pub hb_initial_delay_s: u64,
    pub hb_min_delay_s: u64,
    pub hb_max_delay_s: u64,
    pub hb_check_interval_ms: u64,
    /// Warning if canvas never loads after init (ms). JS PacketHandler (10s).
    pub init_response_warn_ms: u64,
    /// Reconnect delay after ECONNREFUSED. JS (10s).
    pub econnrefused_retry_ms: u64,
    /// Auto reconnect when the socket closes. Bot.js sysParams (electron sets false;
    /// we keep false to mirror the desktop app behaviour).
    pub auto_restart: bool,
    /// get-painting / canvas image endpoints.
    pub painting_api_url: String,
    pub canvas_image_url: String,
    pub relog_url: String,
    /// RATE_CHANGE clamp. JS InternalListeners ADIM 174.
    pub rate_change_min_ms: f64,
    pub rate_change_max_ms: f64,
    /// ---- KULLANICI ISTEGI: rate 11ms sabit ----
    /// Some(x): sunucunun rate_change'i yok sayilir, bot.rate = x zorlanir
    /// (referans bottaki "bot.rate 11'e sabitlendi" davranisi).
    /// None: sunucu degeri kullanilir.
    pub force_rate_ms: Option<f64>,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            ws_url: "wss://pixelplace.io/socket.io/?EIO=4&transport=websocket".into(),
            verify_timeout_ms: 5000,
            verify_poll_ms: 250,
            hb_initial_delay_s: 120,
            hb_min_delay_s: 73,
            hb_max_delay_s: 93,
            hb_check_interval_ms: 5000,
            init_response_warn_ms: 10000,
            econnrefused_retry_ms: 10000,
            auto_restart: false,
            painting_api_url: "https://pixelplace.io/api/get-painting.php".into(),
            canvas_image_url: "https://pixelplace.io/canvas".into(),
            relog_url: "https://pixelplace.io/api/relog.php".into(),
            rate_change_min_ms: 10.0,
            rate_change_max_ms: 100.0,
            force_rate_ms: Some(11.0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageConfig {
    /// Resize filter used by Jimp (`RESIZE_BILINEAR`) -> Triangle approximation.
    pub bilinear_resize: bool,
}

impl Default for ImageConfig {
    fn default() -> Self {
        Self {
            bilinear_resize: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TelemetryConfig {
    /// Olay CSV'si (ayrı thread, sıcak yolu bloklamaz). Varsayılan kapalı.
    pub enabled: bool,
    /// Rakip piksel akışından çıkarılan telemetri CSV'si. Varsayılan kapalı.
    pub opponent_enabled: bool,
}

/// Top-level application configuration (config.toml).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Board opened on launch when the overlay cannot detect one.
    pub default_board_id: u32,
    /// Bot.js sysParams.warnRuleBreakage — board 7 yasaklı bölge uyarıları.
    pub warn_rule_breakage: bool,
    pub pacer: PacerConfig,
    pub rate_limit: RateLimitConfig,
    pub confirm: ConfirmConfig,
    pub queue: QueueConfig,
    pub protection: ProtectionConfig,
    pub connection: ConnectionConfig,
    pub image: ImageConfig,
    /// PixelQueue.js `loadData` (FAST preset) & electron.js ProtectPreset.
    pub load_preset_draw: LoadPreset,
    pub load_preset_protect: LoadPreset,
    /// Diagnostics log written next to the executable (electron.js ADIM 138).
    pub diagnostic_log: bool,
    /// CSV telemetrisi (varsayılan kapalı).
    pub telemetry: TelemetryConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            default_board_id: 7,
            warn_rule_breakage: true,
            pacer: PacerConfig::default(),
            rate_limit: RateLimitConfig::default(),
            confirm: ConfirmConfig::default(),
            queue: QueueConfig::default(),
            protection: ProtectionConfig::default(),
            connection: ConnectionConfig::default(),
            image: ImageConfig::default(),
            load_preset_draw: LoadPreset::fast(),
            load_preset_protect: LoadPreset::protect(),
            diagnostic_log: true,
            telemetry: TelemetryConfig::default(),
        }
    }
}

impl Config {
    /// Loads `config.toml` from the given directory, creating it with defaults
    /// when missing. Invalid files fall back to defaults (never crash the app).
    pub fn load_or_create(dir: &std::path::Path) -> (Config, PathBuf) {
        let path = dir.join("config.toml");
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Config>(&text) {
                Ok(cfg) => (cfg, path),
                Err(e) => {
                    log::warn!("config.toml parse error ({e}); using defaults");
                    let cfg = Config::default();
                    let _ = std::fs::write(&path, toml::to_string_pretty(&cfg).unwrap());
                    (cfg, path)
                }
            },
            Err(_) => {
                let cfg = Config::default();
                if let Ok(serialized) = toml::to_string_pretty(&cfg) {
                    let _ = std::fs::write(&path, serialized);
                }
                (cfg, path)
            }
        }
    }
}
