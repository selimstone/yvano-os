# YVANO OS Mimarisi

> **Dal kapsamı (MVP 0.2.0):** Bu dal, 0.1.0 UEFI tabanı üzerine GOP framebuffer masaüstü prototipini, PS/2 polling girişini, Başlat menüsünü ve pencere yöneticisini ekler. Inter/RTC/RAMFS File Manager, 0.3.x güncelleme altyapısı, USB HID ve kalıcı depolama bu dalda yoktur.

## Mevcut açılış zinciri

1. UEFI firmware, `EFI/BOOT/BOOTX64.EFI` dosyasını başlatır.
2. Rust UEFI bootloader, aynı EFI bölümünden `EFI/BOOT/YVANO.EFI` kernel imajını okur.
3. Bootloader, kernel'i UEFI `LoadImage` / `StartImage` servisleriyle başlatır.
4. Kernel GOP framebuffer bilgisini Boot Services açıkken alır.
5. Kernel `ExitBootServices` çağırır ve kendi GDT/IDT tablolarını yükler.
6. Kernel, son UEFI bellek haritasındaki conventional memory bölgelerinden sınırlı 4 KiB fiziksel frame allocator oluşturur.
7. GOP framebuffer masaüstü çizimi ve polled PS/2 uyumlu giriş döngüsü devam eder.

## Bellek başlangıç katmanı

Fiziksel frame allocator; toplam frame, kullanılabilir frame, tahsis edilmiş frame ve tutulan conventional memory bölge sayılarını raporlar. Açılış öz denetimi iki frame'in hizalı ve farklı olduğunu ve sayaçların tutarlı kaldığını doğrular.

Bu allocator fiziksel adres döndürür; henüz page table oluşturmaz, adres eşlemez, frame içeriğine erişmez veya serbest bırakma yapmaz. Bu yüzden sanal bellek ve heap mevcut değildir.

## UEFI / ELF geçiş planı

Kernel halen UEFI PE/COFF imajıdır. Bağımsız ELF kernel'e geçiş, mevcut UEFI açılış zinciri korunarak ayrı bir yükleyici kilometre taşı olarak uygulanacaktır. Paylaşılan `yvano-boot-info` crate'i sürümlü ABI taslağıdır; şu anda aktif boot handoff olarak kullanılmamaktadır.

## Donanım ve masaüstü

- Ekran: GOP framebuffer doğrudan yazımı.
- Girdi: i8042 PS/2 polling; USB HID değildir.
- CPU tabloları: ring-0 GDT ve fail-safe IDT; maskable IRQ'lar kapalıdır.
- Depolama, PCI keşfi, xHCI/USB HID, ağ ve kullanıcı alanı: henüz uygulanmamıştır.
- Masaüstü: görev çubuğu, Başlat menüsü, Sistem Bilgisi, Ayarlar ve Terminal; pencere taşıma, boyutlandırma, küçültme/geri getirme ve kapatma QEMU QMP testleriyle doğrulanmıştır.

## Test kapsamı

CI, 512 MiB ve 1024 MiB QEMU/OVMF açılışlarını, 1280x720 hedefini ve PS/2 emülasyonu üzerinden masaüstü etkileşimlerini doğrular. Bu testler gerçek fiziksel donanım desteğini kanıtlamaz.
