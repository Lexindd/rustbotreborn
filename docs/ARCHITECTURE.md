# ARCHITECTURE.md — RapidBot mimarisi

## Proje nedir?

pixelplace.io için Rust ile yazılmış çizim/koruma botu. Davranış, referans JS
botunun (`Connection.js`, `PacketHandler.js`, `PixelQueue.js`, `Protector.js`,
`electron.js`, `preload.js`) birebir portudur. Sabitler `src/config/mod.rs`
içinde JS değerleriyle aynı tutulur.

Amaç: minimum gecikme, maksimum çizim verimi (bkz. `docs/PERFORMANCE.md`).

## Mimari / modül haritası

```
src/main.rs           giriş noktası: modülleri bildirir, config'i yükler, app::run() çağırır
src/config/mod.rs     serde Config, Config::default(), Config::load_or_create()
src/app/mod.rs        tao penceresi + wry WebView2; overlay enjeksiyonu; IPC köprüsü; bot runtime thread'i
src/app/auth_store.rs browser cookie'lerinden gelen auth'u bot-auth.json'a kaydeder/yükler
src/app/overlay.js    tarayıcı içi arayüz (include_str! ile gömülü)
src/app/ref_style.css referans botun CSS'i (include_str! ile gömülü)
src/app/ref_wrap.html referans botun HTML sarmalayıcısı (include_str! ile gömülü)
src/bot/mod.rs        Core: komut/soket/deadline/tick döngüsü, çizim ve koruma orkestrasyonu
src/bot/queue.rs      pacer + piksel kuyruğu, dedup, timeout/requeue
src/bot/protector.rs  tamir cooldown, çekişme (tug-of-war) ve savunma modu
src/bot/stats.rs      istatistik sayıçları ve zaman yardımcıları
src/net/http.rs       get-painting / canvas / relog istekleri, AuthData
src/net/socket.rs     socket.io el sıkışması + WebSocket gönderen/okuyan task'ler
src/net/palive.rs     ping.alive codec'i
src/pixel/canvas.rs   board şablonu ve tuval durumu
src/pixel/color.rs    palet / renk yardımcıları
src/pixel/image.rs    base64 decoding, resize, efekt/filtre hattı
src/pixel/modes.rs    21 taban mod ve 14 mod config'i
src/pixel/regions.rs  gömülü mapdata.bin (varint RLE), yasaklı bölge bilgisi
src/telemetry/mod.rs  CSV telemetrisi (ayrı thread, config ile kapalı)
src/bin/bench.rs      ağsız planlama benchmark'ı + stage profili (bot mantığına dokunmaz)
src/bin/quickbench.rs olay→gönderim, pacer doğruluğu, allocation ölçümü
src/bin/sim.rs        sahte saldırgan / sahte tuval simülasyonu
src/bin/golden.rs     deterministik plan hash'lerini üretir
src/simcore/mod.rs    quickbench ve sim'in ağsık simülasyon çekirdeği
assets/logo.png       overlay'de gösterilen logo (include_bytes!)
assets/mapdata.bin    bölge haritası (include_bytes!)
```

Veri akışı: `overlay.js` → IPC (`UiCommand`) → `Core` → WebSocket/HTTP →
olaylar (`BotEvent`) → `window.__ppEvent` → overlay. Bot kodu ayrı bir
thread'de kendi current-thread tokio runtime'ı ile çalışır; UI thread'i yalnızca
tao olay döngüsünü sürer.

### Çizim stratejisi (koddan tespit)

Mevcut akış **`docs/PERFORMANCE.md`'deki B) ön hesaplama (precompute-then-draw)**
stratejisidir; "anlık hesaplama" (A) değildir:

- `src/bot/mod.rs` `cmd_draw`: görsel decode + `BaseMode::generate` + `ModeConfig::apply`
  zinciri (`pixel::modes::compose`) **tek seferde** çalıştırılır.
- Üretilen `coords` ve `PixelSet`, `DrawCache`/`last_draw` içinde `Arc` ile
  saklanır; aynı payload tekrar gelirse yeniden hesaplanmaz.
- Koordinat listesi tek geçişte `PixelData`'ya dönüştürülüp kuyruğa girer;
  gönderim anında konum/renk hesabı yapılmaz, pacer hazır kuyruktan gönderir.
- `draw_finished` sonrası cycle yeniden başladığında da önbellekteki aynı
  `coords` kullanılır.

Dolayısıyla performans darboğazı gönderim döngüsü değil, **planlama/ön hesaplama
maliyeti ve bellek ayırma** tarafındadır (ölçüm altyapısı: `src/bin/bench.rs`,
sonuçlar: `docs/BENCHMARKS.md`).

## Derleme / çalıştırma

```
cargo build --release
cargo run --release
```

Windows'ta wry, WebView2 Runtime gerektirir (Edge/WebView2 yüklü olmalı).
`cargo run` sırasında `config.toml` çalışma dizininde aranır; exe'den
çalıştırıldığında exe dizini kullanılır.

## Config

- `config.toml` varsayılan ayar şablonudur; **token/cookie/auth kodu içermez**.
- Dosya yoksa veya bozuksa `Config::default()` kullanılır ve dosya yeniden yazılır.
- Yeni ayar eklenirken `src/config/mod.rs` struct alanı + `Default` değeri
  eklenir, ardından `config.toml` `Config::default()` çıktısıyla güncellenir.
- Gerçek kimlik bilgileri browser cookie'lerinden IPC ile gelir ve
  `src/app/auth_store.rs` tarafından exe yanındaki `bot-auth.json` dosyasına
  yazılır. Bu dosya `.gitignore` içindedir; asla commit edilmez.
- `pps-diagnostic.log` çalışma anında üretilir, yine ignore edilir.

## Kod kuralları

- Davranış değiştirmeden önce referans JS paritesini kontrol et.
- `assets/logo.png` ve `assets/mapdata.bin` gömülü kaynaktır; yollarını değiştirme.
- Sıcak yolda gereksiz `clone()` / `Vec` yeniden ayırma ekleme
  (bkz. `docs/PERFORMANCE.md`).
- Yorumlar TR/EN karışık; yeni kodda bulunulan dosyanın dilini takip et.
- Derleme ve `cargo clippy` temiz olmadan iş bitirilmez; log `docs/DEVLOG.md`'ye yazılır.
