# MVP 0.3.1 → 0.3.2 Entegrasyon Notları

> **Kapsam:** Bu belge, MVP 0.3.2'de geliştirilen host-side update altyapısını main / MVP 0.3.4 içindeki güncel durumuyla açıklar.

> **Tarihsel entegrasyon notu:** Bu belge 0.3.1 ve 0.3.2 dallarının ilk birleştirme planını kaydeder. Bu entegrasyon daha sonra tamamlandı; 0.3.2 platform/update altyapısı ve 0.3.1 masaüstü temeli MVP 0.3.4 ile birlikte main dalına alındı. Aşağıdaki eski plan maddeleri güncel yapılacaklar listesi değildir.

## Gerçekleşen entegrasyon durumu

- [x] 0.3.1 masaüstü çizim ve güç yönetimi temelinin korunması.
- [x] 0.3.2 platform-core, ağ/depolama algoritmaları ve host-side USB updater altyapısının entegre edilmesi.
- [x] 0.3.4 masaüstü görünümü, dock/imleç redraw düzeltmeleri ve testlerin main dalına birleştirilmesi.
- [x] Birleştirme sonrası CI ve Update Tooling iş akışlarının başarılı olması.

## Dal sınırları

- MVP 0.3.1 masaüstü özelliklerini geliştiren bağımsız dal olarak kalır.
- MVP 0.3.2 başlangıçta main commit b37e348a758fc425afcf92069b0aef8f6aeebf91 üzerinden oluşturulmuştur.
- 0.3.2, 0.3.1 dalına müdahale etmez ve 0.3.1 commit'lerini kendi geçmişine taşımaz.
- Entegrasyon, 0.3.1 main'e birleştirildikten sonra 0.3.2 dalı güncel main üzerine rebase/merge edilerek yapılmalıdır. 0.3.2 değişiklikleri main'e otomatik olarak uygulanmamalıdır.

## Çakışma ihtimali olan dosyalar

| Dosya | Çakışma nedeni |
|---|---|
| kernel/src/main.rs | 0.3.2 sürüm/SBAT/seri marker değişiklikleri; 0.3.1 boot veya kernel başlangıç düzenlemeleriyle çakışabilir. |
| Cargo.toml ve Cargo.lock | Workspace sürümü 0.3.2'ye yükseltildi; diğer dalda bağımlılık veya sürüm değişikliği varsa uzlaştırılmalı. |
| bootloader/src/main.rs | SBAT sürüm string'i değiştirildi; bootloader değişiklikleriyle satır çakışması olabilir. |
| scripts/build.ps1 | YVANO.VERSION oluşturma ve dinamik sürüm okuma eklendi. |
| scripts/prepare-secure-boot.ps1 | Secure Boot artifact adı artık geneldir; MOK subject ve sürüm marker dinamik okunur. |
| .github/workflows/ci.yml | Secure Boot template artifact adı genelleştirildi. |
| README.md, BUILD.md, CHANGELOG.md | 0.3.2 güncelleme açıklamaları eklendi; 3.1 özellik metinleriyle birleştirme gerekebilir. |
| docs/INSTALLATION.md ve docs/SECURE-BOOT.md | USB güncelleme yönergeleri 0.3.2 kapsamında güncellendi. |

## İlk entegrasyon planı (tamamlandı)

1. Önce 0.3.1 branch CI ve QEMU testlerini bitir.
2. 0.3.1'i main'e birleştir.
3. 0.3.2 dalını güncel main üzerine rebase et veya merge et; mevcut commit geçmişini koru.
4. Çakışma dosyalarını yukarıdaki tabloya göre elle uzlaştır.
5. Cargo workspace sürümünün 0.3.2 olduğunu doğrula.
6. bootloader ve kernel SBAT metadata sürümünün 0.3.2 olduğunu doğrula.
7. 0.3.1 masaüstü değişikliklerinin silinmediğini ve 0.3.2 build/update dosyalarının kaldığını doğrula.
8. Rust CI, QEMU/OVMF, update-tooling workflow ve Windows PowerShell parse/build kontrollerini çalıştır.
9. Ayrı, yazılabilir test USB'sinde Secure Boot ve standart UEFI güncelleme akışlarını test et.
10. Tüm çıkış kriterleri karşılandıktan sonra main'e PR/merge ve Release tag planını hazırla.

## Değişiklik kapsamı

0.3.2 güncelleme araçları UEFI bootloader/kernel paketler; masaüstünün Settings penceresine güncelleme paneli eklemez. 0.3.1 ile birleştirme sonrasında kernel'in ağ, kalıcı dosya sistemi ve USB block-device desteği hâlâ yoksa bu sınır devam eder. In-OS update UI için bu çekirdek altyapıları ayrı milestone olarak planlanmalıdır.
