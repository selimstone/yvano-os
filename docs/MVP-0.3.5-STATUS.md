# YVANO OS MVP 0.3.5 — imleç ve yeniden çizim durumu

> **Dal:** `mvp/0.3.5`  
> **Taban:** `main` / MVP 0.3.4  
> **Kapsam:** Bu dal yalnızca özgün imleç çizimi ve fare hareketi sırasında framebuffer yenileme davranışını iyileştirir. Değişiklikler main dalına otomatik aktarılmaz.

## Amaç

- Fare hareket ederken kaybolan yazılımsal imleci görünür ve kararlı tutmak.
- Start menüsünde pointer her hareket ettiğinde menünün tamamının yeniden birleştirilmesini önlemek.
- Üçüncü taraf `.cur` / `.ani` dosyaları yerine YVANO projesine ait özgün imleç şekilleri kullanmak.

## Uygulama

- Ok, el, I-beam ve çapraz boyutlandırma imleçleri `kernel/src/cursor.rs` içinde kaynak kodla tanımlanır.
- İmleç üç opak renkten oluşan yüksek kontrastlı bir palet kullanır; alfa karıştırma yapılmaz.
- En fazla 24×28 piksel boyutundaki save-under tamponu, imleç altındaki ham GOP piksel değerlerini saklar. Pointer-only hareketinde önce eski alan geri yüklenir, yeni alan saklanır ve imleç tekrar çizilir.
- Pointer'ın konumu/şekli dışında hiçbir masaüstü durumu değişmediyse `cursor_only_fast_path` kullanılır. Bu yol wallpaper, pencereler, dock veya Start menüsü çizim fonksiyonlarını çağırmaz.
- Start menüsü hover hedefi değiştiğinde sadece önceki ve yeni kart/düğme dikdörtgenleri hasarlı alan olarak işaretlenir.

## Doğrulama

CI/QEMU senaryosu şu kontrolleri yapar:

- 1280×720 ve 1024×768 ekranlarda fare hareketinin ara karelerinde özgün cyan/beyaz imleç piksel imzası bulunur.
- Start menüsü açıkken aynı uygulama kartının içinde tekrarlanan hareket, `Start menu cursor-only motion fast path: PASS` tanı işaretini üretir.
- Dock hover/çıkışı, menü açılışı, dosya yöneticisi, Terminal ve pencere taşıma/boyutlandırma regresyonları önceki QEMU senaryolarıyla korunur.
- Normal Rust format, Clippy, UEFI derleme ve platform-core testleri mevcut CI iş akışında çalıştırılır.

> QEMU/OVMF doğrulaması emüle PS/2 ve framebuffer davranışını kapsar. Gerçek dizüstü touchpad'i, USB HID, fiziksel GPU veya monitör tarama/tearing davranışı için donanım testi yerine geçmez.
