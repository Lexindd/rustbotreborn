# BENCHMARKS.md — Planlama baseline

## Koşullar

| Alan | Değer |
|---|---|
| Tarih | 2026-11-29 |
| Commit (ölçüm anındaki HEAD) | `a246be0` + commit edilmemiş çalışma ağacı (`src/bin/bench.rs`, dokümanlar) |
| OS | Windows 10 Pro 10.0.19045 |
| CPU | Intel Core i5-7400 @ 3.00 GHz (4 çekirdek / 4 thread) |
| RAM | 16 GB |
| Toolchain | rustc/cargo 1.97.1 (GNU, `x86_64-pc-windows-gnu`) |
| Profil | `--release` (opt-level 3, LTO, codegen-units 1, strip, panic=abort) |

## Yöntem

- Ağ yok, gerçek siteye bağlantı yok, WebView yok, pacer/zamanlayıcı yok.
- Ayrı binary: `src/bin/bench.rs` → `target/release/bench.exe`.
- Test görseli: deterministik sentetik palet deseni, `renk = (x*7 + y*13) mod 32`,
  tüm pikseller opak (sıralama işi maksimum). Boyutlar: 64×64, 256×256, 1024×1024.
- Ölçülen çağrı: `pixel::modes::compose(base, &[], &PixelSet)` — yani botun
  `cmd_draw` içinde kullandığı planlama/sıralama zincirinin ta kendisi.
- Süre: N tekrarın medyanı (64 → 10, 256 → 3, 1024 → 1). Her tekrarda
  `Vec<Coord>` uzunluğu `black_box` ile tüketilir.
- Allocation/bellek: özel global allocator ile ayrı bir tek çağrıda sayılır.
  `Canlı bayt`, `coords` serisi hâlâ ayakta iken okunur.
- Her test ayrı süreçte çalışır; **10 saniye** üst sınır aşılırsa süreç öldürülür
  ve `TIMEOUT` yazılır. Bu, önceki 19 dakikalık donmanın önlenmesidir.
- `Piksel/s` sütunu **planlama çıktısı** oranıdır (koordinat/saniye); sitenin
  ~85 pps gönderim limitiyle ilgisi yoktur.

Komutlar:

```
cargo build --release --bin bench
target\release\bench.exe run 64 ROWS      # tek test
target\release\bench.exe run 64           # 64x64, 21 mod
target\release\bench.exe run 256
target\release\bench.exe run 1024
target\release\bench.exe stages           # stage profili
```

Adım doğrulaması (tek mod): 64×64 → 0,08 sn, 256×256 → 0,03 sn,
1024×1024 → 0,04 sn toplam süreç süresi.

## Sonuçlar — 21 mod × 3 boyut

### 64×64

| Mod | Medyan (ms) | Piksel/s | Allocation | Ayrılan bayt | Canlı bayt |
|---|---:|---:|---:|---:|---:|
| ROWS | 0.005 | 871489362 | 1 | 32768 | 32768 |
| COLUMNS | 0.005 | 835918367 | 1 | 32768 | 32768 |
| DIAGONAL_TL | 0.011 | 356173913 | 11 | 65504 | 32768 |
| DIAGONAL_TR | 0.028 | 145248227 | 11 | 65504 | 32768 |
| RANDOM | 0.050 | 82084168 | 1 | 32768 | 32768 |
| SQUARE_SPIRAL | 0.013 | 322519685 | 11 | 65504 | 32768 |
| CIRCLE_SPIRAL | 2.321 | 1764757 | 23 | 344156 | 32768 |
| SQUARE_RINGS | 0.008 | 505679012 | 12 | 131040 | 65536 |
| HILBERT | 0.158 | 25874925 | 11 | 65504 | 32768 |
| HAMILTONIAN_SNAKE | **TIMEOUT >10 sn** | - | - | - | - |
| HUMAN | 2.435 | 1682136 | 4 | 114688 | 32768 |
| FIBONACCI | 0.787 | 5201270 | 3 | 229376 | 32768 |
| SPARSE_GRID | 0.133 | 30866616 | 24 | 201564 | 32768 |
| DOODLE | 11.638 | 351941 | 12 | 69600 | 32768 |
| HUMAN_DOODLE | 1.958 | 2092144 | 6 | 390392 | 111864 |
| MANDELBROT | 0.395 | 10366996 | 3 | 131072 | 32768 |
| SIERPINSKI_TRIANGLE | 0.207 | 19816159 | 3 | 131072 | 32768 |
| KALEIDOSCOPE | 0.613 | 6682983 | 3 | 229376 | 32768 |
| MULTIRAY | 1.055 | 3880993 | 3 | 229376 | 32768 |
| STRAIGHT_RAYS | 0.073 | 55727891 | 48 | 83656 | 32768 |
| GG_TEXT | 0.004 | 999024390 | 10 | 32736 | 16384 |

Toplam çalışma süresi: 10,55 sn (1 timeout nedeniyle).

### 256×256

| Mod | Medyan (ms) | Piksel/s | Allocation | Ayrılan bayt | Canlı bayt |
|---|---:|---:|---:|---:|---:|
| ROWS | 0.080 | 822283563 | 1 | 524288 | 524288 |
| COLUMNS | 0.081 | 814111801 | 1 | 524288 | 524288 |
| DIAGONAL_TL | 0.455 | 143940259 | 15 | 1048544 | 524288 |
| DIAGONAL_TR | 0.166 | 394557495 | 15 | 1048544 | 524288 |
| RANDOM | 0.832 | 78740839 | 1 | 524288 | 524288 |
| SQUARE_SPIRAL | 0.179 | 365103064 | 15 | 1048544 | 524288 |
| CIRCLE_SPIRAL | 37.285 | 1757695 | 31 | 5505180 | 524288 |
| SQUARE_RINGS | 0.224 | 293225951 | 16 | 2097120 | 1048576 |
| HILBERT | 2.597 | 25239159 | 15 | 1048544 | 524288 |
| HAMILTONIAN_SNAKE | **TIMEOUT >10 sn** | - | - | - | - |
| HUMAN | 30.492 | 2149271 | 4 | 1835008 | 524288 |
| FIBONACCI | 13.876 | 4722907 | 3 | 3670016 | 524288 |
| SPARSE_GRID | 2.160 | 30344955 | 30 | 3019872 | 524288 |
| DOODLE | 230.736 | 284030 | 16 | 1114080 | 524288 |
| HUMAN_DOODLE | 30.693 | 2135231 | 7 | 10991680 | 2340928 |
| MANDELBROT | 5.994 | 10933053 | 3 | 2097152 | 524288 |
| SIERPINSKI_TRIANGLE | 2.985 | 21958787 | 3 | 2097152 | 524288 |
| KALEIDOSCOPE | 12.625 | 5191011 | 3 | 3670016 | 524288 |
| MULTIRAY | 16.587 | 3951070 | 3 | 3670016 | 524288 |
| STRAIGHT_RAYS | 0.470 | 139319728 | 66 | 1171144 | 524288 |
| GG_TEXT | 0.137 | 478364964 | 14 | 524256 | 262144 |

Toplam çalışma süresi: 11,9 sn.

### 1024×1024

| Mod | Medyan (ms) | Piksel/s | Allocation | Ayrılan bayt | Canlı bayt |
|---|---:|---:|---:|---:|---:|
| ROWS | 2.307 | 454499588 | 1 | 8388608 | 8388608 |
| COLUMNS | 2.471 | 424335721 | 1 | 8388608 | 8388608 |
| DIAGONAL_TL | 5.803 | 180701730 | 19 | 16777184 | 8388608 |
| DIAGONAL_TR | 5.688 | 184335841 | 19 | 16777184 | 8388608 |
| RANDOM | 21.457 | 48868714 | 1 | 8388608 | 8388608 |
| SQUARE_SPIRAL | 5.882 | 178277709 | 19 | 16777184 | 8388608 |
| CIRCLE_SPIRAL | 649.699 | 1613941 | 39 | 88080604 | 8388608 |
| SQUARE_RINGS | 7.199 | 145657809 | 20 | 33554400 | 16777216 |
| HILBERT | 52.462 | 19987534 | 19 | 16777184 | 8388608 |
| HAMILTONIAN_SNAKE | **TIMEOUT >10 sn** | - | - | - | - |
| HUMAN | 678.343 | 1545790 | 4 | 29360128 | 8388608 |
| FIBONACCI | 252.344 | 4155340 | 3 | 46137344 | 8388608 |
| SPARSE_GRID | 39.887 | 26288534 | 36 | 43127208 | 8388608 |
| DOODLE | **TIMEOUT >10 sn** | - | - | - | - |
| HUMAN_DOODLE | 717.294 | 1461850 | 7 | 187286336 | 48874304 |
| MANDELBROT | 100.007 | 10484995 | 3 | 28971512 | 8388608 |
| SIERPINSKI_TRIANGLE | 41.262 | 25412878 | 3 | 28971512 | 8388608 |
| KALEIDOSCOPE | 225.889 | 4641997 | 3 | 46137344 | 8388608 |
| MULTIRAY | 293.980 | 3566830 | 3 | 46137344 | 8388608 |
| STRAIGHT_RAYS | 5.675 | 184787382 | 84 | 18054856 | 8388608 |
| GG_TEXT | 2.837 | 369581277 | 18 | 8388576 | 4194304 |

Toplam çalışma süresi: 26,65 sn.

## Sıcak yol profili

`cargo flamegraph`/`perf`/`cargo-instruments` bu ortamda kurulu değil. Backtrace
örnekleme denendi (2/20/100 ms aralık, sembollerle derleme); Windows + GNU
toolchain'de kullanıcı frame'leri çözülemedi (örnekler ya `backtrace::create`
içinde kaldı ya da `<unknown>` oldu). Bu nedenle **stage bazlı zamanlama**
(`bench.exe stages`, 256×256 tek geçiş) kullanıldı — flamegraph'ın aşama düzeyi
karşılığı:

| # | Aşama | Süre (ms) |
|---:|---|---:|
| 1 | `base.generate(DOODLE)` | 244.014 |
| 2 | `base.generate(CIRCLE_SPIRAL)` | 38.542 |
| 3 | `base.generate(HUMAN_DOODLE)` | 32.831 |
| 4 | `base.generate(HUMAN)` | 32.200 |
| 5 | `base.generate(MULTIRAY)` | 17.205 |
| 6 | `base.generate(FIBONACCI)` | 14.246 |
| 7 | `base.generate(KALEIDOSCOPE)` | 13.695 |
| 8 | `base.generate(MANDELBROT)` | 6.537 |
| 9 | `config.apply(ANGLE_CW)` | 6.134 |
| 10 | `config.apply(ANGLE_CCW)` | 5.092 |

**En yavaş 5 nokta (optimize edilmedi, sadece rapor):**

1. `HAMILTONIAN_SNAKE` — 64×64'te bile >10 sn. `nattempts ≈ 10·n·ln²(n)`
   backbite denemesi; en büyük patoloji.
2. `DOODLE` — 256×256'da 230 ms, 1024×1024'de >10 sn; stage profilde 244 ms.
3. `HUMAN_DOODLE` — 1024×1024'de 717 ms ve **187 MB** toplam ayırma
   (tüm modlar içinde en yüksek).
4. `HUMAN` — 1024×1024'de 678 ms.
5. `CIRCLE_SPIRAL` — 1024×1024'de 650 ms, 256×256'da 37 ms; allocation sayısı
   görece yüksek (39).

Ek bulgu: `STRAIGHT_RAYS` 1024×1024'de **84 allocation** ile en çok ayırma
yapan mod (toplam 18 MB); `SPARSE_GRID` 36 allocation. Basit `ROWS`/`COLUMNS`
ise tek allocation ve 8 MB ile en verimli.

## Ağ / bloklama denetimi

Ölçülen çocuk süreç yolu (`single` → `modes::compose`):

- `reqwest`, `tokio`, `futures-util`, socket, kanal (`mpsc`), `Mutex`, `sleep`
  içermez.
- `modes.rs` yalnızca `rand::thread_rng()` (thread-local, kilit yok) ve
  `log::warn!` kullanır; ağ çağrısı yoktur.
- Gerçek pacer'ın `tokio::time::sleep`/`interval` mantığı benchmark'a dahil
  değildir; botun `src/bot/queue.rs` ve `src/app/mod.rs` dosyaları hiç
  derlenmez/include edilmez.
- Ebeveyn `run` yolu yalnızca test süreçlerini `try_wait` ile yoklar ve 10 ms
  uyur; bu süre çocuğun ölçülen `Instant` aralığının dışındadır.
- `profile`/`stages` modlarındaki thread/Mutex/sleep yalnızca profilleme
  altyapısına aittir, `run` metriklerine karışmaz.

## Faz 1 baseline — quickbench / sim (2026-11-29, `pre-optimization`)

Komutlar (her biri <60 sn):

```
cargo build --release --bins
target\release\quickbench.exe          # docs/bench-baseline.json ile karşılaştırır
target\release\sim.exe 20 3 fifo
target\release\sim.exe 20 3 lifo
cargo test --release                   # golden plan hash'leri dahil
```

`docs/bench-baseline.json` ilk çalıştırmada `--init` ile oluşturuldu; **bundan sonra sadece kullanıcı isterse güncellenir.** quickbench, bazdan %10+ kötüleşmede veya 1 sn'lik pencerede limit aşımında `exit 1` verir. Mikrosaniye mertebesi gecikmelerde ölçüm gürültüsü için 2 µs mutlak tolerans uygulanır.

| Metrik | Baz | Doğrulama koşusu |
|---|---:|---:|
| Olay→gönderim p50 (µs) | 0,100 | 0,100 |
| Olay→gönderim p99 (µs) | 0,200 | 0,100 (gürültü toleransı: +2 µs) |
| Planlama 256×256 ROWS (ms) | 0,080 | 0,082 |
| Hot path allocation / olay | 0,000 | 0,000 |
| Pacer gerçekleşen pps (3 sn) | 85,00 | 85,00 |
| Utilization (%) | 100,00 | 100,00 |
| 1 sn pencerede limit aşımı | yok | yok |

Sahte saldırgan simülasyonu (20 pps, 3 sn, 500 µs sabit olay aktarım gecikmesi, 256×256 korumalı alan):

| Strateji | Saldırı | Onarım | Tepki p50 (µs) | Tepki p99 (µs) | Başarı (%) | Gerçekleşen pps |
|---|---:|---:|---:|---:|---:|---:|
| FIFO (eski-önce) | 33 | 33 | 790 | 2394 | 100 | 11,00 |
| LIFO (en-yeni-önce) | 33 | 33 | **630** | **1411** | 100 | 11,00 |

Not: sim'deki `achieved_pps` yalnızca 33 onarım / 3 sn olduğu için düşüktür; gerçek botun çizim bütçesi bu modele dahil değildir.

## Faz 2 — pacer / zamanlama (`pre-optimization` → sonrası)

Değişiklikler: Windows `timeBeginPeriod(1)` (`src/app/mod.rs`), hedef pps 85 / min 85 / max 87 / hard floor 85 (`src/config/mod.rs`, `config.toml`), sunucu onay yankılarından `ack_pps` sayacı (`Stats`), quickbench pacer modeline 1 sn kayar pencere üst sınırı (`simcore::Pacer`). Bot zaten `connect_async_with_config(req, None, true)` ile TCP_NODELAY açık ve bot thread'i `THREAD_PRIORITY_HIGHEST` kullanıyor; doğrulandı, değişiklik gerekmedi. Adaptif 87'ye tırmanma **yapılmadı** — "limiti asla aşma" kuralı öncelikli; `max_pps=87` yalnızca burst guard üst sınırı olarak kalıyor.

| Ölçüm | Önce | Sonra | Hedef |
|---|---:|---:|---|
| 3 sn pps | 85,00 | 85,00 | 85 |
| 3 sn utilization | 100,00% | 100,00% | ≥99% |
| 55 sn uzun koşu pps | 85,00 (1 pencerede 87 — aşım) | **84,84** | 85 ± 1 |
| 55 sn utilization | 100,00% | **99,82%** | ≥99% |
| 1 sn pencerede limit aşımı | var (87) | **yok** | yok |
| Olay→gönderim p50/p99 | 0,1 / 0,2 µs | 0,1 / 0,2 µs | düşüş/aynı |
| Hot path allocation | 0 | 0 | 0 |

Not: ilk 55 sn koşusunda 87 pps'lik tek pencere görüldü; kayar pencere sınırı eklenmeden önceki bu deneme **geri alındı** (kod değişikliği olarak değil, model düzeltmesi olarak kaydedildi). Uzun koşu komutu 55 sn ile sınırlandırıldı (komut 60 sn kuralı).

## Faz 3 — koruma sıcak yolu

Değişiklik: PIXEL olayı (`42["p",[[...]]]`) artık `serde_json` yerine bayt
dilimi üzerinde elle ayrıştırılıyor (`Core::parse_pixel_list_bytes`), hata
durumunda genel ayrıştırıcıya düşüyor. Parite, `fast_pixel_parser_matches_serde`
testiyle doğrulanıyor (serde sonucu ile birebir aynı `Vec<[i32;3]>`). Paket
şablonu yazımı zaten allocation'suz (`simcore::write_packet`, elle bayt yazımı).
Tuval düz `Vec` ve koruma bitset yapısı zaten mevcut; onarım kuyruğunun kilitsiz
SPSC ring'e çevrilmesi ve `HashMap`/`String` içeren protector yolu **parite
riski** nedeniyle yapılmadı (açık sorun olarak bırakıldı).

| Ölçüm | Önce | Sonra | Hedef |
|---|---:|---:|---|
| Olay→gönderim p50 (µs) | 0,100 | 0,100 | aynı/düşük |
| Olay→gönderim p99 (µs) | 0,200 | 0,100 (gürültü ile 0,1–3,6) | düşük |
| Hot path allocation / olay | 0,000 | 0,000 | 0 |
| quickbench pps / utilization | 85,00 / %100 | 84,37 / %99,25 | 85 / ≥99% |
| Sim LIFO tepki p50 / p99 (µs) | 630 / 1411 | **612 / 1334** | düşüş |

Onarım sırası stratejisi sim'de karşılaştırıldı: FIFO p50 790 / p99 2394 µs,
LIFO p50 630 / p99 1411 µs → **en-yeni-önce (LIFO) daha iyi**. Gerçek botun
onarım sırasını değiştirmek JS paritesini bozacağı için uygulanmadı; kullanıcı
onayı bekleyen açık karar olarak kaydedildi.

## Faz 4 — çizim ve planlama (parite korundu)

Golden test `tests/golden.rs` 18 deterministik mod için plan uzunluğu + FNV hash
sabitliyor; her değişiklikten önce yazıldı ve her adımda geçti.

**Denendi ve geri alındı:** `pixel/color.rs`'te 5-bit/kanal LUT
(`closest_color_id_lut`, 32³ ≈ 32K giriş) eklendi. 20.000 deterministik renk
örneğinde tam `closest_color_id` ile **1.302 uyuşmazlık** çıktı (örn. LUT 1302,
tam sonuç 0). Kural gereği kod `git checkout` ile geri alındı; görsel hattında
LUT kullanılmıyor. DEVLOG'a "denendi, işe yaramadı" yazıldı. Rayon/paralel
planlama ve `modes.rs` algoritma değişiklikleri de golden hash'i koruyamayacağı
için uygulanmadı.

Algoritmik yavaşlık nedenleri (kod okunarak):

| Mod | Sebep | Ölçüm |
|---|---|---|
| HAMILTONIAN_SNAKE | backbite denemesi `nattempts = ceil(10·n·ln²(n+2))`; 64×64'te milyonlarca adım | >10 sn timeout (tüm boyutlar) |
| DOODLE | `while u > 0` döngüsünde her adım yeniden sıralı `unvisited` araması + `near()` | 256'da 230 ms, 1024'de >10 sn |
| HUMAN_DOODLE | DOODLE + ek yollar, en yüksek bellek | 1024'de 717 ms / 187 MB ayırma |
| HUMAN | `human_paint` çok geçişli gezinti | 1024'de 678 ms |
| CIRCLE_SPIRAL | `HashSet` + `angle += 1/radius` ile çok sayıda örnek/adım | 1024'de 650 ms, 39 allocation |

Bu modlar **optimize edilmedi**; çıktı birebir aynı kalacağı garanti edilemediği
için dokunulmadı. Açık sorun olarak bırakıldı.

## Faz 5 — telemetri

`src/telemetry/mod.rs`: olay CSV'si (`telemetry-events.csv`) ve rakip CSV'si
(`telemetry-opponent.csv`) ayrı thread'lere kanalla yazılır. `config.toml` ->
`[telemetry] enabled=false, opponent_enabled=false` (varsayılan kapalı), `.gitignore`
kapsamında. Sıcak yolda kilit veya bloklayan kanal yok: `std::sync::mpsc`
unbounded `send` kullanılır (alıcı beklenmez). Kapalıyken maliyet tek `Option`
kontrolü.

| Metrik | Önce | Sonra |
|---|---:|---:|
| quickbench p50 / p99 (µs) | 0,100 / 0,200 | 0,100 / 0,200 |
| Planlama (ms) | 0,082 | 0,082 |
| Hot path allocation | 0 | 0 |

Açık kalan: oyuncu ID'sine göre tahmini pps, rakibin bizim onarımımıza tekrar
saldırma süresi ve saldırı deseni sınıflandırması (satır satır / rastgele / en
yakın) henüz CSV'ye yazılmıyor; mevcut soket akışında bu alanlar doğrudan
mevcut olmadığı için parite bozmadan eklenmesi ayrı karar gerektirir.

## Faz 7 — son doğrulama (kapanış)

| Komut | Sonuç |
|---|---|
| `cargo build --release --bins` | OK |
| `cargo test --release` | 4 birim + 1 golden, hepsi geçti |
| `cargo clippy --release --bin rapidbot-cef` | 1 uyarı (Arc\<WebView\> Send/Sync, açık bırakıldı) |
| `cargo fmt --check` | OK |
| `quickbench.exe` | p50 0,100 µs, p99 0,200 µs, planlama 0,083 ms, allocation 0/olay, 85,00 pps / %100, aşım yok → QUICKBENCH_OK |
| `sim.exe 20 3 lifo` | tepki p50 765 µs, p99 1323 µs, başarı %100 |
| `quickbench.exe --long` (55 sn) | 84,91 pps, %99,89 utilization, 1 sn aşımı yok |

**Baz güncelleme önerisi:** güncelleme **yapılmadı**. Mevcut
`docs/bench-baseline.json` (p50 0,100, p99 0,200, planlama 0,080, pacer 85,00)
son ölçümlerle %10 tolerans içinde; ölçüm gürültüsü (p99 0,1–3,6 µs) nedeniyle
baz değiştirmek yanlış sinyal üretir. Kullanıcı isterse `--init` ile yeniden
üretilebilir.

## Gerçek kullanım soruşturması + kabul penceresi mock'u (2026-11-29)

### 1) Panel pps ve gerçek gönderim yolu

- Panel `confirm` alanını gösterir: `src/app/overlay.js:1188-1189` →
  `ev.confirm` → `#ppjs-pps`. Kaynağı `Core::stats_tick`'teki `placed_d`
  (sunucu onayı gelen piksel sayısı), `json!` içinde `"confirm"` alanı.
  Yani panel **gönderilen değil, onaylanan** pps'dir.
- Gerçek yol: `app/mod.rs` bot runtime thread'inde `tokio::select!` →
  `core.pump()` (deadline) → `fire_deadline()` → spin → `send_pixel()` →
  `sock.send(...)`. `pump` eskiden `target = now_i + delay` kullanıyordu;
  her gönderimin overhead'i (async, log, soket, tokio wake, WebView thread
  rekabeti) bir sonraki aralığa ekleniyordu → 11,7 ms yerine ~15-20 ms,
  panelde 52-67 onay pps. **Düzeltme:** `Pacer::next_send_at` mutlak slot
  (`queue.rs`), `pump` artık bu slotu kullanıyor; overhead telafi edilmiyor,
  telafi en fazla 1 slot.
- `quickbench` gerçek kodu değil, `src/simcore/mod.rs` içindeki sadeleştirilmiş
  pacer modelini çalıştırır (aynı algoritma, farklı dosya). Bu yüzden mock
  gerçek uygulamanın WebView/tokio yükünü içermez; fark buradan gelir.
- Faz 2'deki kayar pencere ve hard floor gerçekte hızı ** artırmaz**, aksine
  üst sınır koyar: `burst_guard_delay` ve `hard_cap = 1000/hard_min_pps` ile
  minimum aralık garanti eder. 60 pps'e düşüşün sebebi bu kısıtlar değil,
  relative-deadline + overhead Birikimi ve `timeBeginPeriod` eksikliğiydi
  (artık `app::run` içinde `timeBeginPeriod(1)` var).

### 2) ~140 ms kümesinin kaynağı

Kodda **140 ms'lik tek bir sabit yok**. En yakın adaylar:
`repair_retry_timeout_ms = 200` + `tick_100ms` taraması → 200-300 ms;
`repair_cooldown` = `clamp(round(ping*1.5), 4..20)` ms (`protector.rs:170-181`);
`force_rate_ms = 11` → ~90 pps; `max_pixel_wait_ms = 100`;
`pixel_packet_time_ms(50) + above_avg_ms(20) = 70` lag eşiği;
`phase_reset_gap_ms = 50`. 133-142 ms, büyük ölçüde **sunucu RTT'si
(confirm_ping) + 100 ms tick granürü + bir pacer slotu** bileşimidir;
cooldown tekrar saldırıları 4-20 ms'de bastırır.

### 3) Koruma / iyimser atlama / yeniden kuyruğa girme

- Koruma kaydı üç yerde: preclaim (`bot/mod.rs:966-968`, `protect && protect_armed`),
  skip yolu (`:1150-1152`) ve gönderim anı (`:1364-1366`). Yani tamamlanan
  pikseller koruma kümesine girer — **yalnızca `protect` flag'i ve `protect_armed` açıksa**.
- İyimser atlama: `place_pixel` fast path (`:970`, artık `!force` koşuluyla)
  ve `pump` skippable (`:1143-1148`) `col_at == hedef` ise gönderim yapmaz.
  Beyaz tuvale beyaz çizimde bu büyük bir israfı önler; ancak onay gelmeden
  "doğru sanıp" atlama, rakip silince koruma kaydı var olsa bile onarım
  kuyruğuna giriş `detect_pixels` cooldown'una takılabilir.
- Silinen pikselin tekrar kuyruğa girmemesinin koddaki nedenleri:
  `detect_pixels` cooldown (`protector.rs:214-217`), aynı koordinat için dedup
  merge (`queue.rs:95-135`), `pump` skip kontrolü (`:1143-1148`),
  `pixel_time` zaman aşımının 100 ms tick ile 200 ms gecikmesi (`:1515-1543`).
- `Protect`: koruma kümesine kayıt + FRONT öncelikli onarım (`side=0`,
  `front_repairs=true`). `Preclaim`: gönderimden önce koruma kaydı.
  `Force`: "zaten doğru" atlamasını bypass eder (artık `place_pixel`'da da).
  `Aggressive`: eskiden target=100/min=94 zorluyordu; artık `max_pps-1=85`
  ve hard floor=84, yani limiti aşmıyor.

### 4) Kabul penceresi mock sonuçları

`target\release\mockserver.exe 20 [old|new]`: 70 silme/sn, 0,4 sn bozulma,
30-60 ms RTT, 100 ms'de en fazla 9 paket kabul (10. paket reddedilir),
sahte tuval 35x8, 20 sn.

| Metrik | old (eski relative deadline) | new (mutlak slot, ≤1 telafi) |
|---|---:|---:|
| Gönderim aralığı p50 / p99 (ms) | 11,905 / 16,054 | 11,905 / 16,177 |
| En fazla paket / 100 ms | 11 | 11 |
| En fazla paket / 1 sn | 86 | 85 |
| Reddedilen piksel (%) | 0,00 | **0,06** |
| Gerçekleşen pps | 83,14 | **83,53** |
| Utilization (%) | 98,98 | **99,44** |
| Doğru piksel (%) | 98,93 | 98,93 |

Not: 12 sn'lik kısa koşularda host scheduler gürültüsü utilization'ı %88-94'e
düşürdü; 20 sn koşuda p99 16 ms'ye oturdu. Bu bir **mock/sunucu modeli**
sonucudur; gerçek site ölçümü yapılmadı.

Uygulanan düzeltmeler: `target_pps/min_pps/hard_min_pps = 84`,
`max_pps = 86` (AGENTS.md'de istisna notu), `Pacer::next_send_at` mutlak slot,
telafi ≤ 1 slot, `aggressive` limiti aşmaz, `force` fast path'te doğru
uygulanıyor, `timeBeginPeriod(1)` zaten mevcut.

## Notlar

- Ölçümler tek koşudur; özellikle 64×64'te mikrosaniye mertebesi değerler
  gürültüye açıktır (aynı mod farklı koşuda 9,5–11,6 ms arası değişti).
- Bu dosya bir **baseline**'dır. Optimizasyon yapılmadı; bot mantığı ve
  `src/pixel/modes.rs` değiştirilmedi.
- Strateji tespiti: mevcut akış ön hesaplama (precompute-then-draw);
  ayrıntı `docs/ARCHITECTURE.md`.
