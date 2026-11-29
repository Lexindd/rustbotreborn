# AGENTS.md

Bu dosya, projede çalışan AI ajanının **her oturumun başında okuması gereken** ana dosyadır.

## Proje

pixelplace.io için Rust ile yazılmış çizim ve koruma botu (RapidBot). Mimari: tao + wry (WebView2) + tokio. CEF kullanılmıyor. Site kurallarına uygun, legal kullanım.

## Amaç

**Rakip botlara karşı üstünlük kurmak.** Bunun için: minimum gecikme, maksimum verim, her zaman sitenin pps limitinin tam kullanımı.

Her değişiklikte şu soruyu sor: "Bu, koruma tepki süresini veya çizim verimini artırıyor mu, en azından düşürmüyor mu?"

## Gerçek kullanım senaryosu

Bot pixelplace.io'da rakip botlara karşı kullanılıyor. İki sistemi var:

- **Çizim:** hedef görseli tuvale basar.
- **Koruma (opsiyonel):** bizim koyduğumuz piksel rakip tarafından değiştirilirse, en doğru pikseli anında geri koyar.

Sitenin limiti yaklaşık **85 pixel/saniye** (bazen 87'ye kadar sorunsuz çıkılıyor). Limit aşılırsa **5 dakika boyunca çok düşük pps** cezası var. Çizim + koruma toplamı tek bir bütçeyi paylaşır.

### Değişmez kurallar

1. **Limiti asla aşma.** Rate limit cezası, kazanılan birkaç pps'ten çok daha pahalı.
2. **Limitin altına da düşme.** Bot çalışırken gerçekleşen pps hedefin altına inmemeli. Boş kalan slot = kayıp.
   **İstisna (kullanıcı onayı, 2026-11-29):** hedef 85→84, max 87→86, hard floor 84.
   Gerçek kullanımda son paketin reddedilip tekrar konması 140 ms'ye varan gecikme
   yarattığı için 1 pps'lik bilinçli pay bırakılır; amaç panel pps'ini 84'e
   sabitlemek, 85'i aşan burst'lerden kaçınmaktır.
3. **Onarım çizimden önceliklidir.** Çizim, onarımdan artan bütçeyle ilerler.
4. **Koruma tepkisi minimum olmalı.** Rakip piksel olayı geldiği andan düzeltme paketi yazılana kadar geçen süre (olay→gönderim) minimum. Sıcak yolda allocation, lock, hash, log yok.
5. **Her piksel gönderiminden sonra bir sonrakini seçmek için harcanan hesaplama minimuma insin.** Bunun yolu ön hesaplama ve geç bağlamadır (detay: `docs/PERFORMANCE.md`).

### Ölçüm metrikleri

Olay→gönderim gecikmesi (p50/p99), gerçekleşen pps ve utilization (gerçekleşen/hedef), onarım başarı oranı, saldırı sonrası tam restore süresi.

## Oturum başlangıç rutini

1. Bu dosyayı oku.
2. `docs/ARCHITECTURE.md` dosyasını oku (modül haritası, veri akışı).
3. `docs/WORKFLOW.md` dosyasını oku (log, commit, geri alma kuralları).
4. `docs/PERFORMANCE.md` dosyasını oku (stratejiler, ölçüm zorunluluğu).
5. `docs/DEVLOG.md` dosyasındaki son 5 girdiyi oku.
6. `git status` ve `git log -5 --oneline` çalıştır. Temiz bir başlangıç noktası olduğundan emin ol.

## Dosya haritası

| Dosya | Ne işe yarar |
|---|---|
| `AGENTS.md` | Bu dosya, genel çerçeve ve değişmez kurallar |
| `docs/ARCHITECTURE.md` | Modül haritası, veri akışı, thread yapısı |
| `docs/WORKFLOW.md` | Log tutma, commit, geri alma kuralları |
| `docs/PERFORMANCE.md` | Hedefler, çizim stratejileri, hız teknikleri, ölçüm |
| `docs/BUGHUNT.md` | Bug hunting kontrol listesi |
| `docs/DEVLOG.md` | Ajanın yaptığı her işin kaydı |
| `docs/BENCHMARKS.md` | Benchmark sonuçları (ajan oluşturur ve güncel tutar) |
| `docs/bench-baseline.json` | quickbench baz değerleri (yalnızca kullanıcı isterse güncellenir) |
| `docs/CHANGELOG-eski.md` | Eski değişiklik günlüğü (referans/arşiv) |
| `src/bin/quickbench.rs` | Ağsız hızlı ölçüm (olay→gönderim, pacer, allocation) |
| `src/bin/sim.rs` | Sahte saldırgan simülasyonu (fifo/lifo) |
| `src/bin/bench.rs`, `src/bin/golden.rs` | Planlama benchmark'ı ve golden parite testi |
| `src/simcore/mod.rs` | Ağsız simülasyon çekirdeği |

## Temel kurallar

- Derleme: `cargo build --release`. Her işin sonunda hatasız derlenmeli. Performans ölçümü her zaman `--release` ile yapılır.
- `cargo clippy` yeni kodda yeni uyarı çıkarmamalı.
- Emin olmadığın şeyi tahmin etme, kullanıcıya sor.
- İstenmeyen refactor yapma. İş neyse onu yap.
- Gizli bilgileri (token, cookie, auth) koda, loga veya commit'e koyma. Auth `bot-auth.json`'da tutulur, `.gitignore`'dadır.
- Büyük veya riskli değişiklikten önce planı kısaca yaz, onay al.
- Performansı etkileyen her değişiklikte önce/sonra ölçüm yap. "Daha hızlı olmalı" varsayımı kabul edilmez.
- Referans JS botuyla davranış paritesi korunur. Parite bozacak değişiklik için önce sor.
- Gömülü dosyaların (`assets/logo.png`, `assets/mapdata.bin`, `overlay.js`, `ref_style.css`, `ref_wrap.html`) yollarını değiştirme.
- Bot mantığını ağa bağlanmadan test edebilmek için sahte tuval/sahte saldırgan simülasyonu kullan. Gerçek siteye karşı test sadece kullanıcı isterse.

## Her işin akışı (özet)

```
Başla → DEVLOG'a "başladı" yaz → kodla → derle/test et → ölç →
kullanıcıya göster → başarılıysa commit+push → DEVLOG'a "bitti" yaz → sonraki iş
```

Başarısızsa ve kullanıcı "geri al" derse: `docs/WORKFLOW.md` içindeki geri alma adımları.
