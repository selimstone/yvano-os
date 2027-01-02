# YVANO OS Mimarisi

> **Kapsam:** Güncel main, MVP 0.3.4 masaüstünü 0.1.0–0.3.2 çekirdek ve platform temeli üzerinde taşır. Bu belge, ilgili teknik alanın uygulama durumunu ve sınırlarını açıklar.

## Açılış zinciri

1. UEFI firmware, `EFI/BOOT/BOOTX64.EFI` dosyasını başlatır.
2. Rust UEFI bootloader UEFI NVRAM içindeki CRC kontrollü A/B boot-control kaydını okur; varsa pending slotu deneme sayısıyla seçer, aksi halde son onaylı slotu kullanır. Slot dosyası yoksa legacy `EFI/BOOT/YVANO.EFI` yoluna geri döner.
3. Bootloader kernel imajını UEFI image services üzerinden başlatır.
4. Kernel GOP framebuffer modunu ve adresini alır; Inter Variable, DejaVu Sans Mono atlaslarını ve W11 Cursor Light Free `.cur` varlıklarını Boot Services kapanmadan hazırlar.
5. Kernel CMOS RTC ilk örneğini okur ve `ExitBootServices` çağırır.
6. Kernel GDT/fail-safe IDT kurar, son UEFI bellek haritasından sınırlı fiziksel frame allocator oluşturur.
7. Masaüstü başlatılıp sağlıklı açılış noktası geçildiğinde kernel pending A/B yuvasını UEFI NVRAM'de onaylar.

## Bellek sınırları

Fiziksel frame allocator 4 KiB conventional memory adresleri döndürür. Henüz page-table kurmaz, sanal adres alanı oluşturmaz veya heap sunmaz. Masaüstü, font/imleç atlasları, bildirimler ve RAMFS sabit kapasiteli statik bellek kullanır. Font rasterizasyonu ve CUR çözümleme UEFI Boot Services açıkken tamamlanır; sonrasında framebuffer yalnızca önbellekleri okur.

## Masaüstü ve depolama (MVP 0.3.4)

- Grafik: GOP RGB/BGR framebuffer, 4×4 örneklemeli kenar yumuşatılmış yuvarlak köşeler, alfa harmanlamalı özgün CUR pikselleri, Inter glifleri ve DejaVu Sans Mono terminal atlası. `kernel/src/theme.rs` ortak 3.1 grafit/mavi tema token'larını tanımlar.
- Masaüstü: 3.1 prosedürel wallpaper, ekrana göre ölçülen kompakt merkez dock (YVANO başlatıcı + dört uygulama) ve arama menüsü. Sol masaüstü uygulama kısayolu yoktur. Soldaki traffic-light pencere düğmeleri gerçek kapat/küçült/büyüt-geri yükle işlemlerini çağırır; hit-test ve dirty-region redraw korunur.
- Redraw kararlılığı: fare imlecinin eski/yeni alanı sahneye doğru sırayla geri çizilir; dock ve menü hover hedefi değişmedikçe aynı kontrol alanı tekrar tekrar invalidation üretmez. QEMU QMP framebuffer senaryoları fare hareketi ve dock hover/çıkışını iki çözünürlükte denetler.
- Arama: sabit boyutlu UTF-8 sorgu tamponu; yerleşik Files, System Info, Settings ve Terminal uygulamalarını bulur. Enter eşleşen ilk uygulamayı açar; boş eşleşme durumu gösterilir. RAMFS dosya araması yapılmaz.
- Saat: CMOS RTC polling; QEMU betikleri `base=localtime` kullanır.
- Girdi: i8042 PS/2 polling ve Türkçe Q karakter eşlemesi; USB HID/I2C HID yoktur.
- PCI: Configuration Mechanism #1 ile bounded keşif; sınıf kodları envantere alınır.
- Ağ: QEMU Intel 82540EM için BAR0 MMIO e1000 sürücüsü; DHCPv4, ARP, DNS A-query ve UDP frame yolu QEMU user-network üzerinde çalışır. TCP stop-and-wait state machine host testlidir.
- Depolama: primary IDE LBA28 ATA PIO BlockDevice; QEMU diskinde sector-0 read. Platform-core içinde GPT/MBR parser ve FAT32 root 8.3 read/create sınırlı desteği vardır.
- Bildirimler: sabit kapasiteli kernel bildirim merkezi.
- Dosyalar: 32 girişli RAMFS; klasör/dosya CRUD, kopyalama, silme ve önizleme vardır ancak kalıcı değildir.
- Sistem tepsisi: CMOS RTC saati ve bildirim merkezi vardır; Wi-Fi/ses/pil sürücüsü olmadığı için bu göstergeler gösterilmez.
- Terminal: sabit kapasiteli gerçek RAMFS işlemleri için yerleşik komutlar sağlar; genel süreç çalıştırma/shell değildir. Settings salt okunur durum görünümüdür.
- Kesme altyapısı: fail-safe IDT vardır, maskable IRQ'lar kapalıdır; timer, APIC ve scheduler yoktur.

## Açık kalan çekirdek işleri

Sanal bellek/page table, heap, tam exception/diagnostics, APIC/IRQ, timer/scheduler, xHCI/USB HID, USB Mass Storage, AHCI/NVMe ve Wi-Fi/diğer fiziksel NIC sürücüleri yoktur. FAT32 root-file yazma sınırlıdır; subdirectory/LFN/journal/power-loss recovery ve reboot persistence doğrulanmamıştır. Kernel hâlâ UEFI PE/COFF imajıdır; ELF yükleme ayrı kilometre taşıdır.

## Test kapsamı

CI; rustfmt, Clippy, 43 platform-core host testi, UEFI derleme, Windows PowerShell/USB updater testleri, Secure Boot shim açılışı, normal OVMF ve 1024 MB QEMU açılışı, e1000/ATA/DHCP/ARP/DNS tanılamaları ve QMP üzerinden PS/2 etkileşimlerini sınar. Testler gerçek Acer donanımı, fiziksel USB veya disk reboot persistence desteğini kanıtlamaz.


## MVP 0.3.2 güncelleme dağıtım mimarisi

Güncelleme kodu bu aşamada kernel içinde çalışmaz. Windows host tarafındaki PowerShell araçları UEFI çıktılarından paket oluşturur, manifest ve hash üretir, GitHub Release workflow'u ile artifact attestation'a bağlar. USB updater, hedef FAT32 YVANO medyasını doğruladıktan sonra EFI dosyalarını kontrollü biçimde değiştirir.

Bu tasarım mevcut boot zincirini korur: normal UEFI medyasında BOOTX64.EFI YVANO bootloader'dır; Secure Boot medyasında BOOTX64.EFI Microsoft imzalı shim, grubx64.efi ise MOK imzalı YVANO bootloader'dır. Updater iki düzeni ayırt eder ve Secure Boot medyasında shim/MokManager dosyalarını güncellemez.

Kernel içinden tam Güncellemeler UI'sı henüz mümkün değildir. QEMU'da e1000 üzerinden DHCP/ARP/DNS, primary IDE ATA PIO ve sınırlı FAT32 root 8.3 file read/create yolları doğrulanmıştır; TCP state-machine host testlidir. TLS/HTTPS istemcisi, GitHub Release/asset indirme, OS içi artifact attestation doğrulaması ve Slot B payload staging yoktur. A/B NVRAM boot-control, slot seçimi, rollback attempt ve boot-success confirmation primitive'leri vardır; ancak bunları kullanan çalışan Settings update service veya power-loss-atomic installer henüz yoktur.

## MVP 0.3.2 platform ve update kapsamı

Kernel ve host testlerinde kullanılan no_std platform-core; bounded block I/O, GPT/MBR/FAT32 metadata, Ethernet/IPv4/UDP/TCP, DHCP/ARP/DNS, SHA-256, release manifest doğrulaması ve A/B boot-control algoritmalarını sağlar.

QEMU'da e1000 BAR0 MMIO, ATA PIO, DHCP lease, ARP/DNS çözümleme, normal UEFI ve Secure Boot açılışı doğrulanır. FAT32 sınırlı 8.3 root-file read/create sağlar; tam masaüstü dosya sistemi değildir.

Windows host-side USB updater Release paketi/manifest/payload doğrulama, MOK imzalama, backup ve restore sunar. UEFI bootloader NVRAM A/B kaydını kullanarak slot seçebilir ve boot-success onayıyla pending slotu terfi ettirebilir.

Buna rağmen Settings içinden çalışan tam OS-native updater henüz yoktur: TLS/HTTPS sertifika doğrulama, GitHub Release/asset indirme, OS içi artifact attestation doğrulama, Slot B'ye payload staging ve bu transaction'ı Settings UI'ya bağlama eksiktir. Host-side updater ve A/B boot primitives tek başına otomatik güncelleme anlamına gelmez.
