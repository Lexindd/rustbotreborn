# AGENTS.md

Bu dosya, projede çalışan AI ajanının **her oturumun başında okuması gereken** ana dosyadır.

## Proje

pixelplace.io için Rust ile yazılmış çizim botu. Site kurallarına uygun, legal kullanım.

## Amaç

**Minimum gecikme, maksimum performans.** Bot, verilen görseli/çizimi mümkün olan en hızlı ve en verimli şekilde tuvale basmalı. Bunun için stratejik çizim yöntemleri kullanılır (detay: `docs/PERFORMANCE.md`).

Her değişiklikte şu soruyu sor: "Bu, çizim hızını/verimini artırıyor mu, en azından düşürmüyor mu?"

## Oturum başlangıç rutini

1. Bu dosyayı oku.
2. `docs/WORKFLOW.md` dosyasını oku (log, commit ve geri alma kuralları).
3. `docs/DEVLOG.md` dosyasındaki son 5 girdiyi oku.
4. `git status` ve `git log -5 --oneline` çalıştır. Temiz bir başlangıç noktası olduğundan emin ol.

## Dosya haritası

| Dosya | Ne işe yarar |
|---|---|
| `AGENTS.md` | Bu dosya, genel çerçeve |
| `docs/WORKFLOW.md` | Log tutma, commit, geri alma kuralları |
| `docs/PERFORMANCE.md` | Performans hedefleri, çizim stratejileri, ölçüm |
| `docs/BUGHUNT.md` | Bug hunting kontrol listesi |
| `docs/DEVLOG.md` | Ajanın yaptığı her işin kaydı |

## Temel kurallar

- Derleme komutu: `cargo build --release`. Her işin sonunda derleme hatasız olmalı.
- `cargo clippy` uyarıları yeni kodda sıfır olmalı.
- Emin olmadığın şeyi tahmin etme, kullanıcıya sor.
- Kullanıcının istemediği refactor yapma. İş neyse onu yap.
- Gizli bilgileri (token, cookie, auth kodu) koda veya commit'e koyma. Yerel config kullan, `.gitignore`'a ekle.
- Büyük/riskli değişiklikten önce planı kısaca yaz, onay al.
- Performansı etkileyen her değişiklikte önce/sonra ölçüm yap, "daha hızlı olmalı" varsayımıyla bırakma.

## Her işin akışı (özet)

```
Başla → DEVLOG'a "başladı" yaz → kodla → derle/test et → ölç →
kullanıcıya göster → başarılıysa commit+push → DEVLOG'a "bitti" yaz → sonraki iş
```

Başarısızsa ve kullanıcı "geri al" derse: `docs/WORKFLOW.md` içindeki geri alma adımları.
