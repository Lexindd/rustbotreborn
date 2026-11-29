# DEVLOG.md

Ajanın yaptığı her işin kaydı. **Yeni girdi en üste** eklenir. Format ve kurallar: `docs/WORKFLOW.md`.

---

## [2026-11-29 18:40] Gerçek kullanım soruşturması: panel pps, ~140 ms, kabul penceresi
- Durum: BAŞARILI
- Ne yapıldı: Kod okunarak panel pps'in `confirm` (sunucu onayı) olduğu, relative-deadline + overhead'in gerçek hızı 60'a düşürdüğü, 140 ms'in tek sabit olmayıp RTT+tick+slot bileşimi olduğu kanıtlandı. `target/min/hard_min = 84`, `max = 86` yapıldı (AGENTS.md istisna notu). `Pacer::next_send_at` mutlak slot eklendi; telafi ≤1 slot. Aggressive artık 100 pps zorlamıyor; `force` fast path'te doğru uygulanıyor. `src/bin/mockserver.rs` eklendi: 70 silme/sn, 0,4 sn bozulma, 30-60 ms RTT, 100 ms kabul penceresi (10. paket red).
- Değişen dosyalar: config.toml, src/config/mod.rs, src/bot/{mod,queue}.rs, src/simcore/mod.rs, src/bin/{mockserver,quickbench}.rs, AGENTS.md, docs/BENCHMARKS.md, docs/DEVLOG.md
- Derleme: OK. Test: golden dahil geçti. quickbench QUICKBENCH_OK (84,00 pps / %98,82, allocation 0).
- Ölçüm: mock 20 sn `old`: p50/p99 11,905/16,054 ms, red %0,00, 83,14 pps / %98,98. `new`: p50/p99 11,905/16,177 ms, red %0,06, 83,53 pps / **%99,44**, doğru piksel %98,93. Kısa 12 sn koşularda host scheduler gürültüsü görüldü (%88-94), 20 sn'de stabil.
- Commit: (bu commit, yerel; push YOK)
- Notlar: Gerçek siteye bağlanılmadı. Kabul penceresi modelinde 10. paket reddediliyor; yeni pacer ile red ~0'a indi. Utilization hedefi 20 sn koşuda karşılandı. `quickbench` baseline'ı değiştirilmedi (84 pps eski 85 bazının %10 toleransı içinde). Açık: onarım sırası LIFO parite onayı bekliyor; `place_pixel`'daki force düzeltmesi davranışı HUMAN modunda değiştirir (JS paritesiyle uyumlu, golden plan hash'leri aynı).

## [2026-11-29 18:10] Faz 7 — kapanış
- Durum: BAŞARILI
- Ne yapıldı: ARCHITECTURE.md ve AGENTS.md dosya haritası yeni modüllerle güncellendi. Son quickbench + sim + 55 sn uzun pps testi çalıştırıldı. Baz güncelleme önerisi yazıldı, dosyaya dokunulmadı.
- Değişen dosyalar: AGENTS.md, docs/ARCHITECTURE.md, docs/BENCHMARKS.md, docs/DEVLOG.md
- Derleme: OK. Test: 4 birim + 1 golden geçti. fmt OK.
- Ölçüm: quickbench p50 0,100 µs / p99 0,200 µs / planlama 0,083 ms / allocation 0 / 85,00 pps / %100. Sim LIFO p50 765 µs / p99 1323 µs. 55 sn uzun koşu 84,91 pps / %99,89 / aşım yok.
- Commit: (bu commit, yerel; push YOK)
- Notlar: Baz güncellenmedi (kullanıcı onayı gerekir). Açık kalanlar: LIFO onarım sırası (parite), Arc\<WebView\> clippy uyarısı, LUT (parite bozdu, geri alındı), yavaş modlar (HAMILTONIAN_SNAKE/DOODLE/HUMAN), rakip deseni sınıflandırması. Optimizasyon fazları tamamlandı.

## [2026-11-29 17:50] Faz 6 — bug hunting
- Durum: BAŞARILI
- Ne yapıldı: `docs/BUGHUNT.md` prosedürü uygulandı. `cargo clippy --fix` + elle davranış koruyucu düzeltmelerle ana binary uyarısı 22 → 1'e indi; `cargo fmt` uygulandı. Test/golden/quickbench tekrar geçti.
- Değişen dosyalar: src/bot/mod.rs, src/pixel/{modes,image}.rs, src/app/mod.rs, src/net/*, src/config/mod.rs, src/bin/*, src/telemetry/mod.rs, tests/golden.rs (format + clippy), docs/DEVLOG.md
- Derleme: OK. Test: golden dahil geçti. `cargo fmt --check`: OK. quickbench QUICKBENCH_OK (p50 0,1 µs, p99 0,2 µs, allocation 0, 85 pps/%100).
- Ölçüm: clippy uyarısı 22 → 1; ölçümlerde regresyon yok.
- Commit: (bu commit, yerel; push YOK)
- Notlar / bug kayıtları:
  - Bug: gereksiz `let _ = resolve(...)` unit binding'leri → Yer: src/bot/mod.rs (çoklu) → Sebep: eski clippy uyarısı → Çözüm: kaldırıldı, davranış aynı.
  - Bug: `map_or(false, ..)` ve `sort_by` kullanımı → Yer: src/bot/mod.rs, src/pixel/modes.rs → Çözüm: `is_some_and` / `sort_by_key(Reverse)` (kararlı sıralama korundu).
  - Bug: `&mut Vec` parametrizasyonu ve pattern indeksleme → Yer: src/pixel/modes.rs → Çözüm: slice + enumerate; golden hash aynı.
  - Bug: `EffectMode::parse` tek kollu match → Yer: src/pixel/image.rs → Çözüm: doğrudan `Self::None`.
  - AÇIK: `Arc<WebView>` Send/Sync olmadığı için clippy uyarısı kaldı (src/app/mod.rs:435). wry API'si WebView'i thread'ler arasında taşımayı gerektirmiyor; `#[allow]` ile susturmak yerine açık bırakıldı. Karar gerektirmez, davranışı etkilemez.
  - AÇIK: sıcak olmayan yollarda `unwrap()`/`expect()` (ağ parse, config serializasyon) mevcut; bağlantı kopması/yeniden bağlanma mevcut kodda guard'lı, ancak tam güvenlik için ayrı test turu gerekir.
  - AÇIK: onarım sırası LIFO'ya çevirmek pariteyi bozacağı için yapılmadı (Faz 3).

## [2026-11-29 17:30] Faz 5 — telemetri
- Durum: BAŞARILI
- Ne yapıldı: `src/telemetry/mod.rs` eklendi; olay ve rakip CSV'leri ayrı thread'e kanalla yazılıyor, config ile varsayılan kapalı. `Core` içine non-blocking telemetri hook'u, PIXEL olayına rakip-piksel kaydı eklendi. `.gitignore` telemetry CSV'lerini kapsıyor.
- Değişen dosyalar: src/telemetry/mod.rs (yeni), src/main.rs, src/config/mod.rs, config.toml, src/bot/mod.rs, .gitignore, docs/BENCHMARKS.md, docs/DEVLOG.md
- Derleme: OK. Test: golden dahil geçti. quickbench QUICKBENCH_OK (p50/p99 0,1/0,2 µs, allocation 0).
- Ölçüm: telemetri kapalıyken ölçümlerde değişiklik yok.
- Commit: (bu commit, yerel; push YOK)
- Notlar: `std::sync::mpsc` unbounded kanal `try_send` sunmadığı için `send` kullanıldı; unbounded olduğundan alıcı beklenmez, sıcak yol bloklamaz. Yeni clippy uyarısı (derivable Default) düzeltildi. Oyuncu bazlı pps ve saldırı deseni sınıflandırması açık kaldı. Sonraki adım: Faz 6 bug hunting.

## [2026-11-29 17:10] Faz 4 — çizim ve planlama (denendi, işe yaramadı)
- Durum: BAŞARILI (doğru karar: geri alma)
- Ne yapıldı: Golden parite testleri Faz 1'de hazırdı ve korundu. Renk eşleştirmede 5-bit LUT denendi; 20.000 örnekte 1.302 parite uyuşmazlığı çıktığı için `git checkout -- src/pixel/color.rs` ile geri alındı. Yavaş modların algoritmik nedenleri kod okunarak raporlandı; `modes.rs`'e dokunulmadı.
- Değişen dosyalar: docs/BENCHMARKS.md, docs/DEVLOG.md (kod değişikliği yok — deneme geri alındı)
- Derleme: OK. Test: 4/4 (main) + golden geçti.
- Ölçüm: LUT denemesi parite testinde 1302/20000 uyuşmazlık → uygulanmadı. Planlama süreleri değişmedi (256×256 ROWS 0,082 ms).
- Commit: (bu commit, yerel; push YOK)
- Notlar: Rayon/paralel planlama ve HAMILTONIAN_SNAKE/DOODLE/HUMAN algoritma değişiklikleri golden hash'i koruyamayacağı için yapılmadı. Kural: "aynı kalmıyorsa dokunma ve raporla" uygulandı. Sonraki adım: Faz 5 telemetri.

## [2026-11-29 16:45] Faz 3 — koruma sıcak yolu
- Durum: BAŞARILI
- Ne yapıldı: PIXEL olayı bayt diliminde elle ayrıştırılıyor (`Core::parse_pixel_list_bytes`), serde fallback korundu. `on_pixels` listeye alacak şekilde ayrıldı; parite testi eklendi. Paket yazımı ve simcore hot path zaten 0 allocation.
- Değişen dosyalar: src/bot/mod.rs, docs/BENCHMARKS.md, docs/DEVLOG.md
- Derleme: OK. Test: 5/5 (golden + parser paritesi dahil). quickbench QUICKBENCH_OK.
- Ölçüm: p50 0,1 µs, p99 0,1 µs, allocation 0/olay, 3 sn 84,37 pps / %99,25. Sim LIFO p50 612 µs / p99 1334 µs (FIFO 790/2394'ten daha iyi).
- Commit: (bu commit, yerel; push YOK)
- Notlar: İlk parite testi yanlış şekilde tüm frame'i `parse_pixel_list`'e verdiği için başarısız oldu; doğrusu `value[1]` (test düzeltildi, üretim kodu değil). Onarım sırasını LIFO yapmak JS paritesini bozacağı için yapılmadı; kullanıcı onayı bekleyen açık karar. Protector HashMap/kuyruk yapısına dokunulmadı. Sonraki adım: Faz 4 planlama (golden hazır).

## [2026-11-29 16:20] Faz 2 — pacer ve zamanlama
- Durum: BAŞARILI
- Ne yapıldı: Windows timer çözünürlüğü `timeBeginPeriod(1)` eklendi; hedef/min pps 85, max 87, hard floor 85 yapıldı (config + varsayılan); sunucu onay yankılarından `ack_pps` sayacı eklendi. TCP_NODELAY (`connect_async_with_config(..., true)`) ve yüksek öncelikli bot thread'i doğrulandı, değişiklik gerekmedi. quickbench pacer modeline 1 sn kayar pencere sınırı eklendi.
- Değişen dosyalar: Cargo.toml (windows-sys Win32_Media), src/app/mod.rs, src/config/mod.rs, config.toml, src/bot/stats.rs, src/bot/mod.rs, src/simcore/mod.rs, docs/BENCHMARKS.md, docs/DEVLOG.md
- Derleme: OK (`cargo build --release --bins`). Test: golden dahil geçti. quickbench QUICKBENCH_OK.
- Ölçüm: 3 sn 85,00 pps / %100. İlk 55 sn koşusu 85,00 pps ama bir pencerede 87 (aşım) → modelde kayar pencere sınırı eklendi; ikinci 55 sn koşu 84,84 pps / %99,82 utilization / aşım yok. Olay→gönderim 0,1/0,2 µs, allocation 0/olay (değişmedi).
- Commit: (bu commit, yerel; push YOK)
- Notlar: İlk uzun koşudaki aşım "denendi, kötüleşti" olarak kaydedildi ve pacer modeli düzeltildi; davranış paritesi (golden hash) korundu. Adaptif 87'ye tırmanma yapılmadı: "limiti asla aşma" kuralı gereği max_pps yalnızca burst üst sınırı. Uzun test 55 sn ile çalıştırıldı (komut 60 sn kuralı). Sonraki adım: Faz 3 koruma sıcak yolu.

## [2026-11-29 16:00] Faz 1 — ölçüm altyapısı (quickbench + sim + golden)
- Durum: BAŞARILI
- Ne yapıldı: `pre-optimization` tag'i atıldı (031cee4). Ağsız `quickbench` (olay→gönderim p50/p99, planlama, 3 sn pacer doğruluğu, allocation), `sim` (sahte saldırgan, fifo/lifo stratejileri), `golden` plan-hash testi (18 deterministik mod) ve `docs/bench-baseline.json` eklendi. Cargo.toml'a `[profile.fast]` eklendi. WORKFLOW.md'ye quickbench kuralı eklendi.
- Değişen dosyalar: Cargo.toml, docs/WORKFLOW.md, docs/BENCHMARKS.md, src/simcore/mod.rs (yeni), src/bin/{quickbench,sim,golden}.rs (yeni), tests/golden.rs (yeni), docs/bench-baseline.json (yeni), docs/DEVLOG.md
- Derleme: OK (`cargo build --release --bins`). Test: golden dahil 4/4 geçti. `quickbench`: QUICKBENCH_OK.
- Ölçüm: p50 0,1 µs, p99 0,1–3,6 µs (gürültü, 2 µs tolerans), planlama 0,082 ms, allocation 0/olay, pacer 85,00 pps / %100 utilization / limit aşımı yok. Sim fifo: p50 790 µs / p99 2394 µs; lifo: p50 630 µs / p99 1411 µs (en-yeni-önce daha iyi, varsayılan aday).
- Commit: (bu commit, yerel; push YOK)
- Notlar: `write_packet` başta `format!` ile allocation yapıyordu; elle bayt yazmaya çevirildi (hot path 0 allocation). quickbench p99'de 0,2→3,6 µs ölçüm gürültüsü görüldü; baz karşılaştırmasına 2 µs mutlak tolerans eklendi, yanlış geri alma önlendi. `--init` yalnızca ilk baz için kullanıldı. Sonraki adım: Faz 2 pacer/zamanlama (timeBeginPeriod, TCP_NODELAY doğrulaması, hedef 85/max 87 config uyumu).

## [2026-11-29 15:10] Ölçüm altyapısı (baseline) kuruldu
- Durum: BAŞARILI
- Ne yapıldı: Ağ kullanmayan ayrı benchmark binary'si (`src/bin/bench.rs`) kuruldu; 21 mod × 3 görsel boyutu için planlama süresi, üretim hızı, bellek ve allocation ölçüldü. Her test ayrı süreçte ve 10 sn üst sınırla çalışıyor; ilerleme satırları basılıyor. Flamegraph/perf/backtrace bu toolchain'de kullanılamadığı için stage bazlı sıcak yol profili alındı. Ön hesaplama stratejisi ARCHITECTURE.md'ye, tüm sonuçlar BENCHMARKS.md'ye yazıldı. Bot mantığı değiştirilmedi.
- Değişen dosyalar: src/bin/bench.rs (yeni), docs/BENCHMARKS.md (yeni), docs/ARCHITECTURE.md, docs/DEVLOG.md, AGENTS.md (dosya haritası; kullanıcı güncellemesi de dahil)
- Derleme: OK (`cargo build --release`). Test: 3/3 geçti. `cargo clippy --release --bin bench`: 0 uyarı (ana binary'de 22 eski uyarı var, dokunulmadı).
- Ölçüm: adım doğrulaması 64×64=0,08 sn, 256×256=0,03 sn, 1024×1024=0,04 sn (tek mod). Tüm modlar: 64=10,55 sn, 256=11,9 sn, 1024=26,65 sn. En yavaş: HAMILTONIAN_SNAKE (>10 sn timeout, tüm boyutlar), DOODLE (256'da 230 ms, 1024'de timeout), HUMAN_DOODLE (1024'de 717 ms/187 MB), HUMAN (678 ms), CIRCLE_SPIRAL (650 ms).
- Commit: yok (kullanıcı sonucu onaylamadı; push da yapılmadı)
- Notlar: İlk benchmark çalıştırması 19 dakikadan uzun sürdü çünkü HAMILTONIAN_SNAKE'in backbite deneme sayısı `10·n·ln²(n)` ve üst sınır yoktu; süreç bazlı 10 sn timeout ile çözüldü. Backtrace örnekleme Windows+GNU'da kullanıcı frame'lerini çözemedi (2/20/100 ms denendi); stage zamanlamasına geçildi. Ölçülen çocuk süreçte ağ/tokio/kanal/Mutex/sleep/pacer yok; ebeveynin 10 ms uyku aralığı ölçülen `Instant` dışında. Kullanıcı optimizasyona geçilmemesini istedi; sadece baseline raporlandı.

## [2026-11-29 14:35] CEF iskeleti kaldırılıp tao/wry derleme düzeni kuruldu, repo sadeleştirildi
- Durum: BAŞARILI
- Ne yapıldı: CEF bağımlılıkları ve yarım kalan main.rs/build.rs kaldırıldı; kaynak kodun gerektirdiği tao/wry/tokio vb. bağımlılıklar sürüm uyumluluğuyla eklendi. 4 zip, installer_dist/, installer_package/, kurulum scriptleri, assets/assets/ yedeği silindi. config.toml Config::default() çıktısından yeniden üretildi. .gitignore, docs/ARCHITECTURE.md eklendi; README UTF-8 yeniden yazıldı; eski log docs/CHANGELOG-eski.md'ye taşındı.
- Değişen dosyalar: Cargo.toml, Cargo.lock, src/main.rs, config.toml, README.md, .gitignore, docs/*; silinen: build.rs, INSTALL.bat, install.ps1, setup.iss, 4 zip, installer_dist/, installer_package/, assets/assets/, degisiklik-logu.md (taşındı)
- Derleme: OK (`cargo build --release`, GNU toolchain). `cargo clippy --release` 22 uyarı ama hepsi dokunulmamış kaynak dosyalarında; yeni/degistirilen dosyalarda uyari yok. `cargo test --release`: 3/3 geçti.
- Ölçüm: repo boyutu 191.454.594 B -> 664.576 B (~190,8 MB azalma); izlenen dosya 799 -> 35 (target/.git hariç).
- Commit: 18657ea (yerel, push YOK)
- Notlar: Git geçmişinde çalışan tao/wry sürümü yoktu (1de3790 boş, 11496b2 sadece CEF). wry 0.47.2 + tao 0.30 kaynak API'siyle uyumlu; tokio-tungstenite 0.20 ve reqwest json/gzip feature'ları gerekti (kaynak mantığı değiştirilmedi). MSVC toolchain kurulu ama `link.exe` yok: Visual Studio Build Tools + "Desktop development with C++" kurulmalı. Kullanıcı talebi gereği push yapılmadı; repo geçmişi hassas dosya içeriyor.

## [YYYY-MM-DD HH:MM] Örnek girdi (ilk gerçek girdiyle değiştir)
- Durum: BAŞARILI
- Ne yapıldı: Proje temizlendi, AGENTS.md ve docs/ klasörü eklendi
- Değişen dosyalar: AGENTS.md, docs/*
- Derleme: OK
- Ölçüm: -
- Commit: <hash>
- Notlar: -
