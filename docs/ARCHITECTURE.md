# YVANO OS Mimarisi

## Açılış zinciri

1. UEFI firmware, `EFI/BOOT/BOOTX64.EFI` dosyasını başlatır.
2. Rust UEFI bootloader, aynı EFI medyadaki `EFI/BOOT/YVANO.EFI` kernel imajını okur ve UEFI image services üzerinden başlatır.
3. Kernel GOP framebuffer modunu ve adresini alır; Inter Variable/DejaVu Sans Mono glif atlaslarını ve W11 Cursor Light Free `.cur` imleç varlıklarını Boot Services kapanmadan önbelleğe alır.
4. Kernel CMOS RTC ilk örneğini okur ve `ExitBootServices` çağırır.
5. Kernel GDT/fail-safe IDT kurar, son UEFI bellek haritasından sınırlı fiziksel frame allocator oluşturur.
6. Masaüstü döngüsü GOP framebuffer'a çizer ve i8042/PS/2 olaylarını polling ile işler.

## Bellek sınırları

Fiziksel frame allocator 4 KiB conventional memory adresleri döndürür. Henüz page-table kurmaz, sanal adres alanı oluşturmaz veya heap sunmaz. Masaüstü, font/imleç atlasları, bildirimler ve RAMFS sabit kapasiteli statik bellek kullanır. Font rasterizasyonu ve CUR çözümleme UEFI Boot Services açıkken tamamlanır; sonrasında framebuffer yalnızca önbellekleri okur.

## Masaüstü ve depolama (MVP 0.3.4)

- Grafik: GOP RGB/BGR framebuffer, 4×4 örneklemeli kenar yumuşatılmış yuvarlak köşeler, alfa harmanlamalı özgün CUR pikselleri, Inter glifleri ve DejaVu Sans Mono terminal atlası. `kernel/src/theme.rs` ortak 3.1 grafit/mavi tema token'larını tanımlar.
- Masaüstü: 3.1 prosedürel wallpaper, ekrana göre ölçülen kompakt merkez dock (YVANO başlatıcı + dört uygulama) ve arama menüsü. Sol masaüstü uygulama kısayolu yoktur. Soldaki traffic-light pencere düğmeleri gerçek kapat/küçült/büyüt-geri yükle işlemlerini çağırır; hit-test ve dirty-region redraw korunur.
- Arama: sabit boyutlu UTF-8 sorgu tamponu; yerleşik Files, System Info, Settings ve Terminal uygulamalarını bulur. Enter eşleşen ilk uygulamayı açar; boş eşleşme durumu gösterilir. RAMFS dosya araması yapılmaz.
- Saat: CMOS RTC polling; QEMU betikleri `base=localtime` kullanır.
- Girdi: i8042 PS/2 polling ve Türkçe Q karakter eşlemesi; USB HID/I2C HID yoktur.
- Bildirimler: sabit kapasiteli kernel bildirim merkezi.
- Dosyalar: 32 girişli RAMFS; klasör/dosya CRUD, kopyalama, silme ve önizleme vardır ancak kalıcı değildir.
- Sistem tepsisi: CMOS RTC saati ve bildirim merkezi vardır; Wi-Fi/ses/pil sürücüsü olmadığı için bu göstergeler gösterilmez.
- Terminal: sabit kapasiteli gerçek RAMFS işlemleri için yerleşik komutlar sağlar; genel süreç çalıştırma/shell değildir. Settings salt okunur durum görünümüdür.
- Kesme altyapısı: fail-safe IDT vardır, maskable IRQ'lar kapalıdır; timer, APIC ve scheduler yoktur.

## Açık kalan çekirdek işleri

Sanal bellek, heap, exception handling, APIC/IRQ, PCI keşfi, xHCI/USB HID, block-device sürücüsü, GPT/MBR ve kalıcı FAT32 dosya sistemi uygulanmamıştır. Kernel hâlâ UEFI PE/COFF imajıdır; ELF yükleme ayrı kilometre taşıdır.

## Test kapsamı

CI; rustfmt, Clippy, UEFI derleme, Windows PowerShell derlemesi, 512/1024 MB QEMU + OVMF açılışı, 1280×720 görüntü ve QMP üzerinden emüle PS/2 etkileşimlerini (menü kapatma, RAMFS işlemleri ve MVP 0.3.4 arama senaryosu dahil) sınar. Testler gerçek donanım veya kalıcı disk desteğini kanıtlamaz.
