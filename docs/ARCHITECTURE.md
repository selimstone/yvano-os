# YVANO OS Mimarisi

## Açılış zinciri

1. UEFI firmware, `EFI/BOOT/BOOTX64.EFI` dosyasını başlatır.
2. Rust UEFI bootloader, aynı EFI medyadaki `EFI/BOOT/YVANO.EFI` kernel imajını okur ve UEFI image services üzerinden başlatır.
3. Kernel GOP framebuffer modunu ve adresini alır; Inter Variable TTF dosyasını `fontdue` ile parse edip ASCII ve Türkçe glif önbelleğini Boot Services kapanmadan hazırlar.
4. Kernel CMOS RTC ilk örneğini okur ve `ExitBootServices` çağırır.
5. Kernel GDT/fail-safe IDT kurar, son UEFI bellek haritasından sınırlı fiziksel frame allocator oluşturur.
6. Masaüstü döngüsü GOP framebuffer'a çizer ve i8042/PS/2 olaylarını polling ile işler.

## Bellek sınırları

Fiziksel frame allocator 4 KiB conventional memory adresleri döndürür. Henüz page-table kurmaz, sanal adres alanı oluşturmaz veya heap sunmaz. Masaüstü, font atlası, bildirimler ve RAMFS sabit kapasiteli statik bellek kullanır. Inter font rasterizasyonu UEFI Boot Services açıkken tamamlanır; sonrasında framebuffer yalnızca hazır coverage atlasını okur.

## Masaüstü ve depolama

- Grafik: GOP RGB/BGR framebuffer, yuvarlatılmış dikdörtgenler ve alpha-blended Inter glyph çizimi.
- Saat: CMOS RTC polling; QEMU betikleri `base=localtime` kullanır.
- Girdi: i8042 PS/2 polling ve Türkçe Q karakter eşlemesi; USB HID/I2C HID yoktur.
- Bildirimler: sabit kapasiteli kernel bildirim merkezi.
- Dosyalar: 32 girişli RAMFS; klasör/dosya CRUD, kopyalama, silme ve önizleme vardır ancak kalıcı değildir.
- Sistem tepsisi: Wi-Fi/ses/pil ikonları görseldir; gerçek sürücü/telemetri yoktur.
- Kesme altyapısı: fail-safe IDT vardır, maskable IRQ'lar kapalıdır; timer, APIC ve scheduler yoktur.

## Açık kalan çekirdek işleri

Sanal bellek, heap, exception handling, APIC/IRQ, PCI keşfi, xHCI/USB HID, block-device sürücüsü, GPT/MBR ve kalıcı FAT32 dosya sistemi uygulanmamıştır. Kernel hâlâ UEFI PE/COFF imajıdır; ELF yükleme ayrı kilometre taşıdır.

## Test kapsamı

CI; rustfmt, Clippy, UEFI derleme, Windows PowerShell derlemesi, 512/1024 MB QEMU + OVMF açılışı, 1280×720 görüntü ve QMP üzerinden emüle PS/2 etkileşimlerini sınar. Testler gerçek Acer donanımı veya kalıcı disk desteğini kanıtlamaz.


## MVP 0.3.2 güncelleme dağıtım mimarisi

Güncelleme kodu bu aşamada kernel içinde çalışmaz. Windows host tarafındaki PowerShell araçları UEFI çıktılarından paket oluşturur, manifest ve hash üretir, GitHub Release workflow'u ile artifact attestation'a bağlar. USB updater, hedef FAT32 YVANO medyasını doğruladıktan sonra EFI dosyalarını kontrollü biçimde değiştirir.

Bu tasarım mevcut boot zincirini korur: normal UEFI medyasında BOOTX64.EFI YVANO bootloader'dır; Secure Boot medyasında BOOTX64.EFI Microsoft imzalı shim, grubx64.efi ise MOK imzalı YVANO bootloader'dır. Updater iki düzeni ayırt eder ve Secure Boot medyasında shim/MokManager dosyalarını güncellemez.

Kernel içinden Güncellemeler UI'sı henüz mümkün değildir. Ağ yığını, TLS istemcisi, USB block-device, kalıcı dosya sistemi, bölüm keşfi ve güvenilir boot/update servisi gelecekteki bağımsız mimari kilometre taşlarıdır. A/B sistem slotu veya atomik rollback mevcut sistemin özelliği değildir.

## Platform-core groundwork added in MVP 0.3.2

The kernel now links a hardware-independent no_std crate that is also tested on the host:
- A bounded block-device contract rejects mismatched buffers and out-of-range I/O before a driver is called.
- GPT header and entry parsing validates bounds and CRC-32; FAT32 BPB parsing rejects FAT12/16, malformed and undersized volumes.
- Ethernet II, unfragmented IPv4, UDP and TCP header decoders validate frame boundaries and supported checksums.
- Update policy parses strict MAJOR.MINOR.PATCH versions, checks architecture/boot-protocol compatibility and enforces a boot-health-aware transaction state machine.

These are tested core algorithms, not hardware drivers. No PCI, SATA/NVMe, xHCI/USB-storage NIC driver, DHCP client, TCP connection engine, TLS implementation or GitHub HTTP client is claimed by this change. The firmware currently exits UEFI Boot Services before entering the desktop, so UEFI file/network protocols are not available to the running kernel.
