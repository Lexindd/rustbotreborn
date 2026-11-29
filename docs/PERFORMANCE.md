# PERFORMANCE.md

Hedef: **rakiplere karşı üstünlük.** Bunun iki ayağı var: (1) pps limitinin her zaman tam kullanımı, (2) koruma tepkisinin minimum gecikmesi.

## Bütçe gerçeği

85 pps = piksel başına ~11,7 ms. Bir hamleyi hesaplamak mikrosaniyeler sürer. Yani pps kaybının ve tepki gecikmesinin asıl sebepleri **zamanlayıcı hassasiyeti, boş kalan slotlar ve ağ jitter'ıdır**, yavaş hesaplama nadiren olur. Öncelik sırası bu yüzden önemlidir: önce pacing, sonra israf, sonra mikro-optimizasyon.

## Değişmez hedefler

- Gerçekleşen pps, hedefin (85, uygunsa 87) altına düşmesin. Utilization (gerçekleşen/hedef) ölçülür ve %99'un üzerinde tutulur.
- Limit asla aşılmaz. Aşılırsa 5 dakikalık ceza gelir.
- Onarım, çizimden önceliklidir. Tek bütçe paylaşılır.
- Olay→gönderim gecikmesi (rakip piksel olayı → düzeltme paketi yazıldı) minimum.

## 1. Pps'i sabit tutma (en yüksek öncelik)

- **Windows timer çözünürlüğü.** `sleep` varsayılan ~15,6 ms adımlarla çalışır, 11,7 ms'lik aralık bu yüzden ya ~64 pps'e düşer ya dalgalanır. Çözüm: `timeBeginPeriod(1)`, yüksek çözünürlüklü waitable timer (`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`) veya **hibrit bekleme**: aralığın büyük kısmında uyu, son ~1 ms busy-spin. `tokio::time::sleep` pacer için yetersiz olabilir, ölç.
- **Mutlak deadline ile zamanlama.** "Gönder, sonra aralık kadar uyu" yerine `next += interval`. Geç kalınan slotu telafi et ama telafi burst'ünü sınırla (küçük burst limiti), aksi halde limiti aşarsın.
- **Pacer ayrı OS thread'inde**, yüksek öncelikte (`SetThreadPriority`). Async runtime'ı bloklayan iş pacer'a girmez.
- **`TCP_NODELAY` açık.** Nagle paketleri geciktirir. `tokio-tungstenite` kullanılırken soketin nodelay ayarı doğrulanır.
- **Work-conserving pacer.** Pacer'ın önünde her zaman gönderilecek bir piksel hazır olmalı. Boş slot = kayıp pps.
- **Adaptif hedef.** `target_pps` 85 ile başla, `max_pps` 87. Rate limit sinyali gelmeden belirli süre geçerse yavaşça yukarı dene, sinyal gelince hemen düş ve logla. Gerçekleşen pps'i sadece gönderimden değil, **sunucunun piksel kabul yankılarından** ölç.
- **Zamanlama kayması testi.** Dakikalarca çalışan testte pps'in zamanla düşmediğini doğrula.

## 2. Çizim ve hesaplama stratejileri

### A) Anlık hesaplama (interleaved)
Her pikselde hesapla → gönder → tekrar hesapla. Hesaplama süresi her piksele eklenir, slotlar arasında boşluk riski. **Hedeflenen yöntem değildir.**

### B) Ön hesaplama (precompute-then-draw)
Önce tüm çizim planı hesaplanır, sonra hazır listeden art arda gönderilir. Hesaplama gönderimden ayrılır. **Çizim için varsayılan yöntem.**

### C) Hibrit pipeline
Bir thread planı üretirken diğeri hazır parçaları gönderir (üretici-tüketici, kanal). Plan değişirse (rakip/tuval değişimi) güncellenebilir kalır.

### D) Geç bağlama (late binding), asıl kazandıran
- **Derin kuyruk doldurma.** 50 pikseli önceden sıraya dizersen onarım arkada bekler.
- **Doğrusu:** Pacer her slotta *o anda* karar verir: önce onarım kuyruğuna bak, boşsa çizim planından sıradaki pikseli al.
- **Önceden seç, ateşlerken doğrula.** Beklerken sıradaki çizim adayını hazırda tut. Gönderim anında tek bir "hâlâ geçerli mi" karşılaştırması yap. Bu, "bir piksel konulunca sonraki hesaplama minimuma insin" hedefidir.

## 3. Hesaplama teknikleri

- **Düz dizi, hash yok.** Tuval ve hedef `Vec<u8>`, `idx = y*w+x`. Korunan alan bitset. Rakip piksel kontrolü: tek dizi erişimi + karşılaştırma. Hash zorunluysa hızlı hasher (FxHash/ahash).
- **Onarım kuyruğu:** önceden ayrılmış halka tampon (ring buffer), kilitsiz SPSC. Sıcak yolda `Mutex` yok.
- **Paketleri önceden serileştir.** Mesaj formatı sabitse hazır bayt şablonu tut, gönderimde sadece koordinat/renk alanlarını yaz. Buffer'ları yeniden kullan.
- **Elle ayrıştırma.** Soketten gelen piksel olayını tam `serde_json` deserialize yerine bayt dilimi üzerinde doğrudan sayıları okuyarak işle (zero-copy). Yoğun olay akışında fark eder.
- **Diff ile israfı sıfırla.** Zaten doğru renkte olan piksele bütçe harcama. Planlamada tuval ile hedefi karşılaştır, sadece farkı çiz.
- **Renk eşleştirme için LUT.** `pixel/image.rs`'te her piksel için palette en yakın rengi aramak yerine önceden hesaplanmış tablo (örn. 5 bit/kanal).
- **Planlamayı paralelleştir** (`rayon`). Sadece başlangıç hesaplamasında, sıcak yolda değil.
- **Ön tahsis:** `Vec::with_capacity`, sıcak yolda `clone()` ve allocation yok. `dhat` ile allocation sayısı ölçülür.
- **Hot path'te log yok.** Olay CSV'si ve loglar ayrı thread'e kanalla gider.
- **Hızlı saat:** `Instant` yeterli, sıcak yolda ağır syscall yok.
- **Onarım önceliklendirme stratejisi:** Aynı anda birden fazla piksel bozulursa sıra nasıl seçilir (en eski saldırı, en değerli bölge, saldıran hızı)? Bunu benchmark'ta karşılaştırılabilir hale getir.

## 4. Derleyici ve profil

```toml
[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"
```

`panic = "abort"` davranışı değiştirir, eklemeden önce kullanıcıya sor. `RUSTFLAGS="-C target-cpu=native"` kendi makinede hız kazandırır ama exe eski işlemcilerde çalışmayabilir, başkasına dağıtılacaksa kullanma. Profil için `cargo flamegraph`, allocation için `dhat`, mikro benchmark için `criterion`.

## 5. Ölçüm zorunluluğu

Performansı etkileyen **her** değişiklikte:

1. Önce ölçüm al, sonra değiştir, aynı koşullarda tekrar ölç.
2. Sonucu `docs/BENCHMARKS.md` ve `docs/DEVLOG.md`'ye yaz.

Metrikler:
- **Olay→gönderim gecikmesi** (p50/p99): rakip piksel olayı geldi → düzeltme paketi yazıldı.
- **Gerçekleşen pps ve utilization** (hedefe oranı), uzun koşuda kayma.
- **Saldırı sonrası tam restore süresi.**
- **Onarım başarı oranı.**
- Planlama (ön hesaplama) süresi, bellek, allocation sayısı.

Testler **sahte tuval + sahte saldırgan** simülasyonuyla yapılır (belirli hızda rastgele pikselleri bozan mock). Böylece sonuçlar tekrarlanabilir, her commit'te karşılaştırılabilir olur.

Ölçüm yapılmadan "daha hızlı" iddiası kabul edilmez. Hız veya pps düşüren değişiklik, açık bir gerekçesi yoksa geri alınır.

## Sınırlar

- pps limitini aşma. Rate limit cezası bütün kazanımı siler.
- Hız uğruna doğruluktan ödün verme: yanlış piksel basan hızlı bot, yavaş ve doğru olandan kötüdür.
- Sitenin kurallarına uy.
