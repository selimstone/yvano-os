# YVANO OS Roadmap

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

Bir kilometre taşı ancak çıkış kriteri test edilip belgelendiğinde tamamlanır. Görsel bir placeholder etkileşimli özellik sayılmaz; başarılı derleme tek başına donanım testi değildir.

## M0 — Depo temeli
- [x] Rust workspace, UEFI hedefi ve CI
- [x] Bootloader/kernel ayrımı

## M1 — UEFI MVP 0.1.0
- [x] UEFI bootloader ayrı kernel imajını başlatır
- [x] Kernel UEFI Boot Services'i bırakır ve COM1 tanılama verir
- [x] QEMU/OVMF açılış testi

## M2 — GOP ve yazı katmanı
- [x] GOP framebuffer yakalama ve piksel/şekil çizimi
- [x] Inter Variable TTF `fontdue` rasterizasyonu
- [x] ASCII/Türkçe glyph atlası ve alpha-blended coverage çizimi
- [x] QEMU framebuffer görüntüleri
- [ ] GPU acceleration/compositor (ayrı kapsam)

## M3 — Çekirdek bellek temeli
- [x] Ring-0 GDT ve fail-safe IDT
- [x] UEFI memory map üzerinden sınırlı fiziksel frame allocator
- [ ] CPU exception/diagnostics
- [ ] Sanal bellek/page table
- [ ] Kernel heap
- [ ] ELF kernel loader

## M4 — Donanım keşfi ve IRQ
- [ ] PIC/APIC ve gerçek IRQ handler'ları
- [ ] Timer/scheduler
- [ ] PCI configuration-space keşfi
- [ ] xHCI/USB enumeration/transfer
- [ ] USB HID keyboard/mouse
- [ ] I2C HID dahili laptop klavyesi/touchpad

## M5 — Etkileşimli masaüstü MVP 0.3.0
- [x] PS/2 polling girdi kuyruğu ve QEMU emülatör doğrulaması
- [x] Türkçe Q scancode eşlemesi ve QEMU karakter testi
- [x] Pencere odaklama, taşıma, resize, minimize, maximize/restore, close
- [x] Başlat menüsü, görev çubuğu, uygulama pencereleri
- [x] CMOS RTC saat/tarih ve QEMU localtime ayarı
- [x] Bildirim servisi ve açılır panel
- [x] Dosya Yöneticisi ve dosya satırı sağ tık menüsü
- [x] RAMFS üzerinde klasör/dosya oluşturma, kopyalama, rename, delete, preview
- [ ] Fiziksel USB/dizüstü girdi testi

## MVP 0.3.1 — masaüstü kararlılığı ve güvenli test

- [x] Görev çubuğunda hover durumunu kontrol bazında dirty-region ile yeniden çizme
- [x] Terminal yazımında giriş satırını sınırlı yeniden çizme
- [x] Dosya adı yeniden adlandırma giriş alanını sınırlı yeniden çizme
- [x] Üstteki opak pencere taşınırken eski/yeni birleşik alanı tek clipped scene pass ile çizme
- [x] Başlat menüsü konumu ve özgün Y simgesi
- [x] UEFI Runtime üzerinden sanal kapatma ve warm reboot
- [x] QEMU etkileşim testinde terminal reboot ve dosya adı hızlı yazım senaryoları
- [x] Fiziksel USB testini kapsam dışı bırakıp QEMU/OVMF güvenli test yönergesini öne çıkarma
- [ ] Donanımsal compositor, double buffering ve vsync
- [ ] Gerçek Wi-Fi: PCI keşfi, chipset sürücüsü, firmware yükleme ve ağ yığını
- [ ] NTP, RTC düzeltme ve saat dilimi desteği
- [ ] Çoklu çözünürlük/DPI font kalite doğrulaması
- [ ] USB HID/I2C HID ve fiziksel Acer doğrulaması (yalnızca ileride ayrı güvenlik incelemesiyle)

## M6 — Kalıcı depolama
- [ ] Block-device abstraction
- [ ] GPT/MBR partition discovery
- [ ] FAT32 read/write
- [ ] Ayrı QEMU disk imajında create/write/reboot/read doğrulaması
- [ ] Kalıcı dosya sistemine bağlı File Manager

**Not:** M5 Dosya Yöneticisi işlemleri yalnızca geçici RAMFS üzerindedir. M6 ve kalıcı depolama tamamlanmış değildir.

## M7 — Donanım entegrasyonu
- [ ] Harici USB keyboard/mouse/storage
- [ ] Acer Nitro ANV15-52 üzerinde kontrollü fiziksel doğrulama
- [ ] Desteklenmeyen aygıtları ve sınırları belgeleme
