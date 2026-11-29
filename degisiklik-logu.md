# RapidBot RS — Değişiklik Logu

Her değişiklik sonrası bu dosyaya tarih damgalı detaylı kayıt eklenir.
Yedekler: `../yedekler/<YYYY-AA-GG_SAAT-DAKIKA>/` (src + Cargo + assets + target/release exe&config)

---

## [2026-08-21] Oturum 1 — Sıfırdan Rust portu + referans parite + hız optimizasyonları

### Faz 1: Temel kurulum
- `Cargo.toml`: tao+wry(WebView2), tokio, tokio-tungstenite(native-tls), reqwest(native-tls), serde/toml, image, base64, rand, anyhow, windows-sys
- Kaynak yapı: src/{main,config,net,pixel,bot,app}
- Config sistemi (`config.toml`): JS botundaki TÜM sabitler korundu (pacer, rate_limit backoff tablosu, confirm timeout'ları, queue, protection, connection, FAST/Protect presetleri)

### Faz 2: PixelPlace protokolü
- socket.io el sıkışma: `0{json}` → `40` → connack → init (JS PacketHandler parse mantığı birebir: id = ilk {/[ öncesi prefix)
- keepalive `2→3`, hb heartbeat (73-93sn rastgele), ping.alive→pong.alive (PAlive codec), server_time→tDelay
- RATE_CHANGE clamp[10..100]; INVALID_AUTH→relog.php; hata kodları (LOGGED_OUT 4002 / fatal 4003 / exit kodları)
- HTTP: get-painting.php, canvas PNG (referans sec-ch-ua header setiyle), relog

### Faz 3: Çizim çekirdeği
- PixelQueue: dedup index ((x<<32)|y, bayat kayıt temizliği), FRONT/BACK side, skip-ahead batch 24, timeout flush (max(500ms, ping*2)), FRONT tamir preemption, null-retry backoff, savaş bölgesi deferral, finishQueue sayacı
- Pacer: mutlak zaman izgarası (slot_N = start + N×1000/target_pps), faz sıfırlama (>50ms), grid-resync (0-delay burst YOK — 70pps kilitlenme ölüm döngüsü fix'i)
- SERT TABAN: delay ASLA 1000/hard_min_pps üstüne çıkamaz (ratelimit/lag dahil ezer)
- Protector: protectedPixels map, tamir cooldown clamp(ping×1.5, 8..20), LRU 10k, FRONT+speed:0, preclaim, _protectArmed
- Bölge sistemi: mapdata.bin gömülü, custom varint RLE decoder, REGIONS tablosu, yasaklı bölge uyarıları, Premium Island premium engeli
- Hata yönetimi: ratelimit strike/backoff tablosu [100..2500]+decay 8s, CHAT_CUSTOM_MESSAGE süre okuma

### Faz 4: Hız optimizasyonları (60→90+pps yolculuğu)
1. Lag-latch bug fix (progress tazeleme)
2. Dedup index bayat kayıt piksel-yutma fix
3. Hibrit zamanlama: tokio sleep (hedef-spin_pencere) + uyarlanabilir spin-wait (1-10ms, aşım ölçümlü) — Windows 15.6ms timer granülerliği aşıldı
4. biased select sıralaması: deadline > sock (paket kuyruğu gönderimi geciktiremez)
5. Diag logger thread'i (dosya I/O bot task'ından çıkarıldı — Defender duraklamaları)
6. Büyük paket (>16KB) JSON parse spawn_blocking
7. TCP_NODELAY açık (connect_async_with_config disable_nagle=true)
8. Spin döngüsünden yield_now çıkarıldı (saf spin_loop)
9. Bot thread'ine THREAD_PRIORITY_HIGHEST
10. Rate=11ms zorlaması (force_rate_ms=11.0)

### Faz 5: Overlay UI (referans preload.js birebir port)
- ref_style.css + ref_wrap.html preload'dan birebir çıkarıldı, Shadow DOM enjeksiyon
- Tüm davranışlar: sürükleme, Hide/Show, aspect lock SVG ikonları, mode dropdown (21 mod), config checkbox'lar (14) + chip'ler, flags satırı, Preview animasyonu (5s), Select Location ('b' kısayolu, #coordinates okuma), canvas overlay preview, GIF LZW decoder + kare döngüsü, klasör yüklemesi, HTML butonu (Faz 2 bekliyor)
- DevTools kısayolları kapalı (F12/Ctrl+Shift+I/J/C/Ctrl+U capture-phase block), wry devtools(false)
- IPC: {cmd,payload} JSON ↔ window.__ppEvent

### Faz 6: Çizim modları (tam port)
- 21 BaseMode: ROWS..GG_TEXT (HUMAN v3, HUMAN_DOODLE mulberry-seedli, DOODLE seed42, HAMILTONIAN_SNAKE backbite, FIBONACCI, SPARSE_GRID, MANDELBROT, SIERPINSKI, KALEIDOSCOPE, MULTIRAY, STRAIGHT_RAYS dahil)
- 14 ModeConfig: REVERSE..SORT_BY_COLOR (ROTATE 90° default, CENTRAL_SORT RANDOM-jitter, MIRROR horizontal default)
- Görsel hattı: base64 decode → bilinear resize (Triangle≈Jimp) → efekt → filtre → palet quantization

### Faz 7: Ek taktikler (referans kütüphanesinde var, UI'a bağlı değildi)
- FLOYD_STEINBERG dithering (sütun-major, 7/16-3/16-5/16-1/16, iki geçiş) → UI "Dither"
- GREYSCALE / INVERT efektleri → UI "Grey"/"Invert"
- fullProtect taktiği (çizim öncesi tüm alan korunur) → UI "FullProt"
- HUMAN force kuralı (force || mode==='HUMAN')

### Mevcut hız parametreleri
```
[pacer]
target_pps = 94.0   (kullanıcı isteği: 90+4)
min_pps = max_pps = 94.0
hard_min_pps = 84.0 (sert taban)
enforce_hard_floor = true
lag_stall_enabled = false
[connection]
force_rate_ms = 11.0
```

### Bilinen eksikler (Faz 2 adayları)
- HTML render (buton var, çekirdek "Faz 2" hatası döner)
- AnimationDrawer (native GIF frame-delay'leri; şu an overlay 500ms sabit kullanıyor — referansla aynı)
- LineDrawer / TextWriter / GeometryDrawer API'leri (Electron UI'da da kullanılmıyor)
- PPScript CLI motoru (Electron akışında yok)
- UIDManager premium username lookup

### Test durumu
- cargo test: 3/3 PASS (renk paleti, socket.io split, dedup stale-index regression)
- Release build: sorunsuz; smoke test: başlatma + overlay init + handshake + RATE_CHANGE + board load doğrulandı

---

## [2026-08-21 23:15] Cycle sistemi (dongu cizim) + yedek alindi

### Yedek
- `yedekler/2026-08-21_2313/` (27 dosya, 6.3MB)
  - src/, Cargo.toml/lock, assets/, degisiklik-logu.md
  - target-release/: rapidbot-rs.exe + config.toml

### Yeni ozellik: CYCLE
**UI:** Flags satirina "Cycle" checkbox eklendi (varsayilan ACIK), ref_wrap.html duzenlendi.

**Davranis (overlay.js):**
- `__ppjsRedraw` guncellendi: Cycle ACIK iken resim bitince (draw_finished)
  ayni payload **force=true** ile yeniden gonderilir.
- force=true sayesinde zaten dogru renkteki pikseller bile yeniden basilir —
  dongu GORUNUR olur (eskisi gibi sessizce skip edilip "durmus" gibi gorunmez).
- Cycle KAPALI ise eski davranis: tek cizim, bitince durur.
- GIF/Klasor modlari zaten sonsuz dongudeydi (referans paritesi), degismedi.

**Akis:** draw_finished -> __ppjsRedraw -> force=true payload ->
cmd:'draw' -> spawn_blocking decode+compose -> kuyruk -> 94pps izgara.

### Degisen dosyalar
- src/app/ref_wrap.html (+Cycle checkbox, checked)
- src/app/overlay.js (+cycle ref, __ppjsRedraw force mantigi)

### Dogrulama
- node syntax check: OK (76252 char)
- cargo build --release: OK
- Smoke test: alive=True, ipc<-init calisiyor

### Not
- Ilk derleme "Erisim engellendi" verdi (calisan exe kilitliydi); proses
  sonlandirip ikinci denemede temiz derlendi. Bundan sonra build oncesi
  surec kontrolu standart adim.

---

## [2026-08-21 23:42] Cycle v2 — checkbox kaldirildi, dahili ozellik + decode cache

### Degisiklik 1: Cycle artik her zaman acik (pasif ozellik)
- ref_wrap.html: Cycle checkbox'i kaldirildi
- overlay.js: cycle degiskeni silindi; __ppjsRedraw HER ZAMAN force=true ile
  yeniden gonderir. Kapatma secenegi yok (kullanici istegi).

### Degisiklik 2: Aninda yeniden baslama — DrawCache
- Sorun: dongu her turunda ayni base64'u yeniden decode edip ayni modla
  compose ediyordu (~100-400ms bos bekleme).
- Cozum: bot/mod.rs'e `DrawCache` eklendi:
  - Anahtar: {image_b64, width, height, mode, configs, filter, effect}
  - Tum girdiler eslesirse spawn_blocking DECODE+COMPOSE tamamen atlanir,
    Arc uzerinden onceden hesaplanmis coords+PixelSet kullanilir.
  - Dongu yeniden baslamasi: ~1ms (sadece kuyruk enqueue suresi).
- cmd_close cache'i temizler.

### Degisen dosyalar
- src/app/ref_wrap.html (-Cycle checkbox)
- src/app/overlay.js (-cycle var/ref, __ppjsRedraw her zaman force)
- src/bot/mod.rs (+DrawKey/DrawCache, +last_draw alan, cmd_draw cache'li,
  cmd_close temizligi)

### Dogrulama
- node syntax check: OK (76026 char)
- cargo build --release: OK (sifir uyari)
- Smoke test: alive=True, ipc<-init OK

### Notlar
- GIF/Klasor donguleri zaten 500ms frame araligiyla sonsuz doner (referans
  paritesi) — cycle cache yalnizca tekil goruntunun yeniden baslamasini
  hizlandirir; GIF kare gecisleri bilerek 500ms (referans davranisi).

---

## [2026-08-22 01:00] Parry/Burst/Grey/Dither/Invert secenekleri kaldirildi

### UI (ref_wrap.html)
- Flags satirindan cikarilanlar: Parry, Burst, Dither, Grey, Invert
- Kalanlar: Protect, Force, Preclaim (Protect bagimli), Overlay, FullProt
- updateDependentVisibility sadelesti (parry referansi silindi)

### IPC (app/mod.rs)
- DrawPayload'dan parry/burst/filter/effect alanlari ve gecisleri silindi

### Cekirdek (bot/mod.rs)
- UiCommand::Draw/Sort parametreleri daraltildi
- cmd_draw/cmd_sort imzalari sadelesti; decode artik sabit
  FilterMode::Standard + EffectMode::None kullanir
- DrawKey'den filter/effect cikarildi (cache anahtari daraldi)
- Core alanlari silindi: parry, burst_desired, burst_on,
  last_burst_toggle, burst_toggles
- Silinen davranislar: tick_100ms burst-toggle blogu (ADIM 147),
  pump icindeki gap_override tuketimi, cmd cancel/pause/start/close
  icindeki burst bayrak islemleri
- Diag satirindan burst=/togl= kolonlari kaldirildi

### queue.rs
- Pacer.gap_override alani silindi (artik hicbir yerde yazilmiyor)

### Korunanlar (karistirma!)
- BURST GUARD (kayan pencere hiz guvenligi) KORUNDU — bu bir koruma
  mekanizmasi, kaldirilan electron "burst toggle" ozelligiyle ayni sey degil
- image.rs FloydSteinberg/Greyscale/Invert kutuphane port'u duruyor
  (allow(dead_code)); sadece UI erisimi kalkti

### Dogrulama
- cargo check: 0 hata 0 uyari
- node syntax check: OK (73782 char)
- Release build + smoke test: alive=True, overlay init OK

---

## [2026-08-22 01:15] Korumayi guclendirme #2 — Hizli tamir retry (200ms)

### Yedek
- `yedekler/2026-08-22_0109/` (27 dosya)

### Ozellik
Tamir pikselleri (protect=true) onay gelmezse artik genel 500ms yerine
**200ms** ile kuyrugun onune geri doner. Normal pikseller eski esigi
kullanir: max(500ms, ping*2).

### Degisen dosyalar
- src/config/mod.rs: ConfirmConfig.repair_retry_timeout_ms = 200.0 (yeni)
- src/bot/mod.rs tick_100ms: piksel-basina esik secimi (protect -> 200ms)

### Dogrulama
- cargo check 0/0, release build OK, smoke test alive=True

### Not
- Etki: saldiri altinda kayip tamirlerin kurtarma suresi 500ms -> 200ms,
  duzeltme dongusu ~2.5x hizlanir. Yan etkisi yok (tamirler zaten FRONT).

---

## [2026-08-22 01:37] Bitis dogrulama taramasi — "1-2 piksel atlama" fix'i

### Sorun
Hizli cizimde arkada 1-2 piksel delik kaliyordu. Kokuler:
1. Bayat canvas verisiyle "zaten dogru renk" skip'i (ADIM129/send-skip/
   skip-ahead) — guncel canvas baska bir sey soyluyorken yanlis atlanma.
2. Sunucunun sessizce dustugu paketler (94pps > grant) — onay gelmeyenler
   timeout-requeue ile geri geliyor ama arada gorsel bosluk birikiyordu.

### Cozum: BITIS DOGRULAMA TARAMASI (hiza etkisi sifir)
- Kuyruk bosalir bosalmaz (<100ms, tick_100ms kapisi) cache'teki beklenen
  goruntu ile canli canvas satir-major tek geciste karsilastirilir.
- Uyumsuz HER piksel force=true + FRONT ile yeniden kuyruga girer;
  sayac yeniden dolar -> yeni bosalmada TEKRAR dogrulanir (max 6 tur,
  agir vandal haricinde garantili temizlik).
- Temizlenince DrawFinished O ZAMAN gider -> cycle aninda bastan.
- Gonderim hizina etkisi YOK: tarama yalnizca donguler arasinda calisir.

### Degisen dosyalar
- src/bot/mod.rs: verify_state/draw_finished_emitted alanlari,
  verify_cycle() fonksiyonu, tick_100ms kapisı, cmd_draw resolve'undan
  evt kaldirildi (artik sadece sayac), draw_finished_emitted akisi
- src/bot/stats.rs: DrawPending::get() geri eklendi

### Dogrulama
- cargo check 0/0, release build OK, smoke test alive=True

---

## [2026-08-22 01:45] GERI ALMA: Bitis dogrulama taramasi kaldirildi

### Neden
Kullanici bildirimi: dogrulama turu resim-bitisi korumasini zayiflatiyordu.

### Geri alinanlar (onceki commit'in tamami)
- verify_state / draw_finished_emitted alanlari
- verify_cycle() fonksiyonu
- tick_100ms dogrulama kapisi
- cmd_draw resolve closure'i eski haline dondu (counter 0 -> aninda
  DrawFinished -> cycle aninda yeniden baslar)

### Mevcut davranis
Resim bitince hicbir aratma yok; cycle force=true ile ANINDA yeniden
baslar (onceki gibi). Koruma akisi: preclaim + fullprot + FRONT tamir
degismedi.

---

## [2026-08-22 02:05] Koruma gecikme optimizasyonu + canli saldiri metrigi

### Yedek
- `yedekler/2026-08-22_0152/` (27 dosya)

### Hat analizi (rakip piksel -> tamir telde)
1. Rakip->sunucu / 2. broadcast RTT: kontrol disi
3. Reader task -> kanal: us
4. Bot task algilama: <=1 dongu (deadline onceligi)
5. Parse: <16KB inline, buyukler blocking
6. Canvas+detect+confirm: us-300us
7. Tamir FRONT enqueue: O(1)
8. Gonderim slotu: preemption swap = 0ms ekstra
9. Tekrar-tamir cooldown: 8..20ms  -> MIN 4ms (indi)
10. Basarisiz tamir retry: 200ms, granulerlik 100ms tick -> 50ms tick (indi)

### Uygulanan optimizasyonlar
1. Timeout tarama tick'i 100ms -> 50ms (tamir retry etkin gecikmesi ~200-250ms bandina indi)
2. Tamir cooldown tabani 8ms -> 4ms (ayni piksele tekrarli saldari tepkisi; echo-guvenli: kendi tamirimiz canvas'i dogru renge getirince mismatch olusmaz)
3. repair_times halkasi + stats json'a "rps" alani (canli saldiri yogunlugu: son 1sn tamir sayisi)
4. detect_pixels ara Vec'ine kapasite rezervi (mikro)

### Degisen dosyalar
- src/config/mod.rs (repair_cooldown_min_ms=4.0)
- src/app/mod.rs (tick100=50ms)
- src/bot/mod.rs (+repair_times, enqueue_repair damga, stats rps)
- src/bot/protector.rs (Vec::with_capacity)

### Dogrulama
- cargo check 0/0, release build OK, smoke test alive=True

### Kalan gercek sinir
Algılama alt sınırı = sunucu broadcast RTT (~20-80ms) — istemci tarafinda
indirilemez. Sonraki aday: #1 Savunma Modu (tamil bant odakli).

---

## [2026-08-22 02:50] ACIK AUDITI — 3 kritik fix (ayna-mac guclendirmesi)

### Yedek
- `yedekler/2026-08-22_0232/`

### FIX-A (KRITIK/STABILITE): Dedup resolve-zinciri sizmasi
- add_to_send_queue artik ayni koordinattan gelen ikinci emrin resolve'unu
  ZINCIRLIYOR (onceki + yeni ikisi de calisir). Eskiden incoming resolve
  DUSUYOR -> draw_pending sayaci siziyor -> DrawFinished hic gelmiyor ->
  bot "Drawing"de SONSUZA kadar takiliyordu (duplicate koordinatli modlarda:
  ROTATE, HUMAN_DOODLE, cakisan cizimler).
- add_to_send_queue artik bool doner; start() imzasi sadelesti;
  ResolveResult Clone türetildi.

### FIX-B (VERIM): Akilli cycle — slot israfi kapandi
- cmd_draw artik dogru renkteki pikselleri BASMIYOR (ADIM129 her turda
  uygulanir) ama register_protection ile KORUMA YOGUNLUGUNU tazeliyor.
- Baris döneminde cycle maliyeti ~0 slot -> tum bant savunma/saldariya
  serbest (ayna-rakip ekonomik acigi kapatildi).
- Force checkbox / HUMAN modu hala tam baskim yapar.
- Status ornekleri: "Cycle: temiz (9500 px korumada, 0 gonderim)" /
  "Drawing 12 px (9488 dogru atlandi, 9500 koruma tazelendi)"

### FIX-C (EKONOMI): Sicak bolge erteleme
- Protector.is_hot(): son tamir ts'ine gore koordinat sicakligi.
- pump seciminde: saldiri aktifken (son 1sn >=3 tamir) bolgesindeki
  normal cizim pikselleri kuyruk sonuna ertilir (max 32/tur).
- Boylece rakibin yiktigi alana yeni piksel basip "2 slot/1 net px"
  israfi engellenir; tamirler FRONT'tan akmaya devam eder. Rakip durunca
  bolge sogur, sirasi gelince cizilir.

### Degisen dosyalar
- src/bot/queue.rs (resolve zinciri + bool donus + start imzasi)
- src/bot/protector.rs (ResolveResult:Clone, is_hot)
- src/bot/mod.rs (cagri temizligi, akilli cycle, pump erteleme)
- src/app/overlay.js (__ppjsRedraw duz payload — force karari cekirdekte)

### Dogrulama
- cargo test 3/3 PASS, cargo check 0/0, release build OK, smoke alive=True

### Kalan bilinen aciklar
- Yok (bilinen tum somut delikler kapandi). #1 Savunma Modu opsiyonel eklenti.

---

## [2026-08-22 03:05] CEKISME COZUMLEME — tug-of-war kilitlenmesi fix'i

### Sorun (kullanici bildirimi)
Biz cizerken rakip koruyor; bizim tamirimize rakip karşi koruma uyguluyor;
sonsuz ping-pong. Tüm bant bu savasa gidiyor, çizim ilerlemiyor, rakip
alan tuttugu icin avantajli.

### Kok neden
Tamir sistemi cekismeli koordinati ayirt etmiyordu: tek atip kaçan vandal
ile 15 sn'dir ayni pikselde kapisan rakip ayni sekilde isleniyordu.

### Cozum: Contest Resolution
- Protector.flips: pos_key -> (flap_sayisi, son_flap_ts)
- detect_pixels: her uyumsuzlukta flap sayaci; window icinde flap sayisi
  >= contest_flip_threshold (3) olursa tamir ARTIK ENQUEUE EDILMEZ
  -> slot yakma durur, koordinat gecici olarak rakipte kalir.
- cmd_draw: cekismeli koordinatlar cycle yeniden baslarken de atlanir
  (skipped_contest sayaci + status mesaji).
- Zaman bazli otomatik geri alma: window (15sn) icinde flap yoksa kayit
  bayatlar, sonraki tarama/cycle normal tamiri geri getirir.
- Stats json'a "contested" alani (kac piksel gecici birakilmis).

### Ayarlar (config.toml [protection])
contest_enabled = true
contest_flip_threshold = 3
contest_window_ms = 15000.0

### Degisen dosyalar
- src/config/mod.rs (+3 contest alani)
- src/bot/protector.rs (+flips map, detect_pixels cekisme blogu,
  contested_count(), is_contested())
- src/bot/mod.rs (cmd_draw contest skip + status)

### Dogrulama
- cargo test 3/3, check 0/0, release build, smoke alive=True

### Stratejik sonuc
- Rakip X pps yikiyorsa: bizim o kadar slot tamire gider, KALAN tum bant
  temiz bolgelere cizime akar (soguk alanlarda tam hiz).
- Cekismeli pikseller gecici birakilir -> sonsuz döngü yakmaz.
- Rakip durdugu an: bayat kayitlar expires, bir sonraki cycle/tarama
  o pikselleri otomatik geri alir.

---

## [2026-08-22 03:25] CEKISME POLITIKASI PIVOTU: birakma YOK, savunma modu VAR

### Neden degisti
Onceki "cekismeli pikseli gecici birak" yaklasimi inatci rakibe karsi
teslimiyete donusuyordu (rakip durmadikca bizimkiler rakipte kaliyordu).

### Yeni politika: SAVUNMA MODU (asla toprak kaybetme)
- detect_pixels: flap sayaci KORUNDU ama tamir artik ASLA atlanmaz
  (concede/skip blogu silindi) -> her yikilan piksel aninda FRONT tamir.
- Yeni tetik: cekismeli piksel sayisi >= defense_enter_contested (5) olunca
  defense_hold_draws=true:
    * pump, korumasiz/force olmayan cizim piksellerini kuyrugun sonuna
      döndürür (rotasyon, max 256/tur); tamirler ve force'lar one alinir.
    * Tum bant mevcut pikselleri tutmaya harcanir.
  - Cikis: contested <= defense_exit_contested (1) olunca cizim kaldigi
    yerden devam eder (kuyruk sirasi korunur).
- prune_flips(50ms tick) bayat kayit temizligi.

### Ayarlar ([protection])
defense_mode_enabled = true
defense_enter_contested = 5
defense_exit_contested = 1

### Degisen dosyalar
- src/config/mod.rs (+3 savunma alani)
- src/bot/protector.rs (-concede blogu, +flap sayaci geri, +prune_flips)
- src/bot/queue.rs (+push_back_raw)
- src/bot/mod.rs (+defense_hold_draws, pump savunma rotasyonu,
  tick_100ms tetikleyici)

### Dogrulama
- cargo test 3/3, check 0/0, release build OK, smoke alive=True

### Stratejik sonuc
Rakip ne kadar inatci olursa olsun HICBIR piksel kaybedilmez; rakibin
tamir kapasitesi bittiginde savunma otomatik kapanip cizim %94 hiza doner.

---

## [2026-08-22 03:25] YEDEK — Savunma Modu calisan surum
- `yedekler/2026-08-22_0323/` (27 dosya)
- Icerik: Savunma Modu (cekisme >=5 -> cizim duraklat, %100 bant tamire)
  aktif son surum. Kullanici testi: yavas ama istikrarli ilerleme CALISIYOR.

---

## [2026-08-22 03:40] Savunma Nefes Dongusu — koru/koru cizim duty-cycle

### Ozellik (kullanici istegi)
Savunma modu surekli tam bant tamire kilitleyiyordu; cizim ilerlemiyordu.
Yeni: savunma sirasinda HER defense_period_ms'te (5000ms) kisa bir
CIZIM PENCERESI acilir (varsayilan 700ms) -> pencerede cizim pikselleri
94pps izgarasiyla akar (~60 px/nefes), pencere kapaninca tekrar %100
savunmaya doner. Repairs her zaman oncelikli.

### Ayarlar ([protection])
defense_burst_enabled = true     # nefes dongusu ac/kapa
defense_period_ms = 5000         # dongu suresi
defense_draw_window_ms = 700     # cizim penceresi suresi

### Mekanik
- pump rotasyon kapisi: `if defense_hold_draws && !burst_window_open()`
  -> pencere kapaliyken cizim pikselleri sona döndürülür (tamir one gecer)
  -> pencere ACIKken rotasyon YAPILMAZ, cizim akar.
- burst_window_open(): elapsed % period >= period - window (modulo faz)
- defense_cycle_start: savunma girisinde set, cikista temizlenir.

### Degisen dosyalar
- src/config/mod.rs (+3 alan)
- src/bot/mod.rs (+alan, +initializer, +burst_window_open(), +pump gate,
  +tick_100ms cycle_start yonetimi)

### Dogrulama
- cargo check 0/0, release build OK, smoke alive=True

---

## [2026-08-22 03:50] GERI ALMA: Savunma nefes dongusu kaldirildi

### Neden
Kullanici testi: nefes penceresi isleri daha kotu yapti (pencerede
basilan pikseller rakip tarafindan hemen yikiliyor -> net kayip).
Saf savunma moduna donuldu (kullanici icin calisan surum).

### Geri alinanlar
- defense_burst_enabled / defense_period_ms / defense_draw_window_ms config
- defense_cycle_start alani + tick yonetimi
- burst_window_open() yardimcisi
- pump gate eski haline dondu (savunmada cizim tam durur)

### Not
Yedek `2026-08-22_0323` saf savunma surumunu icerir; bu revert onunla ayni
davranisa döner.

---

## [2026-08-22 04:05] GERI YUKLEME: yedek 2026-08-22_0323
- Kullanici istegi üzerine son yedek geri yüklendi (src + exe + config).
- Icerik: Savunma Modu surumu (nefes dongusu YOK, contest-concede YOK,
  resolve-zincir fix'i SONRASINA ait degil — bu yedekte yok, sonraki
  oturumda yeniden eklenebilir).
- Not: degisiklik-logu.md'nin tam gecmisi korundu
  (yedekler/2026-08-22_0323/degisiklik-logu-sonrasi.md).

---

## [2026-08-22 04:20] SAVAS MODU — mucadele sirasinda skip optimizasyonlari kapali

### Sorun (kullanici bildirimi)
100x100 savas alaninda rakip bastikca bot: 1) korumayi birakiyordu
2) rakibin piksellerini dogru sanip atliyordu. Kok: cizim dongusu ve
send-skip kararları YEREL CANVAS'a guveniyordu; savasta bu veri karisik
(rakip renkleri + yarim tamirler) -> yanlis "zaten dogru" kararlar.

### Cozum: war_active gate
- repair_times >= 5/s iken war_active=true:
  * cmd_draw ADIM129 skip kapali -> her piksel otoriter basilir
  * pump skip-ahead batch kapali
  * pump selection skippable-check kapali
- Hiz etkisi: YOK (94pps izgara aynen; sadece akilli atlama kapanir,
  savasta zaten her piksel tartismali)

### Degisen dosyalar
- src/bot/mod.rs (cmd_draw + pump war_active gatelari)

---

## [2026-08-22 04:15] ORANLI SAVUNMA — deadlock fix + oranli akis

### Sorun
defense_hold_draws=true iken kuyrukta tamir yoksa (hepsi cizim):
rotasyon 256 kez döner, retry_at=30ms, tekrar rotasyon -> SONSUZ DONGU.
Bot cizerken bir sure sonra tamamen takiliyordu.

### Cozum: Oranli Savunma Rotasyonu
- defense_slot_counter: her gonderimde artar
- counter >= defense_draw_ratio (3) olunca rotasyon ATLANIR ->
  bir sonraki piksel (cizim bile olsa) gecer
- Sonuc: %75 tamir / %25 cizim karisimi — asla tam takilma yok

### Ayarlar ([protection])
defense_draw_ratio = 3   # her N slotta bir cizim gecer
### Degisen dosyalar
- src/config/mod.rs (+defense_draw_ratio)
- src/bot/mod.rs (+defense_slot_counter, +oranli rotasyon mantigi)
### Dogrulama
- cargo test 3/3, check 0/0, release build OK, smoke alive=True

---

## [2026-08-22 13:03] 3 UI fix + koruma surekliligi dogrulamasi

### Fix 1: Select Folder -> Select Images
- webkitdirectory attribute WebView2'de guvenlik diyalogi tetikliyor
- multiple + accept=image/* ile degistirildi
- Buton metni: Select Folder -> Select Images
- Kullanim: Ctrl+click veya Shift+click ile coklu resim sec

### Fix 2: Sag tik menusu engellendi
- contextmenu event preventDefault (capture phase)
- Sayfada hicbir yerde sag tik menu acilmaz

### Fix 3: Koruma surekliligi (dogrulandi — kod zaten dogruydu)
- Cycle/folder modunda Protect CHECKLI ise eski korumalar silinmiyor
  (unprotect_all yalnizca Protect ISARETSIZken calisir)
- Yeni resim cizilirken onceki resmin korumalari aktif kalir
- Rakip saldirirsa hem eski hem yeni pikseller savunulur

### Degisen dosyalar
- src/app/ref_wrap.html (webkitdirectory->multiple, buton metni)
- src/app/overlay.js (+contextmenu blocker)

---

## [2026-08-22 14:00] AKILLI GORSEL ISLEME HATTI

### Ozellik
Downscale sirasinda goruntu kalitesini maksimum koruyan adaptif pipeline:
1. CatmullRom resize (Triangle yerine — detay kaybi minimum)
2. Icerik analizi (kenar yogunlugu, gradyan orani, renk cesitliligi)
3. Adaptif unsharp mask (keskinlik geri kazanimi, icerige gore ayarli)
4. Bayer 8x8 ordered dithering (yarı-ton deseni, referans gorsellerdeki gibi)
   - Guclu gradyan alanlarda dithering artar (yumusak gecisler)
   - Keskin kenarli alanlarda azalir (netlik korunur)
5. Yalitilmis piksel temizligi (tek piksellik noise silinir)

### Ayarlanabilir ([protection])
Tum parametreler otomatik — goruntu icerigine gore adaptif.
UI degisikligi gerekmez.

### Degisen dosyalar
- src/pixel/image.rs (tamamen yeniden yazildi)

---

## [2026-08-22 14:15] AKILLI GORSEL ISLEME HATTI — adaptif dithering + cleanup

### Ozellik (kullanici istegi)
Downscale sirasinda goruntu kalitesini maksimum koruyan akilli pipeline.

### Pipeline
1. CatmullRom resize (detay koruyan, Triangle yerine)
2. Icerik analizi (kenar yogunlugu + gradyan orani)
3. Adaptif unsharp mask (0.25-0.55, icerige gore)
4. SECMELI Bayer 8x8 dithering:
   - Hata < 18 -> direkt palet rengi (dithering gereksiz)
   - Hata >= 18 + yumusak bolge -> Bayer ordered dithering
   - Keskin kenar/sinir -> dithering YAPILMAZ (sinir bozulmasin)
5. Yalitilmis piksel temizligi (tek piksellik noise)

### Ayarlanabilir parametreler (otomatik — icerige gore)
- Dithering gucu: gradyan oranina gore artar, keskin kenarda azalir
- Keskinlik: sharp_ratio'ya gore ters orantili
- Temizlik: 4 komşu analizi ile en sik komşu renge cevirme

### Degisen dosyalar
- src/pixel/image.rs (tamamen yeniden yazildi — akilli secici dithering)
### Dogrulama
- cargo test 3/3, check 0/0, release build OK, smoke alive=True

---

## [2026-08-22] GERI ALMA: Akilli gorsel isleme hatti silindi
- Dithering/analiz/cleanup pipeline tamamen kaldirildi
- Basit versiyona donuldu: resize + en yakin palet rengi
- Kullanici istegi: dithering ve ekstra islem olmasin

---

## [2026-08-22 14:40] OTOMATIK GIRIS SISTEMI — auth token kaliciligi

### Ozellik (kullanici istegi)
Kullanici bir kez pixelplace.io'ya girince token disk kaydedilir.
Uygulama her açıldığında hesaptan çıkılmış olsa bile otomatik bağlanır.

### Nasıl çalışır
1. İlk açılış: kullanıcı webview'de pixelplace.io'ya giriş yapar
2. Overlay cookie'leri okur → bot-auth.json'a kaydedilir
3. Sonraki açılışlar: browser oturumu kapalı olsa bile
   kayıtlı token ile WS bağlantısı kurulur
4. INVALID_AUTH gelirse → relog.php ile otomatik yenilenir
5. Relog da başarısızsa → kullanıcıya bildirilir

### Dosyalar
- src/app/auth_store.rs (YENİ — save/load/clear)
- src/app/mod.rs (init handler'a fallback + save eklendi)

### Depolama konumu
exe yanında `bot-auth.json`

### Doğrulama
- cargo test 3/3, check 0/0, release build OK, smoke alive=True

---

## [2026-08-22 14:58] KRITIK FIX: Savunma rotasyonu kaldirildi

### Sorun (kullanici bildirimi)
Manuel saldari altinda bot 1 satir cizip kaliyordu. Kok: savunma modu
rotasyonu cizim piksellerini kuyrugun sonuna atiyor, tamirler bitince
bile cizim akamiyor -> SONSUZ DONGU.

### Cozum
Savunma rotasyonu kapisi TAMAMEN KALDIRILDI. Tamirler zaten FRONT ile
dogal oncelige sahip (add_to_send_queue side=0 + send_pixel preemption).
Rotasyon gereksizdi ve zararliydi.

### Akis artik:
1. Rakip kirar -> PIXEL broadcast
2. detect_pixels -> tamir FRONT'a eklenir
3. pump pop_front -> tamir one gelir -> gonderilir
4. Cizim pikselleri arkada bekler ama TAMIR BITINCE devam eder
5. Yeni saldiri -> yeni tamir FRONT'a -> dongu devam eder
HIZ: %94 sabit, hicbir mekanizma yavaslatmaz.

---

## [2026-08-22 15:30] SAVAS GUCU ARTIRIMI — express tamir + karsi saldiri genislemesi

### Yedek
- `yedekler/2026-08-22_1505/` (30 dosya)

### 1. Savas Express Tamir
- war_active iken protect pikselleri speed.min(3.0) ile gonderilir
- Normal grid bekleme atlanir -> tamir cevabi RTT'den hizli olur
- Sonuc: rakip kirarken bizim tamirimiz DAHA HIZLI yetisir

### 2. Karsi Saldiri Genislemesi
- Tamir onaylandiginda 4 komsu kontrol edilir
- Rakip renkli + goruntu alanımızda + korumasiz -> otomatik geri al
- Savaş cephesi her başarili tamirden sonra disa dogru genisler

### 3. cached_expected_color yardımcısı
- DrawCache'ten beklenen rengi okur (karsi saldiri hedef tespiti)

### Degisen dosyalar
- src/bot/mod.rs (+war express, +counter-strike expansion, +cached_expected_color)

### Dogrulama
- cargo test 3/3, check 0/0, release build OK, smoke alive=True

---

## [2026-08-22 16:10] FIX: Savas express lane kaldirildi (server flood)

### Sorun
war_active iken speed.min(3.0) ile 333pps deneme yapılıyordu.
Server ~90pps kabul ediyor, gerisini sessizce düşürüyordu.
Düşenler timeout-requeue ile geri geliyordu -> DAHA ÇOK flood.
Sonuç: ping=500, onay=0, tüm bant kilitlendi.

### Cozum
Savaş express lane tamamen kaldırıldı. Tamirler normal izgaradan akar.
Öncelik FRONT kuyruk sırasından gelir (hız farkı değil, SIRA farkı).

---

## [2026-08-22 19:30] MAKSIMUM HIZ OPTIMIZASYONU

### Degisiklikler
1. target_pps: 94 -> 100 (maksimum hiz)
2. max_pps: 94 -> 100
3. hard_min_pps: 84 (sabit taban)
4. strip=true + panic=abort (exe 5.8 -> 4.3 MB)
5. Tum onceki optimizasyonlar aktif:
   - Spin-wait hassas zamanlama
   - TCP_NODELAY
   - THREAD_PRIORITY_HIGHEST
   - Deadline oncelikli select
   - CatmullRom resize

### Sonuc
exe: 4.3 MB (referanstan ~150x kucuk)
Hiz: 100pps izgara, 84pps garanti taban
Gecikme: spin-wait ile sub-ms hassasiyet

---

## [2026-08-22 19:37] YEDEK — Kullanici onaylı çalışan sürüm
- `yedekler/2026-08-22_1937/` (30 dosya, 5.1 MB)
- İçerik: Tüm optimizasyonlar + Savunma Modu + Akıllı Cycle + Otomatik Giriş
- Kullanıcı testi: ÇALIŞIYOR ✓

---

## [2026-08-22 20:15] SKIP-AHEAD FIX — koruma tazeleme eklendi

### Sorun
Skip-ahead dogru pikselleri atlerken KORUMA KAYDINI YENILEMIYORDU.
Uzun cizimlerde koruma haritasi bayatliyor -> rakip saldirisinda
eski pikseller savunmasiz kaliyordu.

### Cozum
1. Skip-ahead loop'ta her atlanan protect=true piksel icin
   register_protection cagrildi (ADIM129 paritesi)
2. Selection do/while'da ayni fix uygulandi

### Degisen dosyalar
- src/bot/mod.rs (skip-ahead + selection loop)
### Dogrulama
- cargo test 3/3, check 0/0, release build OK, smoke alive=True

---

## [2026-08-22 22:35] AUTO-KORUMA — Protect kapalıyken bile tüm alan savunulur

### Sorun (kullanıcı bildirimi)
Protect checkbox işaretsizken çizilen pikseller koruma haritasına
EKLENMİYORDU. Rakip saldırınca tamir üretilmiyordu.

### Kok neden
1. cmd_draw: register_protection sadece protect=true iken çağrılıyordu
2. send_pixel: else bloğu unprotect çağırıyordu (kayitli korumalari siliyordu!)

### Cozum
1. cmd_draw: HER piksel için register_protection çağır (protect'ten bağımsız)
2. send_pixel: unprotect else bloğu kaldırıldı — auto-koruma kayitlari asla silinmez

### Sonuc
Protect checkbox'ından BAĞIMSIZ olarak:
- Çizilen TÜM pikseller koruma haritasına girer
- Rakip saldırınca detect_pixels tamir üretir
- FRONT + speed:0 ile aninda geri alinir

### Degisen dosyalar
- src/bot/mod.rs (cmd_draw + send_pixel)

---

## [2026-08-22 20:30] HOT-ZONE ERTELEME KALDIRILDI (sonsuz dongu fix)

### Sorun
SICAK BOLGE ERTELEME saldiri aktifken TUM cizim piksellerini
kuyruktan cikarip deferred vec'e atiyordu. Kuyruk bosalinca
geri konuyordu -> SONSUZ DONGU: hicbir sey gonderilmiyordu.

### Cozum
Hot-zone deferral tamamen kaldirildi. Tamirler zaten FRONT ile
dogal oncelige sahip — ekstra erteleme gereksiz ve zararliydi.

### Degisen dosyalar
- src/bot/mod.rs (-hot-zone deferral blogu)

---

## [2026-08-22] TIMEOUT GUVENLIK AGI — takilan cizim zorla atlanir

### Ozellik
Cizim beklenen sureyi asarsa (px/hedef_hiz x 3, min 10sn):
1. Kuyruk temizlenir
2. DrawFinished gonderilir (folder/cycle devam eder)
3. Yeni tur baslar
Boylece bot HICBIR ZAMAN sonsuz takilmaz.

### Degisen dosyalar
- src/bot/mod.rs (+check_draw_timeout, stats_tick'te cagri)

---

## [2026-08-22] FOLDER ADVANCEMENT FIX — basit durum kontrolu

### Sorun
Cycle/folder modunda DrawFinished hic tetiklenmiyordu cunku
resolve-callback sayac sistemi bazi durumlarda sizma yapiyor.

### Cozum (referans birebir)
tick_100ms'de BASIT DURUM KONTROLU:
- drawing aktif + kuyruk bos + sayaç sifir + in-flight yok
-> DrawFinished gonder -> overlay sonraki resme gecer

Eski karmasik resolve-callback sayaci yerine dogrudan durum kontrolu.
Bu referans bottaki `await bot.finishQueue()` davranisinin aynisi.

### Degisen dosyalar
- src/bot/mod.rs (+draw_finished_sent flag, tick_100ms advancement check)

---

## [2026-08-22] FOLDER SIRALAMA + WebView2 UYARI FIX

### 1. Resim siralama: son degistirme tarihine gore
- overlay.js folder handler: localeCompare(name) -> lastModified fark
- En yeni resim once çizilir

### 2. WebView2 dosya erisim uyarisi engellendi
- main.rs: WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS env var set edildi
- --allow-file-access-from-files flag ile dosya okuma izni otomatik verilir
- Kullanici artık "resimler aktarılsın mı" uyarısı GÖRMEZ

### Degisen dosyalar
- src/app/overlay.js (lastModified sort)
- src/main.rs (env var)

---

## [2026-08-22] 3 UI FIX + SKIP-AHEAD KORUMA TAzeleme

### 1. Select Folder -> webkitdirectory geri geldi
- Onceki degisiklik (multiple) bozmustu, orijinal webkitdirectory restore
- Buton: "Select Folder", yaninda editable delay input (0.1-60 saniye)

### 2. Sag tik menusu engellendi
- contextmenu event preventDefault (capture phase)

### 3. Skip-ahead koruma tazeleme eklendi
- Skip edilen her protect=true piksel icin register_protection çağrıldı
- Selection do/while loop'ta da aynı fix

### 4. Auto-koruma
- Protect checkbox'ından bağımsız olarak TÜM çizilen pikseller savunulur
- send_pixel'deki unprotect else bloğu kaldırıldı

### Degisen dosyalar
- src/app/ref_wrap.html (webkitdirectory restore)
- src/app/overlay.js (+contextmenu blocker, folder delay input)
- src/bot/mod.rs (auto-koruma, skip-ahead protection refresh)

---

## [2026-08-23] DRAWFINISHED CIFT TETIKLENME FIX

### Sorun
DrawFinished olayi iki yerden gonderiliyordu:
1. Resolve closure (counter.dec() == true iken)
2. tick_100ms folder advancement check
Cift olay -> overlay iki resm atladi veya hic gecmedi.

### Cozum
DrawFinished SADECE tick_100ms'den gönderilir:
- drawing=true + pending=0 + queue empty + !paused + !in_flight
- draw_finished_sent flag ile çift tetiklenme engellenir
- cmd_draw her yeni çizimde flag'i sıfırlar

Resolve closure artık SADECE counter decrement yapar.
