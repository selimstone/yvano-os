# YVANO OS Roadmap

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


## M8 — Güncelleme dağıtım temeli (MVP 0.3.2)

- [x] Cargo sürümünden üretilen EFI/BOOT/YVANO.VERSION işaretçisi
- [x] UEFI bootloader/kernel için ZIP paket ve SHA-256 manifest üretimi
- [x] Manifest şema belgesi
- [x] GitHub Release için main-ancestor ve sürüm doğrulama workflow'u
- [x] ZIP ve manifest için GitHub artifact attestation adımı
- [x] Windows host-side FAT32 YVANO USB güncelleyicisi
- [x] Secure Boot USB'sinde shim/MokManager koruması ve yerel MOK ile EFI yeniden imzalama
- [x] Paket/manifest/payload hash doğrulama test aracı ve CI workflow'u
- [x] Sanal FAT32 USB üzerinde otomatik güncelleme, kısmi yazma hatasında otomatik geri dönüş, bozuk yedek reddi ve iki yönlü manuel geri yükleme testi
- [x] GitHub Actions üzerinde update-tooling workflow'unun başarılı çalışması (Windows UEFI build + paket/manifest/hash + PowerShell + sanal USB testi)
- [ ] Ayrı USB'de standart UEFI güncelleme ve geri yükleme testi
- [ ] Ayrı USB'de Secure Boot güncelleme ve fiziksel boot testi
- [ ] Kernel ağ, USB Mass Storage, block-device ve kalıcı FAT32 desteği
- [ ] Kernel içi güncelleme servisi ve Ayarlar UI'sı
- [ ] Boot-success doğrulamalı A/B veya atomik rollback

M8'in tamamlanan maddeleri Windows host üzerinden paketleme ve USB medyası güncelleme kapsamındadır. Sanal USB CI testi gerçek disk donanımını, firmware uyumluluğunu veya fiziksel Secure Boot açılışını doğrulamaz. CI testinde GitHub Release/attestation çağrıları taklit edilir; gerçek Release attestation doğrulaması ancak imzalı bir Release yayımlandığında ayrıca sınanabilir. Kernel içi otomatik güncelleme veya fiziksel USB doğrulaması tamamlandı anlamına gelmez.

## M9 — Hardware-independent platform core (MVP 0.3.2)

- [x] Shared no_std platform-core crate linked by the kernel
- [x] Bounds-checked block-device I/O contract
- [x] GPT header/entry CRC and partition-boundary parser
- [x] FAT32 BPB geometry validation
- [x] Ethernet II, IPv4, UDP and TCP bounded packet decoders
- [x] Strict version policy and update transaction/boot-health state machine
- [ ] Host unit tests pass in GitHub Actions on the branch
- [ ] Physical block-device drivers and persistent FAT32 read/write
- [ ] NIC drivers, DHCP/DNS, TCP connection management and TLS
- [ ] Release client, authenticated download and kernel Settings integration

M9 supplies hardware-independent algorithms only. It does not make storage or networking available on a physical machine until matching drivers and service integration are implemented.

## M10 — PCI discovery and update verification primitives (MVP 0.3.2)

- [x] Allocation-free SHA-256 and lowercase digest encoding with FIPS known-answer tests
- [x] Manifest parser validates repository/channel/version/compatibility, exact HTTPS asset URL, package metadata and all three payload hashes
- [x] Manifest helpers compare actual package and payload byte lengths and SHA-256 digests
- [x] Read-only PCI Configuration Mechanism #1 enumeration and class-code inventory
- [x] QEMU CI attaches an emulated e1000 NIC and checks kernel discovery output
- [ ] Physical NIC drivers, DHCP/DNS, TCP connections and TLS
- [ ] PCI BAR/MMIO mapping and DMA-safe memory allocation
- [ ] USB/SATA/NVMe block-device drivers and persistent FAT32 read/write
- [ ] Bootloader/Settings update transaction connected to real network and persistent storage

The implemented SHA-256 proves byte equality against a trusted expected digest; it does not authenticate the publisher by itself. GitHub artifact attestation verification remains a separate required step in the release client.

## M11 — QEMU network and ATA device bring-up (MVP 0.3.2)

- [x] Primary IDE PIO LBA28 driver implementing the shared BlockDevice contract
- [x] Read-only sector-0 probe; startup never writes to an attached disk
- [x] e1000 polling RX/TX path on QEMU 82540EM
- [x] DHCPv4 Discover / Offer / Request / ACK packet path
- [x] ARP neighbour request/reply validation
- [x] DNS A query and compressed-answer parser for api.github.com
- [ ] QEMU CI passes the end-to-end ATA + e1000 + DHCP + ARP + DNS assertions
- [ ] Physical SATA/AHCI/NVMe, xHCI/USB mass storage, and Wi-Fi drivers
- [ ] TCP connection state machine, TLS verification and GitHub HTTPS transport
- [ ] Writable FAT32 directory/file operations and inactive-slot staging

M11 is an early x86-compatible QEMU bring-up path. It does not yet guarantee support for the user's laptop NIC or NVMe controller, and DNS resolution alone is not an authenticated HTTPS connection.
