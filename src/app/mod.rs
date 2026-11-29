//! Desktop shell: tao window + wry WebView (WebView2/Chromium) hosting
//! pixelplace.io with the injected overlay, plus the bot runtime thread and
//! the IPC bridge between them.
//!
//! Mirrors electron.js: devtools disabled, external hosts blocked from
//! in-app navigation, page runs with normal interaction preserved.

use std::sync::Arc;

use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

use crate::bot::{BotEvent, Core, UiCommand};
pub mod auth_store;
use crate::config::Config;
use crate::net::http::AuthData;

const OVERLAY_JS: &str = include_str!("overlay.js");
/// Referans botun birebir CSS/HTML'i (preload.js'ten çıkarıldı).
const REF_STYLE_CSS: &str = include_str!("ref_style.css");
const REF_WRAP_HTML: &str = include_str!("ref_wrap.html");
const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo.png");

fn build_overlay_script() -> String {
    let logo_b64 = base64::engine::general_purpose::STANDARD.encode(LOGO_PNG);
    OVERLAY_JS
        .replace(
            "__STYLE_CSS__",
            &serde_json::to_string(REF_STYLE_CSS).unwrap(),
        )
        .replace(
            "__WRAP_HTML__",
            &serde_json::to_string(REF_WRAP_HTML).unwrap(),
        )
        .replace("__LOGO_B64__", &logo_b64)
}

// ------------------------------------------------------------------ //
// IPC payloads (overlay -> core)                                     //
// ------------------------------------------------------------------ //

#[derive(Debug, Deserialize)]
struct IpcMessage {
    cmd: String,
    #[serde(rename = "boardID", default)]
    board_id: u32,
    #[serde(default)]
    cookies: std::collections::HashMap<String, String>,
    #[serde(default)]
    ua: String,
    #[serde(default)]
    payload: DrawPayload,
}

#[derive(Debug, Deserialize, Default)]
struct DrawPayload {
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    mode: String,
    // Referans payload adi: modeConfigs (eski "configs" da kabul edilir)
    #[serde(rename = "modeConfigs", alias = "configs", default)]
    mode_configs: Vec<String>,
    #[serde(rename = "imageData", default)]
    image_data: String,
    #[serde(default)]
    protect: bool,
    #[serde(default)]
    force: bool,
    #[serde(default)]
    preclaim: bool,
    /// ImageDrawer fullProtect taktigi
    #[serde(rename = "fullProtect", default)]
    full_protect: bool,
    /// Aggressive mode: true = 100pps, false = 84pps
    #[serde(rename = "aggressive_mode", default)]
    aggressive_mode: bool,
    /// True if single image cycle mode (no folder/gif) - disables draw timeout
    #[serde(rename = "isCycle", default)]
    is_cycle: bool,
}

fn handle_ipc(cmd_tx: &tokio::sync::mpsc::UnboundedSender<UiCommand>, body: &str) {
    let parsed: Result<IpcMessage, _> = serde_json::from_str(body);
    let msg: IpcMessage = match parsed {
        Ok(m) => {
            log::info!("ipc <- {}", m.cmd);
            m
        }
        Err(e) => {
            log::warn!("bad ipc message: {e}");
            return;
        }
    };
    match msg.cmd.as_str() {
        "init" => {
            let c = &msg.cookies;
            let mut auth = AuthData {
                auth_key: c.get("authKey").cloned().unwrap_or_default(),
                auth_token: c.get("authToken").cloned().unwrap_or_default(),
                auth_id: c.get("authId").cloned().unwrap_or_default(),
                cf_clearance: c.get("cf_clearance").cloned(),
                user_agent: msg.ua.clone(),
            };
            // ---- OTOMATIK GİRİŞ ----
            // Cookie'ler eksikse (kullanıcı browser'dan çıkış yapmış olabilir)
            // kayıtlı auth'u kullan — token sunucu tarafında geçerliyse
            // bot yine bağlanır.
            if !auth.is_complete() {
                if let Some(saved) = auth_store::load_auth() {
                    log::info!("🍪 Kayıtlı auth kullanılıyor (browser oturumu kapalı)");
                    auth.auth_key = saved.auth_key;
                    auth.auth_token = saved.auth_token;
                    auth.auth_id = saved.auth_id;
                    if auth.cf_clearance.is_none() {
                        auth.cf_clearance = saved.cf_clearance;
                    }
                }
            }
            // Auth tamam ise diske kaydet (sonraki açılışlar için)
            if auth.is_complete() {
                auth_store::save_auth(&auth);
            }
            let board = if msg.board_id > 0 { msg.board_id } else { 0 };
            let _ = cmd_tx.send(UiCommand::Init {
                board_id: board,
                auth,
            });
        }
        "draw" => {
            let p = msg.payload;
            let _ = cmd_tx.send(UiCommand::Draw {
                x: p.x,
                y: p.y,
                width: p.width,
                height: p.height,
                mode: p.mode,
                configs: p.mode_configs,
                image_b64: p.image_data,
                protect: p.protect,
                force: p.force,
                preclaim: p.preclaim,
                full_protect: p.full_protect,
                aggressive_mode: p.aggressive_mode,
                is_cycle: p.is_cycle,
            });
        }
        "cancel" => {
            let _ = cmd_tx.send(UiCommand::Cancel);
        }
        "pause" => {
            let _ = cmd_tx.send(UiCommand::Pause);
        }
        "start" => {
            let _ = cmd_tx.send(UiCommand::Start);
        }
        "sort" => {
            let p = msg.payload;
            let _ = cmd_tx.send(UiCommand::Sort {
                width: p.width,
                height: p.height,
                mode: p.mode,
                configs: p.mode_configs,
                image_b64: p.image_data,
            });
        }
        "close" => {
            let _ = cmd_tx.send(UiCommand::Close);
        }
        "render-html" => {
            // Faz 2: offscreen render. Referans akisinda preview'a hata dusmesi
            // icin cekirdek HtmlRendered hatasi dondurur.
            let _ = cmd_tx.send(UiCommand::RenderHtml);
        }
        other => log::info!("<UNIMPLEMENTED> ipc cmd: {other}"),
    }
}

// ------------------------------------------------------------------ //
// Bot event -> overlay bridge                                        //
// ------------------------------------------------------------------ //

fn emit_to_ui(webview: &wry::WebView, ev: BotEvent) {
    let payload = match ev {
        BotEvent::Status(msg) => json!({"type": "status", "msg": msg}),
        BotEvent::InitOk(board) => json!({"type": "init_ok", "board": board}),
        BotEvent::InitFail(msg) => json!({"type": "init_fail", "msg": msg}),
        BotEvent::Closed => json!({"type": "closed"}),
        BotEvent::DrawFinished => json!({"type": "draw_finished"}),
        BotEvent::HtmlRendered(value) => json!({"type": "html_rendered", "value": value}),
        BotEvent::Stats(s) => json!({"type": "stats",
            "send": s["send"], "confirm": s["confirm"], "fail": s["fail"],
            "queue": s["queue"], "rate": s["rate"], "ping": s["ping"]}),
        BotEvent::Sorted(coords) => {
            let c: Vec<Vec<u16>> = coords.iter().map(|p| vec![p[0], p[1]]).collect();
            json!({"type": "sorted", "coords": c})
        }
    };
    let script = format!(
        "window.__ppEvent && window.__ppEvent({})",
        serde_json::to_string(&payload).unwrap_or_default()
    );
    let _ = webview.evaluate_script(&script);
}

// ------------------------------------------------------------------ //
// Bot runtime thread                                                 //
// ------------------------------------------------------------------ //

const fn duration_ms(ms: u64) -> std::time::Duration {
    std::time::Duration::from_millis(ms)
}

async fn sleep_until_opt(t: Option<std::time::Instant>) {
    match t {
        Some(t) => tokio::time::sleep_until(tokio::time::Instant::from_std(t)).await,
        None => std::future::pending::<()>().await,
    }
}

fn spawn_bot_runtime(
    cfg: Config,
    mut cmd_rx: tokio::sync::mpsc::UnboundedReceiver<UiCommand>,
    evt_tx: tokio::sync::mpsc::UnboundedSender<BotEvent>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        // ---- Bot thread'ine yuksek oncelik ----
        // WebView/renderer thread'leri 11ms'lik gonderim dongusunu
        // premlpte etmesin (70pps dususlerinin son kaynagi).
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::System::Threading::{
                GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
            };
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                log::error!("tokio runtime failed: {e}");
                return;
            }
        };

        // ---- Diag logger thread (dosya I/O'su bot gorevinden ayri) ----
        let diag_tx = if cfg.diagnostic_log {
            let path = std::env::current_exe()
                .ok()
                .map(|p| p.parent().unwrap().join("pps-diagnostic.log"))
                .or_else(|| {
                    std::env::current_dir()
                        .ok()
                        .map(|d| d.join("pps-diagnostic.log"))
                });
            match path {
                Some(p) => {
                    let (tx, rx) = std::sync::mpsc::channel::<String>();
                    std::thread::spawn(move || {
                        use std::io::Write;
                        let mut file = std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(&p);
                        for line in rx {
                            match &mut file {
                                Ok(f) => {
                                    if f.write_all(line.as_bytes()).is_err() {
                                        file = std::fs::OpenOptions::new()
                                            .create(true)
                                            .append(true)
                                            .open(&p);
                                        if let Ok(f2) = &mut file {
                                            let _ = f2.write_all(line.as_bytes());
                                        }
                                    }
                                }
                                Err(_) => {
                                    file = std::fs::OpenOptions::new()
                                        .create(true)
                                        .append(true)
                                        .open(&p);
                                }
                            }
                        }
                    });
                    Some(tx)
                }
                None => None,
            }
        } else {
            None
        };

        rt.block_on(async move {
            let mut core = Core::new(cfg, evt_tx.clone(), diag_tx);
            let mut sock_rx: Option<
                tokio::sync::mpsc::UnboundedReceiver<crate::net::socket::SocketEvent>,
            > = None;
            let mut tick100 = tokio::time::interval(duration_ms(50));
            let mut tick1000 = tokio::time::interval(duration_ms(1000));
            let mut tick_hb = tokio::time::interval(duration_ms(1000));
            let skip = tokio::time::MissedTickBehavior::Skip;
            tick100.set_missed_tick_behavior(skip);
            tick1000.set_missed_tick_behavior(skip);
            tick_hb.set_missed_tick_behavior(skip);

            loop {
                let deadline = core.deadline;
                let retry_at = core.retry_at;
                tokio::select! {
                    biased;
                    cmd = cmd_rx.recv() => {
                        match cmd {
                            None => break,
                            Some(c) => match core.handle_command(c).await {
                                crate::bot::ConnectOutcome::Connected(rx) => sock_rx = Some(rx),
                                crate::bot::ConnectOutcome::Cleared => sock_rx = None,
                                crate::bot::ConnectOutcome::None => {}
                            },
                        }
                    }
                    // Gönderim önceliği: deadline, socket paketlerinin ÖNCEDE
                    // işlenir (JS accurateTimeout setImmediate önceliği ile
                    // aynı). Yoğun board'da PIXEL paket kuyruğu gönderimi
                    // geciktiremez.
                    _ = sleep_until_opt(deadline), if deadline.is_some() => {
                        core.fire_deadline().await;
                    }
                    _ = sleep_until_opt(retry_at), if retry_at.is_some() => {
                        core.fire_retry();
                    }
                    ev = async {
                        match sock_rx.as_mut() {
                            Some(rx) => rx.recv().await,
                            None => std::future::pending().await,
                        }
                    } => {
                        match ev {
                            Some(e) => {
                                if matches!(
                                    core.handle_socket_event(e).await,
                                    crate::bot::ConnectOutcome::Cleared
                                ) {
                                    sock_rx = None;
                                }
                            }
                            None => sock_rx = None,
                        }
                    }
                    _ = tick100.tick() => core.tick_100ms(),
                    _ = tick_hb.tick() => {
                        core.hb_tick();
                        // auto_restart (JS sysParams) -> yeniden Init
                        if let Some(cmd) = core.take_restart_init() {
                            if let crate::bot::ConnectOutcome::Connected(rx) =
                                core.handle_command(cmd).await
                            {
                                sock_rx = Some(rx);
                            }
                        }
                    },
                    _ = tick1000.tick() => core.stats_tick(),
                }
                core.pump();
            }
        });
    })
}

// ------------------------------------------------------------------ //
// App entry                                                          //
// ------------------------------------------------------------------ //

pub fn run(cfg: Config) -> anyhow::Result<()> {
    // Windows timer çözünürlüğü: varsayılan ~15,6 ms, 85 pps için ~11,7 ms
    // aralığı bozar. 1 ms çözünürlük iste; desteklenmiyorsa sessizce devam et.
    #[cfg(windows)]
    {
        unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) };
        log::info!("Windows timer çözünürlüğü 1 ms olarak ayarlandı");
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

    let window = WindowBuilder::new()
        .with_title("RapidBot")
        .with_inner_size(tao::dpi::LogicalSize::new(1400.0f64, 900.0f64))
        .with_min_inner_size(tao::dpi::LogicalSize::new(1000.0f64, 700.0f64))
        .with_visible(false)
        .build(&event_loop)?;

    // Channels: UI -> bot commands, bot -> UI events (via proxy).
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel::<UiCommand>();
    let (evt_tx, evt_rx) = tokio::sync::mpsc::unbounded_channel::<BotEvent>();
    spawn_bot_runtime(cfg, cmd_rx, evt_tx);

    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || {
        let mut evt_rx = evt_rx;
        while let Some(ev) = evt_rx.blocking_recv() {
            if proxy.send_event(UserEvent::Bot(ev)).is_err() {
                break;
            }
        }
    });

    let cmd_tx_ipc = Arc::new(cmd_tx);
    let overlay_script = build_overlay_script();

    let webview = WebViewBuilder::new()
        .with_url("https://pixelplace.io")
        .with_initialization_script(&overlay_script)
        // DevTools / Inspect Element kapalı (F12, context menüden Inspect vb.)
        .with_devtools(false)
        // Yalnızca pixelplace.io uygulama içinde gezinebilir.
        .with_navigation_handler(|url| {
            let allowed = url.starts_with("https://pixelplace.io")
                || url.starts_with("https://www.pixelplace.io")
                || url.starts_with("about:");
            if !allowed {
                log::info!("blocked in-app navigation: {url}");
            }
            allowed
        })
        .with_new_window_req_handler(|_url| false)
        .with_ipc_handler(move |request| {
            handle_ipc(&cmd_tx_ipc, request.body());
        })
        .build(&window)?;

    window.set_visible(true);
    window.set_maximized(true);
    window.set_focus();

    let webview = Arc::new(webview);
    let webview_for_events = webview.clone();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Bot(ev)) => {
                emit_to_ui(&webview_for_events, ev);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    })
}

/// User events delivered to the main thread from the bot runtime.
pub enum UserEvent {
    Bot(BotEvent),
}
