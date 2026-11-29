# BUGHUNT.md

Bir geliştirme turunun **sonunda** ajanın yaptığı bug hunting prosedürü. Yeni özellik/optimizasyon bittikten ve commit'ten önce çalıştırılır.

## Ne zaman?

- Büyük bir özellik veya performans değişikliği bittiğinde.
- Kullanıcı "bug hunting yap" dediğinde.
- Sürüm/release öncesi.

## Prosedür

### 1. Otomatik kontroller
```
cargo build --release
cargo clippy -- -W clippy::all
cargo test
cargo fmt --check
```
Hata/uyarı varsa düzelt. Uyarıyı `#[allow]` ile susturma, nedenini anlamadan geçme.

### 2. Kod gözden geçirme kontrol listesi

**Doğruluk**
- [ ] Piksel koordinatları sınır dışına taşabilir mi? (off-by-one, tuval boyutu)
- [ ] Renk indeksi/paleti geçerli aralıkta mı?
- [ ] Ön hesaplanan plan, tuval değiştiğinde bozuluyor mu? Eski plan nasıl yönetiliyor?
- [ ] Tamsayı taşması / negatife düşme (`usize` çıkarma) var mı?

**Hata yönetimi**
- [ ] Sıcak olmayan yollarda `unwrap()` / `expect()` / `panic!` kaldı mı? Ağ hatasında bot çöküyor mu?
- [ ] Bağlantı koptuğunda yeniden bağlanma ve kaldığı yerden devam doğru çalışıyor mu?
- [ ] Sunucudan beklenmeyen/bozuk mesaj gelirse ne oluyor?

**Eşzamanlılık**
- [ ] Deadlock ihtimali (iç içe kilitler)?
- [ ] Kanal dolması / tüketicinin takılması ile üreticinin sonsuza kadar beklemesi?
- [ ] Paylaşılan durumda yarış koşulu (race condition)?
- [ ] Görev iptali/kapatma (shutdown) temiz mi?

**Kaynak kullanımı**
- [ ] Bellek sızıntısı veya sınırsız büyüyen koleksiyon?
- [ ] Gereksiz tekrarlı ayırma (allocation) sıcak yolda?
- [ ] Açık kalan bağlantı/dosya/thread?

**Performans regresyonu**
- [ ] Son değişiklikten sonra standart test görselinde süre arttı mı? (`docs/PERFORMANCE.md` metrikleri)

**Güvenlik/gizlilik**
- [ ] Token, cookie, kimlik bilgisi koda, loga veya commit'e sızmış mı?
- [ ] Loglarda hassas bilgi yazılıyor mu?

### 3. Çalışma zamanı testi
- Küçük bir test görseliyle gerçek akışı çalıştır, çıktıyı gözle doğrula.
- Uç durumlar: boş görsel, tek piksel, tuval sınırındaki pikseller, çok büyük görsel, bağlantı kesintisi.

### 4. Raporlama
Bulunan her bug için `docs/DEVLOG.md`'ye yaz:

```
- Bug: <ne>
- Yer: <dosya:satır>
- Sebep: <neden oluştu>
- Çözüm: <ne yapıldı> | AÇIK (kullanıcıya soruldu)
```

Düzeltilemeyen veya karar gerektiren bug'ı kullanıcıya bildir, kendi başına riskli düzeltme yapma.

### 5. Bitiş
Tüm düzeltmelerden sonra tekrar `cargo build --release` + `cargo clippy` çalıştır. Temizse `docs/WORKFLOW.md` kuralıyla commit et.
