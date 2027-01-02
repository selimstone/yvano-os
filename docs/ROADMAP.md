# YVANO OS Roadmap

> **Dal kapsamı (MVP 0.3.0):** Bu dal 0.1.0–0.2.0 temeli üzerine Inter font atlasını, RTC saat/tarihini, bildirim panelini, Türkçe Q klavye eşlemesini ve geçici RAMFS Dosya Yöneticisi işlemlerini ekler. 0.3.1 çizim iyileştirmeleri, 0.3.2 ağ/depolama/güncelleme altyapısı ve 0.3.4 masaüstü tasarımı bu dalda yoktur.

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
