# YVANO OS MVP 0.3.5 — imleç ve yeniden çizim durumu

> **Dal:** `mvp/0.3.5`  
> **Taban:** `main` / MVP 0.3.4  
> **Kapsam:** Bu dal özgün imleç çizimini, damage-aware framebuffer yenilemesini, kalıcı duvar kâğıdı seçimini ve x86 yeniden başlatma fallback'ini içerir. Değişiklikler main dalına otomatik aktarılmaz.

## Amaç

- Fare hareket ederken kaybolan yazılımsal imleci görünür ve kararlı tutmak.
- Start menüsünde pointer her hareket ettiğinde menünün tamamının yeniden birleştirilmesini önlemek.
- Üçüncü taraf `.cur` / `.ani` dosyaları yerine YVANO projesine ait özgün imleç şekilleri kullanmak.
- İmleç piksellerinin dock veya diğer UI katmanlarının altında kalmasını önlemek.
- Yerleşik duvar kâğıtlarını seçip UEFI NVRAM'de saklamak; firmware ResetSystem geri döndüğünde x86 yeniden başlatma fallback'i denemek.

## Uygulama

- Ok, el, I-beam ve çapraz boyutlandırma imleçleri `kernel/src/cursor.rs` içinde kaynak kodla tanımlanır.
- İmleç üç opak renkten oluşan yüksek kontrastlı bir palet kullanır; alfa karıştırma yapılmaz.
- İmleç şekilleri sabit geometrilerle çizilir; save-under tamponu yoktur.
- İmlecin eski/yeni sınırları damage manager'a eklenir, clip-aware compositor arka plan ve üst katmanları bu bölgelerde yeniden oluşturur, imleç en son çizilir.
- Start menüsü hover hedefi değiştiğinde sadece önceki ve yeni kart/düğme dikdörtgenleri hasarlı alan olarak işaretlenir.

## Doğrulama

CI/QEMU senaryosu şu kontrolleri yapar:

- 1280×720 ve 1024×768 ekranlarda fare hareketinin ara karelerinde özgün cyan/beyaz imleç piksel imzası bulunur.
- Start menüsü açıkken aynı uygulama kartının içinde tekrarlanan hareket, `Start menu cursor-only motion fast path: PASS` tanı işaretini üretir.
- 4 yerleşik duvar kâğıdı seçeneği Settings ekranında sunulur ve UEFI NVRAM'de saklanır.
- Firmware reset isteği geri dönerse cold restart için CF9 chipset ve 8042 fallback'i denenir.
- Dock hover/çıkışı, menü açılışı, dosya yöneticisi, Terminal ve pencere taşıma/boyutlandırma regresyonları önceki QEMU senaryolarıyla korunur.
- Normal Rust format, Clippy, UEFI derleme ve platform-core testleri mevcut CI iş akışında çalıştırılır.

> QEMU/OVMF doğrulaması emüle PS/2 ve framebuffer davranışını kapsar. Gerçek dizüstü touchpad'i, USB HID, fiziksel GPU veya monitör tarama/tearing davranışı için donanım testi yerine geçmez.
