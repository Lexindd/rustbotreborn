# PERFORMANCE.md

Projenin ana amacı: **minimum gecikme, maksimum çizim verimi.**

## Hedefler

- Piksel başına gecikmeyi minimuma indirmek.
- Çizim sırasında CPU'nun "hesapla-bekle-hesapla" döngüsünde boşa zaman harcamaması.
- Ağ tarafında boşta kalma süresini (idle) sıfıra yakın tutmak: gönderilecek bir sonraki pikselin her zaman hazır olması.
- Aynı görseli daha az mesajla/daha kısa sürede basmak.

## Çizim stratejileri

### A) Anlık hesaplama (interleaved)
Her pikselde: konumu hesapla → pikseli gönder → tekrar hesapla → gönder.

- Artı: basit, bellek az kullanır, ortada plan değişirse esnek.
- Eksi: hesaplama süresi her piksele eklenir, gönderim arasında boşluk oluşur. **Varsayılan olarak hedeflenen yöntem değildir.**

### B) Ön hesaplama (precompute-then-draw)
Önce tüm çizim planı hesaplanır (sıra, renk, konum), sonra hazır listeden art arda gönderilir.

- Artı: gönderim sırasında hesaplama yok, gecikme minimum, tahmin edilebilir performans.
- Eksi: başlangıçta hesaplama süresi ve bellek maliyeti. Tuval çizim sırasında değişirse plan eskiyebilir.
- Hedef: bu yöntem **varsayılan** olsun, başlangıç maliyeti ölçülsün.

### C) Hibrit / pipeline
Bir iş parçacığı planı üretirken diğeri hazır parçaları gönderir (üretici-tüketici). Hesaplama ve gönderim üst üste biner.

- Çoğu durumda en iyi gecikme/bellek dengesi. Kanal (channel) tabanlı yapı düşünülmeli.

### Ek stratejiler (değerlendirilecek)
- **Çizim sırası optimizasyonu:** Aynı renkleri grupla (renk değiştirme maliyeti varsa), komşu pikselleri yakın sırada gönder.
- **Diff tabanlı çizim:** Tuvalde zaten doğru renkte olan pikselleri atla, sadece farkı çiz.
- **Önceliklendirme:** Önemli/dikkat çeken bölgeleri önce çiz, ya da tersi, kullanıcı tercihine göre.
- **Toplu gönderim (batching):** Site protokolü izin veriyorsa mesajları birleştir.
- **Yeniden kullanım:** Tekrarlı bellek ayırmalardan (allocation) kaçın, buffer'ları baştan ayır.

## Rust'ta performans kuralları

- Sıcak yolda (hot path) `clone()`, `String` oluşturma, `Vec` yeniden ayırma yok.
- `Vec::with_capacity` ile önceden yer ayır.
- Gerekmedikçe `Mutex` kilitleri sıcak yolda tutulmaz. Kanal veya lock-free yapıları değerlendir.
- Ağ I/O'su asenkron, hesaplama senkron ve ayrı thread'de olmalı. Hesaplama async runtime'ı bloklamasın.
- Release profili `Cargo.toml`'da optimize edilmiş olsun:
  ```toml
  [profile.release]
  opt-level = 3
  lto = "fat"
  codegen-units = 1
  panic = "abort"
  ```
  (Eklemeden önce kullanıcıya sor, `panic = "abort"` davranışı değiştirir.)
- `cargo flamegraph` veya benzeri ile profil çıkar, tahminle optimize etme.

## Ölçüm zorunluluğu

Performansı etkileyen **her** değişiklikte:

1. Değişiklikten **önce** ölçüm al.
2. Değişiklikten **sonra** aynı koşullarda ölç.
3. Sonucu `docs/DEVLOG.md`'ye yaz.

Ölçülecek metrikler:
- Toplam çizim süresi (belirli bir test görseli için)
- Piksel başına ortalama gecikme
- Planlama (ön hesaplama) süresi
- Bellek kullanımı
- Gönderimler arası boşluk (idle süresi)

Ölçüm yapılmadan "daha hızlı" iddiası kabul edilmez. Hız düşüren değişiklik, açık bir nedeni yoksa geri alınır.

## Sınırlar

- Sitenin kuralları ve sunucunun kabul ettiği hız/protokol sınırları içinde kal.
- Hız uğruna doğruluktan ödün verme: yanlış piksel basan hızlı bot, yavaş ve doğru olandan kötüdür.
