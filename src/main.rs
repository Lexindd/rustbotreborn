//! RapidBot - PixelPlace.io çizim botu.
//! tao penceresi + wry WebView2 ile siteyi barındırır, bot runtime'ını ayrı
//! thread'de çalıştırır ve IPC üzerinden arayüzü bağlar.

mod app;
mod bot;
mod config;
mod net;
mod pixel;
mod telemetry;

use config::Config;

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp_secs()
        .init();

    // config.toml çalışma dizininde aranır; yoksa Config::default() ile yazılır.
    let cfg_dir = std::env::current_dir().or_else(|_| {
        std::env::current_exe().map(|p| {
            p.parent()
                .map(|d| d.to_path_buf())
                .unwrap_or_default()
        })
    })?;
    let (cfg, path) = Config::load_or_create(&cfg_dir);
    log::info!("config: {}", path.display());

    app::run(cfg)
}
