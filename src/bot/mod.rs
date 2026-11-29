//! Bot core: orchestrates connection, packet handling, queue driving and
//! protection. Single-owner async task (no shared mutable state).
//!
//! Behavioural ports:
//!  - Connection.js: socket.io handshake, hb keepalive, verify(), relog
//!  - PacketHandler.js/InternalListeners.js: packet dispatch + confirm timing
//!  - PixelQueue.js: band-lock pacing, burst guard, timeout requeue, dedup
//!  - electron.js page-info handlers: draw/cancel/pause/start lifecycle

pub mod protector;
pub mod queue;
pub mod stats;

use hashbrown::HashMap;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::config::{Config, LoadPreset};
use crate::net::http::{AuthData, HttpClient};
use crate::net::palive;
use crate::net::socket::{self, SocketEvent, SocketHandle};
use crate::pixel::canvas::{BoardTemplate, Canvas};
use crate::pixel::color;
use crate::pixel::image::decode_to_pixel_set;
use crate::pixel::modes::{compose, BaseMode, ModeConfig};
use crate::pixel::regions;
use rand::Rng;

use self::protector::{PixelData, Protector, QueuedPixel, ResolveFn, ResolveResult};
use self::queue::{pos_key, Pacer, PixelQueue};
use self::stats::{now_ms, DrawPending, Stats};

/// JS static flags: PixelQueue.alertedDisallow / Protector.alerted
/// (süreç basina bir kez uyari).
static ALERTED_DISALLOW: AtomicBool = AtomicBool::new(false);
static ALERTED_PROTECT: AtomicBool = AtomicBool::new(false);

// ------------------------------------------------------------------ //
// Public messages                                                    //
// ------------------------------------------------------------------ //

#[derive(Debug)]
pub enum UiCommand {
    Init {
        board_id: u32,
        auth: AuthData,
    },
    Draw {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        mode: String,
        configs: Vec<String>,
        image_b64: String,
        protect: bool,
        force: bool,
        preclaim: bool,
        /// ImageDrawer fullProtect — cizimden once tum alan korunur
        full_protect: bool,
        /// Aggressive mode: true = 100pps, false = 84pps (hard_min_pps)
        aggressive_mode: bool,
        /// True if single image cycle mode (no folder/gif) - disables draw timeout
        is_cycle: bool,
    },
    Cancel,
    Pause,
    Start,
    Sort {
        width: u32,
        height: u32,
        mode: String,
        configs: Vec<String>,
        image_b64: String,
    },
    /// HTML render istegi (Faz 2) — referanstaki gibi hata ile yanitlanir.
    RenderHtml,
    Close,
}

/// Events pushed to the UI bridge (rendered via `window.__ppEvent`).
pub enum BotEvent {
    Status(String),
    InitOk(u32),
    InitFail(String),
    Closed,
    DrawFinished,
    HtmlRendered(String),
    Stats(serde_json::Value),
    Sorted(Vec<[u16; 2]>),
}

// ------------------------------------------------------------------ //
// PP error codes (util/data/Errors.js)                               //
// ------------------------------------------------------------------ //

mod pp_error {
    pub const LOGGED_OUT: f64 = 0.0;
    pub const INVALID_COLOR: f64 = 3.0;
    pub const COOLDOWN: f64 = 8.0;
    pub const PLACING_TOO_FAST: f64 = 11.0;
    pub const TOO_MANY_INSTANCES: f64 = 15.0;
    pub const TOO_MANY_USERS_INTERNET: f64 = 16.0;
    pub const PIXELPLACE_DISABLED: f64 = 17.0;
    pub const SELECT_USERNAME: f64 = 2.0;
    pub const RATELIMITED: f64 = 51.0;
    pub const INVALID_AUTH: f64 = 49.0;
    /// Codes closing the socket with 4003 (InternalListeners switch).
    pub const FATAL_CLOSE: &[f64] = &[
        6.0, 7.0, 9.0, 10.0, 1.0, 12.0, 23.0, 34.0, 33.0, 18.0, 19.0, 20.0, 32.0, 28.0,
    ];
    /// Codes that terminated the process in JS (we stop the bot instead).
    pub const EXIT_CODES: &[f64] = &[
        TOO_MANY_INSTANCES,
        TOO_MANY_USERS_INTERNET,
        SELECT_USERNAME,
        PIXELPLACE_DISABLED,
    ];
}

// ------------------------------------------------------------------ //
// War areas                                                          //
// ------------------------------------------------------------------ //

#[derive(Debug, Clone, Default)]
pub struct Area {
    pub name: String,
    pub x_start: i32,
    pub y_start: i32,
    pub x_end: i32,
    pub y_end: i32,
    pub state: i32,
}

// ------------------------------------------------------------------ //
// Core                                                               //
// ------------------------------------------------------------------ //

pub struct Core {
    pub cfg: Config,
    pub evt: UnboundedSender<BotEvent>,
    // connection
    http: Option<HttpClient>,
    sock: Option<SocketHandle>,
    auth: AuthData,
    board_id: u32,
    user_id: i64,
    username: String,
    premium: bool,
    logged_in: bool,
    connected: bool,
    chat_loaded: bool,
    t_delay: i64,
    hb_due: Option<Instant>,
    init_warn_at: Option<Instant>,
    init_done: bool,
    // world
    canvas: Canvas,
    protector: Protector,
    pub queue: PixelQueue,
    pacer: Pacer,
    stats: Stats,
    areas: Vec<Area>,
    war_occurring: bool,
    current_war_zone: String,
    // rate / ratelimit
    rate: f64,
    ratelimited: bool,
    ratelimit_clear_at: Option<Instant>,
    rl_strikes: u32,
    rl_last_hit: f64,
    pending_restart: bool,
    restart_requested: bool,
    last_init: Option<(u32, AuthData)>,
    // confirm tracking (InternalListeners.pixelTime)
    pixel_time: HashMap<u64, Vec<(f64, QueuedPixel)>>,
    confirm_times: VecDeque<f64>,
    confirm_ping: f64,
    last_pixel_packet_ms: f64,
    lag_amount: f64,
    lag_count: f64,
    last_lag_ms: f64,
    last_queue_progress_ms: f64,
    // queue driving
    pub deadline: Option<Instant>,
    /// Pikselin TAM hedef anı (deadline = send_at - spin_window).
    pub send_at: Option<Instant>,
    /// JS accurateTimeout benzeri hibrit uyku: son X ms spin-wait.
    /// Windows zamanlayıcı granülerliği (~15.6ms) 11.11ms'lik ritmi
    /// 60pps'e düşürüyordu; referans bot hrtime+setImmediate spin ile
    /// çözüyordu. Aşırı sapma ölçülüp pencere uyarlanır.
    pub spin_window_ms: f64,
    pub retry_at: Option<Instant>,
    in_flight: Option<QueuedPixel>,
    pending_requeue: Vec<(f64, QueuedPixel)>,
    // draw lifecycle
    protect_armed: bool,
    is_protecting: bool,
    load_data: LoadPreset,
    draw_pending: DrawPending,
    drawing: bool,
    draw_finished_sent: bool,
    /// Çizim başlangıç zamanı — timeout güvenlik ağı için
    draw_started_at: Option<Instant>,
    /// Son çizimdeki toplam piksel sayısı
    draw_total_px: usize,
    // fail-safe (Connection.send)
    pixels_this_second: f64,
    last_reset_ms: f64,
    // diagnostics
    /// Diag satirlari bu kanaldan logger thread'ine gider — dosya I/O'su
    /// bot gorevini ASLA engellemez (Windows Defender anlik taramalari
    /// periyodik 10-30ms duraklamalarin kaynagiydi).
    diag_tx: Option<std::sync::mpsc::Sender<String>>,
    /// CSV telemetrisi (varsayılan kapalı; sıcak yolda try_send).
    telemetry: Option<crate::telemetry::Telemetry>,
    /// CYCLE cache: ayni cizim payload'i tekrar geldiginde decode+compose
    /// atlanir -> dongu yeniden baslamasi milisaniyeler surer.
    last_draw: Option<DrawCache>,
    /// True if single image cycle mode (no folder/gif) - disables draw timeout
    is_cycle: bool,
    /// SAVUNMA MODU: cekisme yoginken yeni cizim duraklatilir (pikseller
    /// kuyrukta bekletilir, ASLA birakilmaz), tum bant tamire gider.
    defense_hold_draws: bool,
    /// Oranli savunma sayaci (her N tamirde 1 cizim)
    defense_slot_counter: u32,
    /// Saldiri yogunlugu: son tamir zaman damgalari (rps metrigi)
    repair_times: std::collections::VecDeque<f64>,
    // stats deltas
    last_placed: u64,
    last_attempted: u64,
    last_failed: u64,
    last_guard_hits: u32,
    last_draw_sent: u64,
    last_protect_sent: u64,
}

/// Outcome requiring loop-level plumbing (socket receiver ownership).
pub enum ConnectOutcome {
    Connected(UnboundedReceiver<SocketEvent>),
    Cleared,
    None,
}

/// CYCLE cache anahtari — tum cizim girdileri eslesirse decode+compose
/// atlanir.
#[derive(PartialEq)]
struct DrawKey {
    image_b64: String,
    width: u32,
    height: u32,
    mode: String,
    configs: Vec<String>,
}

struct DrawCache {
    key: DrawKey,
    base: BaseMode,
    coords: std::sync::Arc<Vec<crate::pixel::modes::Coord>>,
    set: std::sync::Arc<crate::pixel::modes::PixelSet>,
}

impl Core {
    pub fn new(
        cfg: Config,
        evt: UnboundedSender<BotEvent>,
        diag_tx: Option<std::sync::mpsc::Sender<String>>,
    ) -> Self {
        let telemetry =
            crate::telemetry::Telemetry::new(cfg.telemetry.enabled, cfg.telemetry.opponent_enabled);
        Self {
            protect_armed: true,
            queue: PixelQueue::new(cfg.queue.clone()),
            pacer: Pacer::new(cfg.pacer.clone()),
            protector: Protector::new(cfg.protection.clone()),
            cfg,
            evt,
            http: None,
            sock: None,
            auth: AuthData::default(),
            board_id: 0,
            user_id: -1,
            username: "Guest".into(),
            premium: false,
            logged_in: false,
            connected: false,
            chat_loaded: false,
            t_delay: 0,
            hb_due: None,
            init_warn_at: None,
            init_done: false,
            canvas: Canvas::new(),
            stats: Stats::default(),
            areas: Vec::new(),
            war_occurring: false,
            current_war_zone: "NONE".into(),
            rate: -1.0,
            ratelimited: false,
            ratelimit_clear_at: None,
            rl_strikes: 0,
            rl_last_hit: 0.0,
            pending_restart: false,
            restart_requested: false,
            last_init: None,
            pixel_time: HashMap::with_capacity(8192),
            confirm_times: VecDeque::with_capacity(256),
            confirm_ping: -1.0,
            last_pixel_packet_ms: now_ms(),
            lag_amount: 0.0,
            lag_count: 1.0,
            last_lag_ms: 0.0,
            last_queue_progress_ms: now_ms(),
            deadline: None,
            send_at: None,
            spin_window_ms: 3.0,
            retry_at: None,
            in_flight: None,
            pending_requeue: Vec::with_capacity(256),
            diag_tx,
            telemetry,
            last_draw: None,
            defense_hold_draws: false,
            defense_slot_counter: 0,
            repair_times: VecDeque::with_capacity(1024),
            is_protecting: false,
            load_data: LoadPreset::fast(),
            draw_pending: DrawPending::new(),
            drawing: false,
            draw_finished_sent: false,
            draw_started_at: None,
            draw_total_px: 0,
            pixels_this_second: 0.0,
            last_reset_ms: now_ms(),
            last_placed: 0,
            last_attempted: 0,
            last_failed: 0,
            last_guard_hits: 0,
            last_draw_sent: 0,
            last_protect_sent: 0,
            is_cycle: false,
        }
    }

    fn emit(&self, e: BotEvent) {
        let _ = self.evt.send(e);
    }

    /// Sıcak yol: `["p",[[x,y,col,brush?],...]]` paketini bayt diliminde
    /// doğrudan ayrıştırır. Başarısız olursa çağıran serde_json'a düşer.
    fn parse_pixel_list_bytes(bytes: &[u8]) -> Option<Vec<[i32; 3]>> {
        let mut i = 0;
        while i < bytes.len() && bytes[i] != b'[' {
            i += 1;
        }
        i += 1;
        while i < bytes.len() && bytes[i] != b'[' {
            i += 1;
        }
        i += 1;
        if i < bytes.len() && bytes[i] == b']' {
            return Some(Vec::new());
        }
        let mut out = Vec::new();
        let mut triple = [0i32; 3];
        let mut n = 0usize;
        while i < bytes.len() {
            let mut neg = false;
            if bytes[i] == b'-' {
                neg = true;
                i += 1;
            }
            let start = i;
            let mut v = 0i32;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                v = v.wrapping_mul(10).wrapping_add((bytes[i] - b'0') as i32);
                i += 1;
            }
            if i == start {
                i += 1;
                continue;
            }
            if neg {
                v = v.wrapping_neg();
            }
            triple[n] = v;
            n += 1;
            if n == 3 {
                out.push(triple);
                n = 0;
                // 4. alan (brush) varsa atla.
                if i < bytes.len() && bytes[i] == b',' {
                    let save = i;
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                    if i == save + 1 {
                        i = save;
                    }
                }
            }
        }
        if n != 0 || out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    /// Parses PIXEL/CANVAS packet payloads: `[[x,y,col,brush?],...]` or a flat
    /// `[x,y,col,...]` numeric array.
    fn parse_pixel_list(value: &serde_json::Value) -> Option<Vec<[i32; 3]>> {
        let arr = value.as_array()?;
        if arr.is_empty() {
            return Some(Vec::new());
        }
        if arr[0].is_array() {
            return Some(
                arr.iter()
                    .filter_map(|p| {
                        let a = p.as_array()?;
                        Some([
                            a.first()?.as_i64()? as i32,
                            a.get(1)?.as_i64()? as i32,
                            a.get(2)?.as_i64()? as i32,
                        ])
                    })
                    .collect(),
            );
        }
        // Flat layout.
        let nums: Vec<i64> = arr.iter().filter_map(|v| v.as_i64()).collect();
        Some(
            nums.chunks_exact(3)
                .map(|c| [c[0] as i32, c[1] as i32, c[2] as i32])
                .collect(),
        )
    }

    fn status(&self, msg: impl Into<String>) {
        self.emit(BotEvent::Status(msg.into()));
    }

    // ---------------------------------------------------------- //
    // Commands                                                   //
    // ---------------------------------------------------------- //

    pub async fn handle_command(&mut self, cmd: UiCommand) -> ConnectOutcome {
        match cmd {
            UiCommand::Init { board_id, auth } => self.cmd_init(board_id, auth).await,
            UiCommand::Draw {
                x,
                y,
                width,
                height,
                mode,
                configs,
                image_b64,
                protect,
                force,
                preclaim,
                full_protect,
                aggressive_mode,
                is_cycle,
            } => {
                self.cmd_draw(
                    x,
                    y,
                    width,
                    height,
                    &mode,
                    configs,
                    &image_b64,
                    protect,
                    force,
                    preclaim,
                    full_protect,
                    aggressive_mode,
                    is_cycle,
                )
                .await;
                ConnectOutcome::None
            }
            UiCommand::Cancel => {
                self.cmd_cancel();
                ConnectOutcome::None
            }
            UiCommand::Pause => {
                self.cmd_pause();
                ConnectOutcome::None
            }
            UiCommand::Start => {
                self.cmd_start();
                ConnectOutcome::None
            }
            UiCommand::Sort {
                width,
                height,
                mode,
                configs,
                image_b64,
            } => {
                self.cmd_sort(width, height, &mode, configs, &image_b64)
                    .await;
                ConnectOutcome::None
            }
            UiCommand::RenderHtml => {
                self.emit(BotEvent::HtmlRendered(
                    "ERROR:HTML render su anda desteklenmiyor (Faz 2)".into(),
                ));
                ConnectOutcome::None
            }
            UiCommand::Close => {
                self.cmd_close();
                ConnectOutcome::Cleared
            }
        }
    }

    async fn cmd_init(&mut self, board_id: u32, auth: AuthData) -> ConnectOutcome {
        if board_id == 0 {
            self.emit(BotEvent::InitFail(
                "Board bulunamadi - once bir tablo acin (orn. /7-...)".into(),
            ));
            return ConnectOutcome::None;
        }
        if !auth.is_complete() {
            self.emit(BotEvent::InitFail(
                "Giris yapilmamis: auth cookie eksik".into(),
            ));
            return ConnectOutcome::None;
        }
        log::info!("Connecting to board id {}", board_id);
        self.status(format!("Connecting to board /{board_id}..."));

        // Tear down any previous session (electron.js: pp.Close()).
        if let Some(sock) = &self.sock {
            sock.close(1000, "reinit");
        }
        self.sock = None;
        self.connected = false;
        self.init_done = false;

        self.auth = auth.clone();
        self.board_id = board_id;
        self.last_init = Some((board_id, auth.clone()));

        let http = match HttpClient::new(auth.clone(), board_id, &self.cfg.connection) {
            Ok(h) => h,
            Err(e) => {
                self.emit(BotEvent::InitFail(format!("HTTP client: {e}")));
                return ConnectOutcome::None;
            }
        };

        let (tx, rx) = mpsc::unbounded_channel::<SocketEvent>();
        match socket::connect(
            &self.cfg.connection.ws_url,
            &auth.cookie_header(),
            &auth.user_agent,
            tx,
        )
        .await
        {
            Ok(handle) => {
                self.sock = Some(handle);
            }
            Err(e) => {
                let msg = format!("WebSocket connect failed: {e}");
                log::error!("{msg}");
                self.emit(BotEvent::InitFail(msg));
                return ConnectOutcome::None;
            }
        }

        // fetchCanvasData + board PNG (Connection.Connect -> canvas.fetch).
        match self.canvas.fetch(board_id, &http, &self.cfg).await {
            Ok(info) => {
                if info.user_id == 0 && !auth.auth_key.is_empty() {
                    log::warn!("~~WARN~~ This bot is not logged in!");
                    self.logged_in = false;
                } else {
                    self.logged_in = true;
                }
                self.username = info.username;
                self.user_id = info.user_id;
                self.premium = info.premium;
            }
            Err(e) => {
                let msg = format!("Canvas load failed: {e}");
                log::error!("{msg}");
                if let Some(s) = &self.sock {
                    s.close(4001, "canvas");
                }
                self.sock = None;
                self.emit(BotEvent::InitFail(msg));
                return ConnectOutcome::None;
            }
        }

        self.http = Some(http);
        // Board 7 world war: bölge haritasını yükle (mapdata.bin)
        if self.canvas.template == Some(BoardTemplate::PixelWorldWar) && regions::ensure_loaded() {
            log::info!("Region map loaded (world war board)");
        }
        self.hb_due =
            Some(Instant::now() + Duration::from_secs(self.cfg.connection.hb_initial_delay_s));
        self.init_warn_at =
            Some(Instant::now() + Duration::from_millis(self.cfg.connection.init_response_warn_ms));
        self.stats.begin_time_ms = Some(now_ms());
        ConnectOutcome::Connected(rx)
    }

    #[allow(clippy::too_many_arguments)]
    async fn cmd_draw(
        &mut self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        mode: &str,
        configs: Vec<String>,
        image_b64: &str,
        protect: bool,
        force: bool,
        preclaim: bool,
        full_protect: bool,
        aggressive_mode: bool,
        is_cycle: bool,
    ) {
        if self.http.is_none() {
            self.status("Draw ignored: not connected");
            return;
        }
        // electron.js draw handler flags
        // HER yeni çizimde eski korumalar TEMİZLENİR — sadece yeni resim savunulur.
        self.protector.unprotect_all();
        self.queue.clear_queue(); // eski pikseller temizle
        self.pixel_time.clear(); // bekleyen onayları temizle
        self.repair_times.clear(); // savaş sayacını sıfırla
        self.queue.preclaim_enabled = preclaim;
        if !protect {
            self.protector.unprotect_all();
        }
        self.load_data = if protect {
            self.cfg.load_preset_protect.clone()
        } else {
            self.cfg.load_preset_draw.clone()
        };

        // Aggressive mode artık limiti AŞMAZ: max_pps-1 hedef, hard floor taban.
        // Eski 100/94 değerleri 5 dakikalık rate-limit cezasına yol açıyordu.
        if aggressive_mode {
            self.pacer.cfg.target_pps = self.cfg.pacer.max_pps - 1.0;
            self.pacer.cfg.min_pps = self.cfg.pacer.hard_min_pps;
        } else {
            self.pacer.cfg.target_pps = self.cfg.pacer.hard_min_pps;
            self.pacer.cfg.min_pps = self.cfg.pacer.hard_min_pps;
        }

        self.is_cycle = is_cycle;

        let bilinear = self.cfg.image.bilinear_resize;
        let mode_name = mode.to_string();
        // electron.js: force: force || mode === 'HUMAN' (Human Painter her
        // pikseli yeniden basar - skip optimizasyonu devre disi).
        let is_human = mode == "HUMAN";
        let force_final = force || is_human;

        // ---- CYCLE CACHE ----
        // Ayni girdilerle gelen cizimlerde decode+compose atlanir; boylece
        // dongu (resim bitince aninda yeniden cizim) milisaniyeler icinde
        // bastan baslar. Farkli girdi -> cache yenilenir.
        let key = DrawKey {
            image_b64: image_b64.to_string(),
            width,
            height,
            mode: mode_name.clone(),
            configs: configs.clone(),
        };
        let cached = self
            .last_draw
            .as_ref()
            .filter(|c| c.key == key)
            .map(|c| (c.base, c.coords.clone(), c.set.clone()));
        let (_base, coords, set) = match cached {
            Some(v) => v,
            None => {
                let image_owned = image_b64.to_string();
                let decoded = tokio::task::spawn_blocking(move || {
                    decode_to_pixel_set(
                        &image_owned,
                        width,
                        height,
                        bilinear,
                        crate::pixel::image::FilterMode::Standard,
                        crate::pixel::image::EffectMode::None,
                    )
                    .map(|set| {
                        let base = BaseMode::parse(&mode_name).unwrap_or(BaseMode::Rows);
                        let cfgs: Vec<ModeConfig> = configs
                            .iter()
                            .filter_map(|c| ModeConfig::parse(c))
                            .collect();
                        (base, compose(base, &cfgs, &set), set)
                    })
                })
                .await;
                let (base, coords, set) = match decoded {
                    Ok(Ok(v)) => v,
                    Ok(Err(e)) => {
                        self.status(format!("Image error: {e}"));
                        return;
                    }
                    Err(e) => {
                        self.status(format!("Image task error: {e}"));
                        return;
                    }
                };
                self.last_draw = Some(DrawCache {
                    key,
                    base,
                    coords: std::sync::Arc::new(coords),
                    set: std::sync::Arc::new(set),
                });
                let c = self.last_draw.as_ref().unwrap();
                (c.base, c.coords.clone(), c.set.clone())
            }
        };

        // ---- ImageDrawer fullProtect taktigi ----
        // Cizim baslamadan once goruntunun TUM pikselleri (renkli olanlar)
        // korunur; cizim surerken rakip alana giremez.
        // full_protect tek basina calisir; protect zaten aktif sayilir.
        let mut fullprot_count = 0usize;
        if full_protect {
            for (cx, cy) in coords.iter() {
                if let Some(c) = set.get(*cx, *cy) {
                    if c >= 0 {
                        self.register_protection(x + *cx as i32, y + *cy as i32, c);
                        fullprot_count += 1;
                    }
                }
            }
            self.status(format!("FullProtect: {} px korundu", fullprot_count));
        }

        // ---- AKILLI CYCLE ENQUEUE ----
        // Dogru renkteki pikseller yeniden BASILMAZ (slot israfi yok —
        // ayna-rakip ekonomik acidan yararlanamaz) ama KORUMA YOGUN tutulur:
        // her turda hepsi register_protection ile tazelenir. Sadece
        // uyumsuzlar (delikler/vandal) kuyruga girer. Force checkbox /
        // HUMAN modu tam baskim yapmaya devam eder.
        let mut enqueued = 0usize;
        for (cx, cy) in coords.iter() {
            let Some(c) = set.get(*cx, *cy) else {
                continue; // transparent -> skipped (STANDARD filter)
            };
            if c < 0 {
                continue; // negative colours are protect-only in JS
            }
            let nx = x + *cx as i32;
            let ny = y + *cy as i32;
            // SAVAS MODU: yogun mucadelede skip optimizasyonlari KAPANIR —
            // bayat canvas'a guvenilmez, her piksel otoriter yeniden basilir.
            let war_active = self.repair_times.len() >= 5;
            // ADIM 129 + AUTO-KORUMA: already-correct pixels get protected
            // instead of redrawn. Sadece protect=true VEYA savaş modunda koru.
            let should_protect = protect || war_active;
            if should_protect {
                self.register_protection(nx, ny, c);
            }
            let data = PixelData {
                x: nx,
                y: ny,
                col: c,
                brush: 1,
                protect,
                wars: false,
                force: force_final,
                side: 1, // BACK
            };
            self.draw_pending.add(1);
            let counter = self.draw_pending.clone();
            let resolve: ResolveFn = Box::new(move |_| {
                counter.dec();
            });
            self.place_pixel(data, Some(resolve));
            enqueued += 1;
        }
        // ---- GUVENCE: hicbir piksel enqueue edilmediyse DrawFinished gonder, donguyu devam ettir ----
        // Overlay draw_finished alip __ppjsRedraw() cagirip ayni payload'i yeniden gonderir.
        if enqueued == 0 {
            self.status("Cycle: temiz — yeniden basliyor");
            let _ = self.evt.send(BotEvent::DrawFinished);
            return;
        }
        self.drawing = true;
        self.draw_finished_sent = false;
        self.draw_started_at = Some(Instant::now());
        self.draw_total_px = enqueued;
        self.status(format!("Drawing {enqueued} pixels ({mode})"));
    }

    fn cmd_cancel(&mut self) {
        // electron.js cancel: clearQueue + unprotectAll + disarm + burst off.
        let drained = self.queue.clear_queue();
        for qp in drained {
            if let Some(resolve) = qp.resolve {
                let old = self.canvas.get(qp.data.x as u32, qp.data.y as u32);
                resolve(ResolveResult {
                    pixel: qp.data,
                    old_color: old,
                });
            }
        }
        self.protector.unprotect_all();
        self.protect_armed = false;
        self.load_data = LoadPreset::fast();
        self.drawing = false;
        self.draw_started_at = None;
        self.status("Cancelled");
    }

    fn cmd_pause(&mut self) {
        self.queue.pause();
        self.protect_armed = false;
        self.deadline = None;
        self.send_at = None;
        if let Some(qp) = self.in_flight.take() {
            // pixel not yet sent -> back to front
            self.queue.requeue_front(qp);
        }
        self.status("Paused");
    }

    fn cmd_start(&mut self) {
        self.queue.start();
        self.protect_armed = self.is_protecting;
        self.status("Started");
    }

    fn cmd_close(&mut self) {
        if let Some(sock) = &self.sock {
            sock.close(1000, "close");
        }
        self.sock = None;
        self.connected = false;
        self.protector.unprotect_all();
        self.protect_armed = false;
        self.drawing = false;
        self.draw_started_at = None;
        self.deadline = None;
        self.send_at = None;
        self.retry_at = None;
        self.in_flight = None;
        self.last_draw = None;
        self.status("Closed");
    }

    async fn cmd_sort(
        &mut self,
        width: u32,
        height: u32,
        mode: &str,
        configs: Vec<String>,
        image_b64: &str,
    ) {
        let bilinear = self.cfg.image.bilinear_resize;
        let image_b64 = image_b64.to_string();
        let mode_name = mode.to_string();
        let result = tokio::task::spawn_blocking(move || {
            decode_to_pixel_set(
                &image_b64,
                width,
                height,
                bilinear,
                crate::pixel::image::FilterMode::Standard,
                crate::pixel::image::EffectMode::None,
            )
            .map(|set| {
                let base = BaseMode::parse(&mode_name).unwrap_or(BaseMode::Rows);
                let cfgs: Vec<ModeConfig> = configs
                    .iter()
                    .filter_map(|c| ModeConfig::parse(c))
                    .collect();
                compose(base, &cfgs, &set)
            })
        })
        .await;
        match result {
            Ok(Ok(coords)) => {
                self.emit(BotEvent::Sorted(
                    coords.iter().map(|(x, y)| [*x as u16, *y as u16]).collect(),
                ));
            }
            Ok(Err(e)) => self.status(format!("Preview error: {e}")),
            Err(e) => self.status(format!("Preview task error: {e}")),
        }
    }

    // ---------------------------------------------------------- //
    // placePixel (PixelQueue.placePixel)                         //
    // ---------------------------------------------------------- //

    fn place_pixel(&mut self, data: PixelData, resolve: Option<ResolveFn>) {
        if !self.canvas.is_valid_position(data.x as i64, data.y as i64) {
            log::warn!("~~WARN~~ Skipping invalid position: {}, {}", data.x, data.y);
            if let Some(r) = resolve {
                r(ResolveResult {
                    pixel: data,
                    old_color: None,
                });
            }
            return;
        }
        if !(0..=255).contains(&data.col) {
            log::warn!("~~WARN~~ Skipping invalid color: {}", data.col);
            if let Some(r) = resolve {
                r(ResolveResult {
                    pixel: data,
                    old_color: None,
                });
            }
            return;
        }
        let col_at = self.canvas.get(data.x as u32, data.y as u32);
        if col_at == Some(color::OCEAN) {
            if let Some(r) = resolve {
                r(ResolveResult {
                    pixel: data,
                    old_color: col_at,
                });
            }
            return;
        }
        // ---- Board 7 bölge kurallari (JS placePixel) ----
        // Yasakli bolge uyarisi (bir kez) + Premium Island premium engeli.
        if self.board_id == 7 && self.cfg.warn_rule_breakage {
            if let Some(region) = self.region_at_canvas(data.x, data.y) {
                if !ALERTED_DISALLOW.load(Ordering::Relaxed) && !region.can_bot {
                    ALERTED_DISALLOW.store(true, Ordering::Relaxed);
                    log::warn!(
                        "~~WARN~~ You are botting in a disallowed area: {} @ ({},{})\nThis warning will not repeat again.",
                        region.name, data.x, data.y
                    );
                } else if !self.premium && region.name == "Premium Island" {
                    log::warn!(
                        "~~WARN~~ Your account is not premium, and the bot tried to place at {},{} on Premium Island.",
                        data.x, data.y
                    );
                    if let Some(r) = resolve {
                        r(ResolveResult {
                            pixel: data,
                            old_color: col_at,
                        });
                    }
                    return;
                }
            }
        }
        // Preclaim (kuyruğa girerken koruma) — ADIM: preclaim.
        if self.queue.preclaim_enabled && data.protect && self.protect_armed {
            self.register_protection(data.x, data.y, data.col);
        }
        // Fast path: empty queue and colour already correct.
        if !data.force && self.queue.is_empty() && col_at == Some(data.col as u16) {
            if let Some(r) = resolve {
                r(ResolveResult {
                    pixel: data,
                    old_color: col_at,
                });
            }
            return;
        }
        let qp = QueuedPixel {
            data,
            speed: self.cfg.queue.default_place_speed_ms,
            requeued: false,
            null_retry: 0,
            resolve,
        };
        let was_empty = self.queue.is_empty();
        self.queue.add_to_send_queue(qp);
        // JS: addToSendQueue boş kuyrukta queueLoop(true)'yu anında başlatır —
        // bu da goThroughPixels girişi (LQT tazeleme) demektir. Kuyruğun
        // boş -> dolu geçişinde progress'i tazele ki ilk pump sahte lag
        // tetiklemesin.
        if was_empty && !self.queue.is_empty() {
            self.last_queue_progress_ms = now_ms();
        }
    }

    /// Cache'ten beklenen rengi döndürür (karşı saldırı hedef tespiti).
    fn cached_expected_color(&self, x: i32, y: i32) -> Option<i32> {
        let cache = self.last_draw.as_ref()?;
        if x < 0 || y < 0 {
            return None;
        }
        cache.set.get(x as u32, y as u32).filter(|&c| c >= 0)
    }

    /// JS `Canvas.getRegionAt` — ocean kontrolü canvas'tan yapılır.
    fn region_at_canvas(&self, x: i32, y: i32) -> Option<regions::Region> {
        if x < 0 || y < 0 {
            return None;
        }
        let ocean = self.canvas.get(x as u32, y as u32) == Some(color::OCEAN);
        regions::region_at(x as u32, y as u32, ocean)
    }

    /// JS `Protector.protect` — canProtect uyarısı (bir kez) + koruma kaydı.
    fn register_protection(&mut self, x: i32, y: i32, col: i32) -> bool {
        if self.board_id == 7
            && self.cfg.warn_rule_breakage
            && !ALERTED_PROTECT.load(Ordering::Relaxed)
        {
            if let Some(region) = self.region_at_canvas(x, y) {
                if !region.can_protect {
                    ALERTED_PROTECT.store(true, Ordering::Relaxed);
                    log::warn!(
                        "~~WARN~~ You are protecting in a disallowed area: {} @ ({},{})\nThis warning will not repeat again.",
                        region.name, x, y
                    );
                }
            }
        }
        self.protector.protect(x, y, col, true)
    }

    /// Enqueue a protector repair (FRONT side, speed 0).
    fn enqueue_repair(&mut self, repair: PixelData) {
        let t = now_ms();
        self.repair_times.push_back(t);
        while let Some(front) = self.repair_times.front() {
            if t - *front > 1000.0 {
                self.repair_times.pop_front();
            } else {
                break;
            }
        }
        self.queue.add_to_send_queue(QueuedPixel {
            data: repair,
            speed: 0.0,
            requeued: false,
            null_retry: 0,
            resolve: None,
        });
    }

    // ---------------------------------------------------------- //
    // Queue pump (goThroughPixels + sendPixel state machine)     //
    // ---------------------------------------------------------- //

    pub fn pump(&mut self) {
        loop {
            if self.in_flight.is_some() || self.queue.paused {
                return;
            }
            if self.queue.is_empty() {
                return;
            }
            let now = now_ms();

            // ---- Lag detection (goThroughPixels) ----
            // SERT TABAN: varsayilan olarak lag duraklatmasi KAPALI — kuyruk
            // hicbir sebeple bekletilmez. Istenirse config ile acilir.
            if self.cfg.pacer.lag_stall_enabled
                && now - self.last_queue_progress_ms > self.cfg.queue.lag_queue_idle_ms
                && now - self.last_pixel_packet_ms > self.cfg.queue.lag_confirm_silence_ms
            {
                log::warn!("~~PIXELPLACE LAGGING~~");
                if now - self.last_lag_ms < self.lag_count * 2000.0 + 2000.0 {
                    self.lag_count += 1.0;
                } else {
                    self.lag_count = (self.lag_count - 1.0).max(0.0);
                }
                self.last_lag_ms = now;
                self.last_queue_progress_ms = now;
                let wait_ms = self.lag_count * self.cfg.queue.lag_wait_per_count_ms;
                self.retry_at = Some(Instant::now() + Duration::from_secs_f64(wait_ms / 1000.0));
                return;
            }
            self.last_queue_progress_ms = now;

            // ---- Fair resend scheduling (ADIM 174) ----
            if let Some(px) = self.queue.resend_queue.pop_front() {
                self.place_pixel(px, None);
                if self.queue.paused || self.in_flight.is_some() {
                    return;
                }
                if self.queue.is_empty() {
                    return;
                }
            }

            // SAVAS MODU: yogun mucadelede canvas'a guvenme — skip-ahead ve
            // selection-skip kapatilir, her piksel otoriter yeniden basilir.
            let war_active = self.repair_times.len() >= 5;

            // ---- Skip-ahead batch (up to skip_ahead_batch) ----
            // Dogru renkteki pikselleri toplu atla VE koruma kaydini tazele.
            // Onay bekleyen pikseli atlama (stale canvas onleme).
            let mut skipped = 0usize;
            while !war_active && skipped < self.cfg.confirm.skip_ahead_batch {
                let Some(front) = self.queue.peek_front_data().copied() else {
                    break;
                };
                if front.force {
                    break;
                }
                let key = pos_key(front.x, front.y);
                let col_now = self.canvas.get(front.x as u32, front.y as u32);
                let has_pending = self.pixel_time.get(&key).is_some_and(|v| !v.is_empty());
                if col_now != Some(front.col as u16) || has_pending {
                    break;
                }
                // Koruma tazele (ADIM129 paritesi — atlanan pikseller korunur)
                if front.protect && self.protect_armed {
                    self.register_protection(front.x, front.y, front.col);
                }
                let qp = self.queue.pop_front().unwrap();
                self.fire_resolve(qp.resolve, col_now, front);
                skipped += 1;
            }
            if self.queue.is_empty() {
                return;
            }

            // ---- Selection do/while (skip already-correct colours) ----
            let mut current = match self.queue.pop_front() {
                Some(q) => q,
                None => return,
            };
            loop {
                let key = pos_key(current.data.x, current.data.y);
                let col_at = self
                    .canvas
                    .get(current.data.x as u32, current.data.y as u32);
                let has_pending = self.pixel_time.get(&key).is_some_and(|v| !v.is_empty());
                let skippable = !war_active
                    && !current.data.force
                    && col_at == Some(current.data.col as u16)
                    && !has_pending;
                if skippable && !self.queue.is_empty() {
                    // Koruma tazele (atlanan pikseller korunur)
                    if current.data.protect && self.protect_armed {
                        self.register_protection(current.data.x, current.data.y, current.data.col);
                    }
                    self.fire_resolve(current.resolve, col_at, current.data);
                    current = match self.queue.pop_front() {
                        Some(q) => q,
                        None => return,
                    };
                    continue;
                }
                break;
            }

            // ---- War-zone deferral ----
            let data = current.data;
            if !data.wars && self.war_occurring && self.pixel_in_war_zone(data.x, data.y) {
                if data.protect {
                    // dedup update by coordinate (electron.js behaviour)
                    let mut updated = false;
                    for existing in self.queue.send_after_war_done.iter_mut() {
                        if existing.x == data.x && existing.y == data.y {
                            existing.col = data.col;
                            updated = true;
                            break;
                        }
                    }
                    if !updated {
                        self.queue.send_after_war_done.push(data);
                    }
                }
                let col_at = self.canvas.get(data.x as u32, data.y as u32);
                let QueuedPixel { resolve, .. } = current;
                self.fire_resolve(resolve, col_at, data);
                continue; // next pump iteration picks following pixel
            }

            // ---- Speed computation (applySpeedChanges) ----
            // NOT: Savaş express lane KALDIRILDI. 3ms flood sunucuyu
            // kilitleyip tüm onayları kesiyordu. Tamirler normal izgaradan
            // akar, öncelik FRONT kuyruk sırasından gelir.
            let now_i = Instant::now();
            let mut speed = match self.pacer.next_gap {
                Some(g) if g > 0.0 => g,
                _ => 1000.0 / self.pacer.cfg.target_pps,
            };
            let burst = self.pacer.burst_guard_delay(now, self.rate);
            speed += burst;
            if self.ratelimited {
                speed = speed.max(self.cfg.rate_limit.ratelimited_min_speed_ms);
            }
            // ---- SERT TABAN KURALI ----
            // Kuyrukta piksel oldugu surece gonderim araligi ASLA
            // 1000/hard_min_pps (12.5ms @ 80pps) uzerine cikamaz.
            // Ratelimit yavaslamasi, burst guard fazlalari, max_pixel_wait
            // dahil her seyi ezer; clamp SONRASI uygulanir (garanti).
            let mut delay = speed.clamp(0.0, self.cfg.queue.max_pixel_wait_ms);
            if self.cfg.pacer.enforce_hard_floor {
                let hard_cap = 1000.0 / self.cfg.pacer.hard_min_pps.max(1.0);
                if delay > hard_cap {
                    delay = hard_cap;
                    if self.ratelimited {
                        // Kullanicinin istegi uzerine ratelimit'te bile bas:
                        // sunucu reddederse timeout-requeue dongusu zaten geri
                        // getirir; yine de durumu logla (ban riski bilinci).
                        log::warn!(
                            "~~HARD FLOOR~~ ratelimit aktif ama >= {} pps zorlaniyor",
                            self.cfg.pacer.hard_min_pps
                        );
                    }
                }
            }

            // Hibrit zamanlama: tokio (deadline - spin_window) kadar uyur,
            // kalan son parça fire_deadline içinde spin-wait ile beklenir.
            // Eşit aralıklı gönderim: pacer'in bir sonraki mutlak slotunu
            // kullan. Overhead (send_pixel, tokio, WebView thread) telafi
            // edilmez; aksi halde 11ms'lik ritim burst'a dönüşüyordu.
            // Rate limit / burst guard aktifse adaptif gecikmeyi uygula.
            let adaptive = self.ratelimited || burst > 0.0;
            let wait_ms = if adaptive {
                delay
            } else {
                self.pacer
                    .next_send_at
                    .map(|abs| (abs - now).max(0.0))
                    .unwrap_or(delay)
            };
            let target = now_i + Duration::from_secs_f64(wait_ms / 1000.0);
            let spin = Duration::from_secs_f64(self.spin_window_ms / 1000.0);
            self.in_flight = Some(current);
            self.send_at = Some(target);
            self.deadline = Some(target.checked_sub(spin).unwrap_or(now_i));
            return;
        }
    }

    /// Timer fired: send the armed pixel (sendPixel).
    /// Timer fired: spin until the EXACT target instant (JS accurateTimeout),
    /// then send the armed pixel.
    pub async fn fire_deadline(&mut self) {
        self.deadline = None;
        let Some(target) = self.send_at else {
            // Kenar durumu: hedef anı olmadan tetiklendi -> pikseli KAYBETME,
            // kuyruğun önüne geri koy (resolve zinciri kırılmasın).
            if let Some(qp) = self.in_flight.take() {
                log::warn!("deadline fired without send_at; requeueing pixel");
                self.queue.requeue_front(qp);
            }
            return;
        };
        self.send_at = None;
        let Some(qp) = self.in_flight.take() else {
            return;
        };
        // ---- Spin-wait: hedef ana kadar meşgul bekle ----
        // NOT: yield_now KULLANILMAZ — Windows'ta ~1ms scheduler uykusu
        // yaratip ritmi bozar. Saf spin_loop (pause instr.) yeterli; pencere
        // zaten sinirli (1-8ms).
        loop {
            let now = Instant::now();
            if now >= target {
                // Uyarlanabilir pencere: aşım ölç, pencereyi ayarla.
                let overshoot_ms = (now - target).as_secs_f64() * 1000.0;
                if overshoot_ms > 0.5 && self.spin_window_ms < 10.0 {
                    self.spin_window_ms = (self.spin_window_ms * 1.5).min(10.0);
                } else if overshoot_ms <= 0.05 && self.spin_window_ms > 1.0 {
                    self.spin_window_ms = (self.spin_window_ms * 0.85).max(1.0);
                }
                break;
            }
            std::hint::spin_loop();
        }
        self.send_pixel(qp).await;
    }

    async fn send_pixel(&mut self, mut qp: QueuedPixel) {
        // ---- Connectivity verify (Connection.verify) ----
        if !self.is_connected() {
            match self.verify_wait().await {
                true => {}
                false => {
                    // JS: requeue after 2s regardless.
                    self.pending_requeue.push((now_ms() + 2000.0, qp));
                    self.retry_at = Some(Instant::now() + Duration::from_millis(2000));
                    return;
                }
            }
        }

        // ---- FRONT repair preemption (ADIM 146) ----
        if !qp.data.protect
            && self
                .queue
                .peek_front_data()
                .map(|d| d.protect)
                .unwrap_or(false)
        {
            if let Some(repair) = self.queue.pop_front() {
                qp.requeued = true;
                qp.speed = 0.0;
                self.queue.add_to_send_queue(qp);
                qp = repair;
            }
        }

        let data = qp.data;
        let col_at = self.canvas.get(data.x as u32, data.y as u32);

        // ---- Null canvas data: silent requeue with backoff (ADIM 111) ----
        if col_at.is_none() {
            let retry = qp.null_retry + 1;
            self.fire_resolve(qp.resolve, None, data);
            if retry > self.cfg.confirm.null_retries_max {
                log::warn!(
                    "~~WARN~~ Null pixel max retries reached, dropping: {}, {}",
                    data.x,
                    data.y
                );
                return;
            }
            let delay = (self.cfg.confirm.null_retry_base_ms * retry as f64)
                .min(self.cfg.confirm.null_retry_cap_ms);
            self.pending_requeue.push((
                now_ms() + delay,
                QueuedPixel {
                    data,
                    speed: delay,
                    requeued: true,
                    null_retry: retry,
                    resolve: None,
                },
            ));
            self.retry_at = Some(Instant::now() + Duration::from_secs_f64(delay / 1000.0));
            return;
        }

        // ---- Skip determination ----
        let skipped = (!data.force && col_at == Some(data.col as u16))
            || col_at == Some(color::OCEAN)
            || (!data.wars && self.war_occurring && self.pixel_in_war_zone(data.x, data.y));

        let QueuedPixel { resolve, .. } = qp;
        self.fire_resolve(resolve, col_at, data);
        if skipped {
            return;
        }

        // brushCycle disabled (ADIM 113): always the pixel's own brush.
        let send_brush = if data.brush == 0 { 1 } else { data.brush };

        // timePixel — register for confirmation matching (pixel identity only;
        // its resolve already fired at send decision like the JS flow).
        self.pixel_time
            .entry(pos_key(data.x, data.y))
            .or_default()
            .push((
                now_ms(),
                QueuedPixel {
                    data,
                    speed: 0.0,
                    requeued: true,
                    null_retry: 0,
                    resolve: None,
                },
            ));

        self.defense_slot_counter = self.defense_slot_counter.saturating_add(1);
        // Protect only at send time (armed-gated) — JS updateProtection.
        if data.protect && self.protect_armed {
            self.register_protection(data.x, data.y, data.col);
        }

        // Pacing record.
        self.pacer.record_send(now_ms(), data.protect);

        // Fail-safe (Connection.send): hard cap per second.
        let now = now_ms();
        if now - self.last_reset_ms > 1000.0 {
            self.last_reset_ms += 1000.0;
            self.pixels_this_second = 0.0;
        }
        self.pixels_this_second += 1.0;
        if self.pixels_this_second > self.load_data.fail_safe {
            log::error!(
                "~~Fail safe triggered: {}/{}~~",
                self.pixels_this_second,
                self.load_data.fail_safe
            );
            self.stop_bot("Fail safe triggered");
            return;
        }

        // Emit pixel packet.
        let wire_col = if data.col as u16 == color::OCEAN {
            color::OCEAN_WIRE
        } else {
            data.col
        };
        if let Some(sock) = &self.sock {
            sock.send(format!(
                "42[\"p\",[{},{},{},{}]]",
                data.x, data.y, wire_col, send_brush
            ));
            self.stats.socket_sent += 1;
        }

        // Statistics.
        self.stats.attempted += 1;
        self.stats.last_pos = [data.x, data.y];
        if (0..256).contains(&data.col) {
            self.stats.colors[data.col as usize] += 1;
        }
        if self.stats.first_time_ms.is_none() {
            self.stats.first_time_ms = Some(now_ms());
        }
        if data.protect {
            self.stats.repaired += 1;
            self.stats.last_repair_ms = Some(now_ms());
        }
    }

    /// Fires a resolve callback (JS resolvePixel minus the re-pump, which the
    /// main loop performs after every event anyway).
    fn fire_resolve(
        &mut self,
        resolve: Option<ResolveFn>,
        old_color: Option<u16>,
        pixel: PixelData,
    ) {
        if let Some(r) = resolve {
            r(ResolveResult { pixel, old_color });
        }
    }

    /// Periodic retry timer (lag waits, null retries, requeues).
    pub fn fire_retry(&mut self) {
        self.retry_at = None;
        let now = now_ms();
        let mut due = Vec::new();
        let mut keep = Vec::new();
        for (t, qp) in self.pending_requeue.drain(..) {
            if t <= now {
                due.push(qp);
            } else {
                keep.push((t, qp));
            }
        }
        self.pending_requeue = keep;
        for qp in due {
            self.queue.add_to_send_queue(qp);
        }
        // Re-arm retry timer when more pending remain.
        let next = self
            .pending_requeue
            .iter()
            .map(|(t, _)| *t)
            .reduce(|a, b| if b < a { b } else { a });
        if let Some(next) = next {
            let dt = (next - now).max(0.0);
            self.retry_at = Some(Instant::now() + Duration::from_secs_f64(dt / 1000.0));
        }
    }

    // ---------------------------------------------------------- //
    // Timeout scan (InternalListeners._flushTimedOutPixels)      //
    // ---------------------------------------------------------- //

    pub fn tick_100ms(&mut self) {
        // ---- FOLDER/CYCLE ADVANCEMENT ----
        // Kuyruk boş + sayaç sıfır + çizim aktif = RESİM BİTTİ.
        if self.drawing
            && !self.draw_finished_sent
            && self.draw_pending.get() == 0
            && self.queue.is_empty()
            && !self.queue.paused
            && self.in_flight.is_none()
        {
            self.drawing = false;
            self.draw_finished_sent = true;
            let _ = self.evt.send(BotEvent::DrawFinished);
        }
        // ---- SAVUNMA MODU DEGERLENDIRMESI ----
        // Cekismeli piksel sayisi esigi asarsa yeni cizim duraklatilir;
        // tum bant mevcut pikselleri tutmaya harcanir (ASLA toprak kaybetme).
        let now = now_ms();
        self.protector.prune_flips(now);
        if self.cfg.protection.defense_mode_enabled {
            let contested = self
                .protector
                .contested_count(now, self.cfg.protection.contest_window_ms);
            if !self.defense_hold_draws
                && contested >= self.cfg.protection.defense_enter_contested as usize
            {
                self.defense_hold_draws = true;
                log::warn!(
                    "🛡 SAVUNMA MODU: {} cekismeli piksel — cizim duraklatildi, tam bant tamire",
                    contested
                );
                self.status(format!("🛡 Savunma modu ({} saldiri altinda)", contested));
            } else if self.defense_hold_draws
                && contested <= self.cfg.protection.defense_exit_contested as usize
            {
                self.defense_hold_draws = false;
                log::info!("Savunma modu kapandi — cizime devam");
                self.status("Çizime devam");
            }
        }
        // Timeout scan — piksel basina esik:
        //   normal piksel : max(500ms, ping*2)   (JS ADIM 115/140)
        //   tamir pikseli : repair_retry_timeout_ms (200ms) — hizli retry,
        //                   saldiri altinda duzeltme dongusunu hizlandirir
        let now = now_ms();
        let ping = self.confirm_ping;
        let normal_timeout = if ping > 0.0 {
            (self.cfg.confirm.pixel_timeout_base_ms)
                .max(ping * self.cfg.confirm.pixel_timeout_ping_factor)
        } else {
            self.cfg.confirm.pixel_timeout_base_ms
        };
        let repair_timeout = self.cfg.confirm.repair_retry_timeout_ms.min(normal_timeout);
        let mut timed_out: Vec<QueuedPixel> = Vec::new();
        for (_, entries) in self.pixel_time.iter_mut() {
            let mut idx = 0;
            while idx < entries.len() {
                let elapsed = now - entries[idx].0;
                let is_repair = entries[idx].1.data.protect;
                let timeout_ms = if is_repair {
                    repair_timeout
                } else {
                    normal_timeout
                };
                if elapsed >= timeout_ms {
                    let (t, mut qp) = entries.remove(idx);
                    let _ = t;
                    qp.speed = qp
                        .speed
                        .max(self.rate + self.cfg.confirm.requeue_speed_rate_add_ms);
                    timed_out.push(qp);
                } else {
                    idx += 1;
                }
            }
        }
        self.pixel_time.retain(|_, v| !v.is_empty());
        for qp in timed_out {
            self.stats.failed += 1;
            self.queue.requeue_front(qp);
        }
    }

    // ---------------------------------------------------------- //
    // Socket events                                              //
    // ---------------------------------------------------------- //

    pub async fn handle_socket_event(&mut self, ev: SocketEvent) -> ConnectOutcome {
        match ev {
            SocketEvent::Open => {
                self.connected = true;
                self.hb_due = Some(
                    Instant::now() + Duration::from_secs(self.cfg.connection.hb_initial_delay_s),
                );
                self.status("Socket connected");
            }
            SocketEvent::Text(t) => self.handle_text(&t).await,
            SocketEvent::Closed(code, reason) => {
                self.connected = false;
                self.chat_loaded = false;
                self.sock = None;
                log::info!("socket closed: {:?} {}", code, reason);
                if self.cfg.connection.auto_restart {
                    self.status("Connection lost; restarting...");
                    self.retry_at = Some(Instant::now() + Duration::from_millis(500));
                    self.pending_restart = true;
                } else {
                    self.emit(BotEvent::Closed);
                    self.status("Connection closed");
                }
            }
            SocketEvent::Failed(e) => {
                self.stats.session_errors += 1;
                log::error!("socket error: {e}");
            }
        }
        ConnectOutcome::None
    }

    /// JS PacketHandler.evaluatePacket: socket.io paket kimliği, ilk `{` veya
    /// `[` karakterine kadarki prefiksdir (`0{"sid":..}`, `42["p",[..]]`...).
    fn split_socket_io(text: &str) -> (&str, Option<&str>) {
        let brace = text.find('{');
        let bracket = text.find('[');
        let pos = match (brace, bracket) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        match pos {
            Some(p) => (&text[..p], Some(&text[p..])),
            None => (text, None),
        }
    }

    async fn handle_text(&mut self, text: &str) {
        self.stats.socket_received += 1;
        let trimmed = text.trim();
        let (id, json_part) = Self::split_socket_io(trimmed);
        match id {
            // "0" / `0{...}` — socket.io OPEN
            "0" => {
                log::info!("socket.io handshake: open -> sending 40");
                if let Some(s) = &self.sock {
                    s.send("40");
                }
            }
            // keepalive probe
            "2" => {
                if let Some(s) = &self.sock {
                    s.send("3");
                }
            }
            // CONNACK -> init gönder (PacketHandler case "40")
            "40" => {
                log::info!(
                    "socket.io handshake: connack -> sending init for board {}",
                    self.board_id
                );
                self.send_init();
                self.init_warn_at = Some(
                    Instant::now()
                        + Duration::from_millis(self.cfg.connection.init_response_warn_ms),
                );
            }
            // engine.io pong / ping yönetimi tungstenite'te otomatik.
            "3" | "4" | "41" => {}
            // application message: `42[<name>,<value>]`
            "42" => {
                let Some(json) = json_part else { return };
                // Sıcak yol: PIXEL olayını serde_json yerine bayt diliminde ayrıştır.
                // Parite bozulursa (None) aşağıdaki genel ayrıştırıcıya düşer.
                if json.starts_with("[\"p\",[[") {
                    if let Some(pixels) = Self::parse_pixel_list_bytes(json.as_bytes()) {
                        self.on_pixels_list(pixels);
                        return;
                    }
                }
                // Buyuk paketler (yogun board'da binlerce piksellik PIXEL
                // yayinlari) bot gorevini ms'lerce bloklamasin: parse isini
                // thread havuzuna tasi.
                let parsed = if json.len() > 16_384 {
                    let owned = json.to_string();
                    match tokio::task::spawn_blocking(move || {
                        serde_json::from_str::<serde_json::Value>(&owned)
                    })
                    .await
                    {
                        Ok(Ok(v)) => v,
                        _ => {
                            log::warn!("Error parsing packet (large)");
                            return;
                        }
                    }
                } else {
                    match serde_json::from_str::<serde_json::Value>(json) {
                        Ok(v) => v,
                        Err(_) => {
                            log::warn!("Error parsing packet: {text}");
                            return;
                        }
                    }
                };
                let arr = match parsed.as_array() {
                    Some(a) if !a.is_empty() => a.clone(),
                    _ => return,
                };
                let name = arr[0].as_str().unwrap_or("").to_string();
                let value = arr.get(1).cloned().unwrap_or(serde_json::Value::Null);
                self.dispatch_internal(&name, value).await;
            }
            other => {
                // Bilinmeyen id'leri bir kez logla (spam önlemek için sade).
                log::debug!("socket.io frame id={other:?}");
            }
        }
    }

    fn send_init(&mut self) {
        let Some(sock) = &self.sock else { return };
        if self.auth.is_complete() {
            sock.send(format!(
                "42[\"init\",{}]",
                json!({
                    "authKey": self.auth.auth_key,
                    "authToken": self.auth.auth_token,
                    "authId": self.auth.auth_id,
                    "boardId": self.board_id,
                })
            ));
        } else {
            sock.send(format!(
                "42[\"init\",{}]",
                json!({"authId": "", "boardId": self.board_id})
            ));
        }
    }

    async fn dispatch_internal(&mut self, name: &str, value: serde_json::Value) {
        match name {
            "throw.error" => self.on_error(value).await,
            "chat.custom.message" => self.on_ratelimit_message(value),
            "rate_change" => self.on_rate_change(value),
            "ping.alive" => {
                let palive = palive::get_palive(self.t_delay, self.user_id);
                if let Some(s) = &self.sock {
                    s.send(format!("42[\"pong.alive\",\"{palive}\"]"));
                }
            }
            "server_time" => {
                if let Some(t) = value.as_f64() {
                    self.t_delay = palive::get_t_delay(t);
                }
            }
            "p" => self.on_pixels(value),
            "canvas" => self.on_canvas_packet(value),
            "canvas.alert" => {
                log::info!("~~CANVAS ALERT~~ {}", value);
            }
            "username" => {
                self.chat_loaded = true;
            }
            "areas" => self.on_areas(&value),
            "area_fight_start" => self.on_fight_start(&value),
            "area_fight_end" => self.on_fight_end(&value),
            "area_fight_zone_change" => self.on_zone_change(&value),
            _ => {}
        }
    }

    async fn on_error(&mut self, value: serde_json::Value) {
        let Some(code) = value.as_f64() else { return };
        if code == pp_error::INVALID_AUTH {
            // JS newInit(): refresh auth via relog.php then re-send init.
            log::info!("INVALID_AUTH -> refreshing auth data");
            if let Some(http) = &self.http {
                match http.relog().await {
                    Ok(Some(new_auth)) => {
                        self.auth = new_auth;
                        self.send_init();
                    }
                    _ => self.stop_bot("Could not relog. Get new auth data and try again."),
                }
            }
            return;
        }
        if code == pp_error::LOGGED_OUT {
            log::error!("Auth data was invalid; will retry.");
            if let Some(s) = &self.sock {
                s.close(4002, "logged_out");
            }
            return;
        }
        if pp_error::EXIT_CODES.contains(&code) || pp_error::FATAL_CLOSE.contains(&code) {
            let msg = format!("Fatal PixelPlace error code {code}");
            log::error!("{msg}");
            if let Some(s) = &self.sock {
                s.close(4003, "fatal");
            }
            self.stop_bot(&msg);
            return;
        }
        if code == pp_error::RATELIMITED {
            if self.ratelimited {
                return;
            }
            self.ratelimited = true;
            let now = now_ms();
            if now - self.rl_last_hit > self.cfg.rate_limit.hit_dedup_ms as f64 {
                self.rl_strikes = (self.rl_strikes + 1).min(self.cfg.rate_limit.max_strikes);
                self.rl_last_hit = now;
            }
            log::error!("~~BOT RATELIMITED~~");
            self.status("~~BOT RATELIMITED~~");
            return;
        }
        // Soft errors: log only (INVALID_COLOR, COOLDOWN, PLACING_TOO_FAST...)
        if code == pp_error::INVALID_COLOR
            || code == pp_error::COOLDOWN
            || code == pp_error::PLACING_TOO_FAST
        {
            log::warn!("PixelPlace error code {code}");
        }
    }

    fn on_ratelimit_message(&mut self, value: serde_json::Value) {
        if !self.ratelimited {
            return;
        }
        if let Some(msg) = value.as_str() {
            if let Some(rest) = msg.strip_prefix("Time left: ") {
                if let Some(num_str) = rest.strip_suffix('s') {
                    if let Ok(secs) = num_str.parse::<f64>() {
                        // JS: setTimeout(clear, secs*1000 + 3000)
                        let total =
                            secs + self.cfg.rate_limit.ratelimit_clear_extra_ms as f64 / 1000.0;
                        self.ratelimit_clear_at =
                            Some(Instant::now() + Duration::from_secs_f64(total));
                    }
                }
            }
        }
    }

    fn on_rate_change(&mut self, value: serde_json::Value) {
        let Some(rate) = value.as_f64() else { return };
        let clamped = rate.clamp(
            self.cfg.connection.rate_change_min_ms,
            self.cfg.connection.rate_change_max_ms,
        );
        // KULLANICI ISTEGI: rate 11ms sabit — sunucu degeri yalnizca loglanir
        // (referans botun "bot.rate=11'e sabitlendi" davranisi).
        let effective = self.cfg.connection.force_rate_ms.unwrap_or(clamped);
        if effective != self.rate {
            match self.cfg.connection.force_rate_ms {
                Some(f) => log::info!("~~RATE_CHANGE~~ server: {rate} -> forced {}ms (config)", f),
                None => log::info!("~~RATE_CHANGE~~ server: {rate} -> using {clamped}"),
            }
        }
        self.rate = effective;
    }

    fn on_pixels(&mut self, value: serde_json::Value) {
        let Some(pixels) = Self::parse_pixel_list(&value) else {
            return;
        };
        self.on_pixels_list(pixels);
    }

    fn on_pixels_list(&mut self, pixels: Vec<[i32; 3]>) {
        // Telemetri: non-blocking try_send; kapalıyken maliyet tek Option kontrolü.
        if let Some(t) = &self.telemetry {
            t.event("pixel", 0, self.stats.ack_pps, self.queue.len());
            for p in &pixels {
                if let Some(expected) = self.cached_expected_color(p[0], p[1]) {
                    if expected != p[2] {
                        t.opponent(p[0], p[1], p[2] as u8, "opponent_pixel");
                    }
                }
            }
        }
        // Canvas live update (SKIP-AHEAD FIX: always process).
        self.canvas.load_pixels(&pixels);

        let now = now_ms();
        let delta = now - self.last_pixel_packet_ms;
        self.last_pixel_packet_ms = now;
        if delta < self.cfg.confirm.pixel_packet_time_ms + 20.0 {
            self.lag_amount = (self.lag_amount / 2.0 - 10.0).max(0.0);
        }

        // Protector inspection -> repairs.
        let repairs = self.protector.detect_pixels(&pixels, self.confirm_ping);
        for r in repairs {
            self.enqueue_repair(r);
        }

        // Confirmation matching.
        for px in &pixels {
            let (x, y, col) = (px[0], px[1], px[2]);
            let key = pos_key(x, y);
            let Some(entries) = self.pixel_time.get_mut(&key) else {
                continue;
            };
            let Some(idx) = entries.iter().position(|(_, qp)| {
                qp.data.col == col && qp.data.brush == px.get(3).copied().unwrap_or(1)
            }) else {
                continue;
            };
            let (sent_at, qp_confirmed) = entries.remove(idx);
            self.stats.placed += 1;
            // JS: canvas'a KUYRUKTAKI renk yazilir (gelen degil)
            self.canvas
                .set(x as u32, y as u32, qp_confirmed.data.col as u16);

            // ---- KARSI SALDIRI GENISLEMESI ----
            // Tamir başarılı → 4 komşuyu kontrol et. Rakip renkli ve
            // bizim görüntü alanımızdaysa → karşı vuruş kuyruğuna ekle.
            // Böylece savaş cephesi dışa doğru genişler.
            if self.cfg.protection.contest_enabled && self.repair_times.len() >= 2 {
                for (dx, dy) in [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    let Some(expected) = self.cached_expected_color(nx, ny) else {
                        continue;
                    };
                    let actual = self.canvas.get(nx as u32, ny as u32);
                    if actual.is_some()
                        && actual != Some(expected as u16)
                        && actual != Some(color::OCEAN)
                        && self.protector.get_protected_color(nx, ny).is_none()
                    {
                        // Rakip elinde tutuyor → geri al!
                        self.enqueue_repair(PixelData {
                            x: nx,
                            y: ny,
                            col: expected,
                            brush: 1,
                            protect: true,
                            wars: false,
                            force: false,
                            side: 0,
                        });
                        self.protector.protect(nx, ny, expected, true);
                    }
                }
            }

            let delta_confirm = now - sent_at;
            let cc = self.cfg.confirm.confirm_checks;
            if self.confirm_times.len() == cc {
                let mut sorted: Vec<f64> = self.confirm_times.iter().copied().collect();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let median = sorted[sorted.len() / 2];
                self.confirm_ping = median.clamp(
                    self.cfg.confirm.ping_clamp_min_ms,
                    self.cfg.confirm.ping_clamp_max_ms,
                );
                let test = self.confirm_ping + self.cfg.confirm.above_avg_ms;
                self.lag_amount = self.lag_amount * 0.1 + (delta_confirm - test).max(0.0);
            } else {
                self.confirm_ping = delta_confirm.clamp(
                    self.cfg.confirm.ping_clamp_min_ms,
                    self.cfg.confirm.ping_clamp_max_ms,
                );
            }
            let time = delta_confirm / cc as f64;
            self.confirm_times.push_back(time);
            if self.confirm_times.len() > cc {
                self.confirm_times.pop_front();
            }
        }
        self.pixel_time.retain(|_, v| !v.is_empty());
    }

    fn on_canvas_packet(&mut self, value: serde_json::Value) {
        self.connected = true;
        if let Some(pixels) = Self::parse_pixel_list(&value) {
            self.canvas.load_canvas_packet(pixels);
        }
        if self.canvas.fully_loaded() && !self.init_done {
            self.init_done = true;
            self.init_warn_at = None;
            self.stats.begin_time_ms = Some(now_ms());
            log::info!(
                "Board /{} loaded ({}x{}) user={} premium={}",
                self.board_id,
                self.canvas.width,
                self.canvas.height,
                self.username,
                self.premium
            );
            self.emit(BotEvent::InitOk(self.board_id));
        }
    }

    fn on_areas(&mut self, value: &serde_json::Value) {
        let Some(list) = value.as_array() else { return };
        self.areas.clear();
        for el in list {
            let area = Area {
                name: el["name"].as_str().unwrap_or("").to_string(),
                x_start: el["xStart"].as_i64().unwrap_or(0) as i32,
                y_start: el["yStart"].as_i64().unwrap_or(0) as i32,
                x_end: el["xEnd"].as_i64().unwrap_or(0) as i32,
                y_end: el["yEnd"].as_i64().unwrap_or(0) as i32,
                state: el["state"].as_i64().unwrap_or(0) as i32,
            };
            if area.state == 1 {
                self.current_war_zone = area.name.clone();
                self.war_occurring = true;
            }
            self.areas.push(area);
        }
    }

    fn on_fight_start(&mut self, value: &serde_json::Value) {
        let Some(id) = value["id"].as_u64() else {
            return;
        };
        let Some(area) = self.areas.get_mut(id as usize) else {
            return;
        };
        area.state = 1;
        self.current_war_zone = area.name.clone();
        self.war_occurring = true;
    }

    fn on_fight_end(&mut self, _value: &serde_json::Value) {
        self.war_occurring = false;
        self.queue.send_war_packets();
    }

    fn on_zone_change(&mut self, value: &serde_json::Value) {
        if self.board_id != 7 {
            return;
        }
        let zone = self.current_war_zone.clone();
        let Some(area) = self.areas.iter_mut().find(|a| a.name == zone) else {
            return;
        };
        area.x_start = value["xStart"].as_i64().unwrap_or(0) as i32;
        area.y_start = value["yStart"].as_i64().unwrap_or(0) as i32;
        area.x_end = value["xEnd"].as_i64().unwrap_or(0) as i32;
        area.y_end = value["yEnd"].as_i64().unwrap_or(0) as i32;
        self.queue.send_war_packets();
    }

    fn pixel_in_war_zone(&self, x: i32, y: i32) -> bool {
        if self.board_id != 7 {
            return false;
        }
        let zone = self.current_war_zone.clone();
        let Some(area) = self.areas.iter().find(|a| a.name == zone) else {
            return false;
        };
        if area.x_start == 0 && area.y_start == 0 && area.x_end == 0 && area.y_end == 0 {
            return false;
        }
        x >= area.x_start && x <= area.x_end && y >= area.y_start && y <= area.y_end
    }

    // ---------------------------------------------------------- //
    // Misc helpers                                               //
    // ---------------------------------------------------------- //

    pub fn is_connected(&self) -> bool {
        self.sock.as_ref().map(|s| s.is_alive()).unwrap_or(false) && self.connected
    }

    async fn verify_wait(&mut self) -> bool {
        let start = Instant::now();
        while !self.is_connected() {
            if start.elapsed() >= Duration::from_millis(self.cfg.connection.verify_timeout_ms) {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(self.cfg.connection.verify_poll_ms)).await;
        }
        true
    }

    pub fn hb_tick(&mut self) {
        if let Some(due) = self.hb_due {
            if Instant::now() >= due {
                if let Some(s) = &self.sock {
                    s.send("42[\"hb\",\" \"]");
                }
                let mut rng = rand::thread_rng();
                let secs = rng.gen_range(
                    self.cfg.connection.hb_min_delay_s..=self.cfg.connection.hb_max_delay_s,
                );
                self.hb_due = Some(Instant::now() + Duration::from_secs(secs));
            }
        }
        // init response warning (PacketHandler 10s check)
        if let Some(at) = self.init_warn_at {
            if Instant::now() >= at {
                self.init_warn_at = None;
                if !self.connected {
                    log::error!("Pixelplace has not responded in 10 seconds! Verify your auth data is correct and that pixelplace is online!");
                    self.status("No response from PixelPlace (auth?)");
                }
            }
        }
        // ratelimit clearing
        if self.ratelimited {
            if let Some(at) = self.ratelimit_clear_at {
                if Instant::now() >= at {
                    self.ratelimited = false;
                    self.ratelimit_clear_at = None;
                    log::info!("~~RATELIMIT OVER~~");
                    self.status("~~RATELIMIT OVER~~");
                }
            }
        }
        // pending restart (auto_restart): loop pulls take_restart_init().
        if self.pending_restart {
            self.pending_restart = false;
            self.restart_requested = true;
        }
    }

    /// Returns the stored Init command when an automatic restart was requested
    /// (JS `sysParams.autoRestart` -> `Start()` on socket close).
    pub fn take_restart_init(&mut self) -> Option<UiCommand> {
        if !std::mem::take(&mut self.restart_requested) {
            return None;
        }
        self.last_init
            .as_ref()
            .map(|(board, auth)| UiCommand::Init {
                board_id: *board,
                auth: auth.clone(),
            })
    }

    /// Çizim timeout güvenlik ağı — takılırsa zorla sonraki resme geçer
    fn check_draw_timeout(&mut self) {
        // Cycle mode (single image loop) — disable timeout entirely
        if self.is_cycle {
            return;
        }
        if !self.drawing || self.draw_pending.get() == 0 {
            return;
        }
        let Some(started) = self.draw_started_at else {
            return;
        };
        let elapsed_s = started.elapsed().as_secs_f64();
        // Beklenen süre: piksel sayısı / hedef hız × 3 (güvenlik payı), min 10sn
        let expected_s = (self.draw_total_px as f64 / self.pacer.cfg.target_pps.max(1.0)) * 3.0;
        let min_s = 10.0f64;
        if elapsed_s <= expected_s.max(min_s) {
            return;
        }
        log::warn!(
            "⏰ DRAW TIMEOUT: {} px, {:.1}s geçti (beklenen {:.1}s) — sonraki resme geçiliyor",
            self.draw_total_px,
            elapsed_s,
            expected_s
        );
        self.status("⏰ Zorla sonraki resme geçiliyor");
        // Takılı kalan tamirleri ve çizimleri temizle
        self.queue.clear_queue();
        self.protector.unprotect_all();
        self.draw_pending = DrawPending::new(); // sıfırdan başla
        self.drawing = false;
        self.draw_started_at = None;
        self.protect_armed = false;
        let _ = self.evt.send(BotEvent::DrawFinished);
        self.draw_started_at = Some(Instant::now()); // yeni tur için resetle
    }

    pub fn stats_tick(&mut self) {
        self.check_draw_timeout();
        let placed_d = self.stats.placed.saturating_sub(self.last_placed);
        let send_d = self.stats.attempted.saturating_sub(self.last_attempted);
        let fail_d = self.stats.failed.saturating_sub(self.last_failed);
        let guard_d = self.pacer.burst_guard_hits - self.last_guard_hits;
        let draw_d = self.pacer.draw_sent.saturating_sub(self.last_draw_sent);
        let prot_d = self
            .pacer
            .protect_sent
            .saturating_sub(self.last_protect_sent);
        self.stats.ack_pps = placed_d as f64;
        self.last_placed = self.stats.placed;
        self.last_attempted = self.stats.attempted;
        self.last_failed = self.stats.failed;
        self.last_guard_hits = self.pacer.burst_guard_hits;
        self.last_draw_sent = self.pacer.draw_sent;
        self.last_protect_sent = self.pacer.protect_sent;

        let payload = json!({
            "confirm": placed_d,
            "ack_pps": self.stats.ack_pps,
            "send": send_d,
            "fail": fail_d,
            "guard": guard_d,
            "draw": draw_d,
            "repair": prot_d,
            "queue": self.queue.len(),
            "rate": self.rate,
            "target": self.pacer.cfg.target_pps,
            "ping": self.confirm_ping,
            "overhead": self.pacer.overhead,
            "gap": self.pacer.next_gap.unwrap_or(0.0),
            "iv": self.pacer.last_interval().unwrap_or(0.0),
            "protected": self.protector.len(),
            "contested": self.protector.contested_count(now_ms(), 15000.0),
            "rps": self.repair_times.len(),
        });
        self.emit(BotEvent::Stats(payload));

        if let Some(tx) = &self.diag_tx {
            let line = format!(
                "T={:.1}s gonder={} onay={} fail={} rate={} target={} ping={:.0} OH={:.1} gap={:.1} iv={:.1} guard={} kuyruk={} cizim={} tamir={}\n",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs_f64(),
                send_d,
                placed_d,
                fail_d,
                self.rate,
                self.pacer.cfg.target_pps,
                self.confirm_ping,
                self.pacer.overhead,
                self.pacer.next_gap.unwrap_or(0.0),
                self.pacer.last_interval().unwrap_or(0.0),
                guard_d,
                self.queue.len(),
                draw_d,
                prot_d,
            );
            // Dosya I/O'su logger thread'inde — bot gorevi engellenmez.
            let _ = tx.send(line);
        }
    }

    pub fn stop_bot(&mut self, reason: &str) {
        if let Some(s) = &self.sock {
            s.close(1000, reason);
        }
        self.sock = None;
        self.connected = false;
        self.deadline = None;
        self.send_at = None;
        self.in_flight = None;
        let drained = self.queue.clear_queue();
        for qp in drained {
            self.fire_resolve(qp.resolve, None, qp.data);
        }
        self.emit(BotEvent::Closed);
        self.status(format!("Stopped: {reason}"));
    }

    /// Fields the main loop inspects for reconnect handling.
    #[allow(dead_code)]
    pub fn wants_restart(&mut self) -> bool {
        std::mem::take(&mut self.restart_requested)
    }
}

#[cfg(test)]
mod tests {
    use super::Core;

    #[test]
    fn socket_io_packet_splitting_matches_js_parser() {
        // engine.io OPEN comes as 0{json} (PacketHandler id = prefix before '{')
        assert_eq!(
            Core::split_socket_io("0{\"sid\":\"lvVniAak\",\"upgrades\":[] }"),
            ("0", Some("{\"sid\":\"lvVniAak\",\"upgrades\":[] }"))
        );
        assert_eq!(Core::split_socket_io("40"), ("40", None));
        assert_eq!(Core::split_socket_io("2"), ("2", None));
        assert_eq!(
            Core::split_socket_io("42[\"p\",[1,2,3,1]]"),
            ("42", Some("[\"p\",[1,2,3,1]]"))
        );
        // regression: exact-match `text == "0"` missed the JSON-carrying frame
        let (id, _) = Core::split_socket_io("0{\"sid\":\"x\"}");
        assert_eq!(id, "0");
    }

    #[test]
    fn fast_pixel_parser_matches_serde() {
        for json in [
            r#"["p",[[1,2,3],[4,5,6,1],[-1,8,9]]]"#,
            r#"["p",[[100,200,15,4],[101,201,16,4]]]"#,
            r#"["p",[]]"#,
        ] {
            let value: serde_json::Value = serde_json::from_str(json).unwrap();
            let slow = Core::parse_pixel_list(&value[1]).unwrap();
            let fast = Core::parse_pixel_list_bytes(json.as_bytes()).unwrap();
            assert_eq!(slow, fast, "parser paritesi bozuldu: {json}");
        }
    }
}
