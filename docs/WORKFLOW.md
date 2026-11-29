# WORKFLOW.md

Log tutma, commit ve geri alma kuralları. Ajan bunlara **istisnasız** uyar.

## 1. Log tutma (`docs/DEVLOG.md`)

Ajan yaptığı her işi `docs/DEVLOG.md` dosyasına **en üste** (yeni girdi üstte) ekler.

Bir iş başlarken ve bittiğinde girdi yazılır. Format:

```
## [YYYY-MM-DD HH:MM] <kısa iş başlığı>
- Durum: BAŞLADI | BAŞARILI | BAŞARISIZ | GERİ ALINDI
- Ne yapıldı: <1-3 madde>
- Değişen dosyalar: <liste>
- Derleme: OK | HATA
- Ölçüm: <varsa önce/sonra sayıları>
- Commit: <hash veya "yok">
- Notlar: <karşılaşılan sorun, akılda tutulması gerekenler>
```

Kurallar:
- Log dürüst olmalı. Başarısız deneme de yazılır, "neden başarısız oldu" ile birlikte.
- Sadece "yaptım" yazmak yetmez, **neden** öyle yapıldığı kısa not düşülür (ileride AI tekrar aynı hatayı yapmasın).
- Geri alınan işler silinmez, durumu `GERİ ALINDI` olarak güncellenir.

## 2. Commit kuralı

Ajan, **bir işi bitirip başka bir işe başlamadan önce** şunları kontrol eder:

1. `cargo build --release` hatasız mı?
2. `cargo clippy` yeni uyarı çıkarıyor mu?
3. Varsa testler geçiyor mu?
4. Kullanıcı sonucu onayladı mı? ("oldu", "tamam" vb.)

Hepsi evet ise:

```
git add -A
git commit -m "<tip>: <kısa açıklama>"
git push
```

Commit mesajı tipleri: `feat`, `perf`, `fix`, `refactor`, `chore`, `docs`.
Örnek: `perf: ön hesaplamalı çizim sırası eklendi`

Sonra DEVLOG'a hash ile birlikte `BAŞARILI` girdisi yazılır ve yeni işe geçilir.

**Commit etme:**
- Derleme hatalıysa.
- Kullanıcı sonucu onaylamadıysa veya iş yarım ise.
- Gizli bilgi (token, cookie vb.) içeren dosya varsa. Önce kullanıcıyı uyar.

## 3. Geri alma ("geri al" komutu)

Kullanıcı "geri al" derse ajan **son commit'lenmiş duruma** döner. Önce ne kaybedileceğini göster:

1. `git status` ve `git diff --stat` ile commit edilmemiş değişiklikleri listele.
2. Kullanıcıya özetle: "Şu dosyalardaki değişiklikler silinecek: ..." ve onay iste.
3. Onaydan sonra:
   ```
   git restore .          # takip edilen dosyaların değişikliklerini geri al
   git clean -fd          # takip edilmeyen yeni dosyaları sil (SADECE onaydan sonra)
   ```
4. Derle, her şeyin son çalışan hale döndüğünü doğrula.
5. DEVLOG'a ilgili girdiyi `GERİ ALINDI` yap, nedenini yaz.

Daha eski bir noktaya dönmek istenirse (örn. "2 commit önceye dön"):
- Önce `git log --oneline` göster, kullanıcı hangisini istediğini seçsin.
- Paylaşılmış (push edilmiş) geçmişi bozmamak için `git revert` tercih et.
- `git reset --hard` ve `git push --force` **sadece kullanıcı açıkça isterse** ve riski anlattıktan sonra kullanılır.

## 5. Performans/zamanlama değişiklikleri

Performansı veya zamanlamayı etkileyen her değişiklikten sonra:

1. `cargo build --release --bin quickbench` ve `target\release\quickbench.exe` çalıştır.
2. Sonuç `docs/BENCHMARKS.md` ve `docs/DEVLOG.md`'ye yazılır (önce/sonra sayılar).
3. `QUICKBENCH_FAIL` (bazdan %10+ kötüleşme veya 1 sn limit aşımı) ise **commit etme**; değişikliği geri al, DEVLOG'a "denendi, işe yaramadı" yaz.
4. `docs/bench-baseline.json` yalnızca kullanıcı açıkça isterse güncellenir. `--init` bayrağı ilk baz oluşturmak dışında kullanılmaz.

## 4. Güvenlik ağı

- Riskli büyük işlerden önce geçici branch aç: `git checkout -b deneme/<is-adi>`. Başarılı olursa main'e birleştir, olmazsa branch'i at.
- Kullanıcının haberi olmadan hiçbir zaman force push, branch silme, geçmiş yeniden yazma yapma.
