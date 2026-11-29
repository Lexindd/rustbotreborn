# DEVLOG.md

Ajanın yaptığı her işin kaydı. **Yeni girdi en üste** eklenir. Format ve kurallar: `docs/WORKFLOW.md`.

---

## [2026-11-29 14:35] CEF iskeleti kaldırılıp tao/wry derleme düzeni kuruldu, repo sadeleştirildi
- Durum: BAŞLADI
- Ne yapıldı: Git geçmişinde çalışan tao/wry manifesti olmadığı doğrulandı (1de3790 boş, 11496b2 yalnızca CEF). Kullanıcı onayıyla CEF kaldırılacak, dağıtım/yedek çıktıları silinecek, dokümanlar sadeleştirilecek.
- Değişen dosyalar: henüz yok (analiz tamamlandı)
- Derleme: HATA (mevcut CEF manifesti GNU hedefinde `cef-dll-sys` build scriptinde duruyor)
- Ölçüm: -
- Commit: yok
- Notlar: MSVC toolchain kurulu ama `link.exe` yok; derleme GNU toolchain ile denenecek. Git push YASAK (kullanıcı talebi).

## [YYYY-MM-DD HH:MM] Örnek girdi (ilk gerçek girdiyle değiştir)
- Durum: BAŞARILI
- Ne yapıldı: Proje temizlendi, AGENTS.md ve docs/ klasörü eklendi
- Değişen dosyalar: AGENTS.md, docs/*
- Derleme: OK
- Ölçüm: -
- Commit: <hash>
- Notlar: -
