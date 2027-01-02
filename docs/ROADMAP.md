# YVANO OS Roadmap

> **Kapsam:** Bu belge main dalındaki MVP 0.3.4 uygulamasını ve QEMU/CI doğrulama sınırlarını anlatır.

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

- [x] PCI Configuration Mechanism #1 ile bounded aygıt keşfi
- [ ] PIC/APIC ve gerçek IRQ handler'ları
- [ ] Timer/scheduler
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

## M6 — Kalıcı depolama temeli

- [x] Bounds-checked block-device arayüzü
- [x] GPT header/entry CRC ve sınır doğrulama algoritmaları
- [x] MBR primary partition parser
- [x] FAT32 BPB/cluster-chain doğrulama
- [x] Primary IDE compatibility channel için LBA28 ATA PIO BlockDevice sürücüsü
- [x] QEMU ayrı 64 MB IDE diskinde sector-0 okuma testi
- [x] FAT32 512-byte sector, root 8.3 file read/create ve FAT kopyası güncelleme
- [ ] QEMU ayrı diskinde reboot sonrası yazılan dosyayı tekrar okuma
- [ ] Alt dizinler, uzun dosya adları, rename/delete ve journal/power-loss recovery
- [ ] Kalıcı dosya sistemine bağlı File Manager

Sınır: FAT32 yazma yalnızca root dizin 8.3 dosya oluşturma ile sınırlıdır. Journal, güç kesintisine dayanıklı atomiklik ve reboot persistence doğrulaması henüz yoktur. ATA sürücüsü yalnızca legacy primary IDE LBA28 içindir; AHCI/NVMe ve USB Mass Storage değildir.

## M7 — Ağ ve donanım entegrasyonu

- [x] PCI sınıf kodu keşfi
- [x] QEMU Intel 82540EM e1000 için BAR0 MMIO, DMA descriptor RX/TX polling
- [x] DHCPv4 Discover / Offer / Request / ACK
- [x] ARP IPv4 neighbour çözümleme
- [x] DNS A query ve compressed response parsing
- [x] QEMU user-network üzerinde api.github.com DNS çözümleme doğrulaması
- [ ] TCP retransmission/congestion/window yönetimi ve gerçek bağlantı sağlamlaştırma
- [ ] TLS 1.2/1.3, sertifika zinciri ve hostname doğrulama
- [ ] Fiziksel laptop NIC/Wi-Fi, AHCI/NVMe ve xHCI/USB Mass Storage sürücüleri
- [ ] Acer Nitro ANV15-52 üzerinde kontrollü fiziksel doğrulama

Sınır: QEMU e1000 testi, fiziksel Wi-Fi/NIC modelinin desteklendiğini göstermez. TCP state-machine algoritması host testlidir; GitHub HTTPS indirme istemcisi değildir.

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
- [x] Temel kernel block-device, ATA PIO ve QEMU e1000/DHCP/ARP/DNS yolları
- [x] UEFI NVRAM A/B boot-control kaydı, boot attempt rollback ve boot-success onayı
- [ ] USB Mass Storage, AHCI/NVMe ve Wi-Fi gibi fiziksel donanım sürücüleri
- [ ] TLS/HTTPS, GitHub Release indirme ve OS içi artifact attestation doğrulaması
- [ ] Kernel içi güncelleme servisi, Slot B payload staging ve Ayarlar UI'sı
- [ ] Journal/power-loss-safe atomik kurulum

M8'in tamamlanan maddeleri Windows host üzerinden paketleme ve USB medyası güncelleme kapsamındadır. Sanal USB CI testi gerçek disk donanımını, firmware uyumluluğunu veya fiziksel Secure Boot açılışını doğrulamaz. CI testinde GitHub Release/attestation çağrıları taklit edilir; gerçek Release attestation doğrulaması ancak imzalı bir Release yayımlandığında ayrıca sınanabilir. Kernel içi otomatik güncelleme veya fiziksel USB doğrulaması tamamlandı anlamına gelmez.

## M9 — Platform-core algoritmaları ve update güvenliği

- [x] Shared no_std platform-core crate kernel'e bağlandı
- [x] Block-device sınır doğrulama ve GPT/MBR/FAT32 metadata parser'ları
- [x] Ethernet/IPv4/UDP/TCP parser ve DHCP/ARP/DNS algoritmaları
- [x] SHA-256 FIPS known-answer tests
- [x] Manifest repo/channel/version/compatibility/asset URL/payload hash validation
- [x] A/B BootControlRecord CRC, attempts, rollback-selection ve boot-health confirmation primitives
- [x] Host platform-core testleri GitHub Actions'ta geçiyor (43 test)
- [ ] Manifest/payload doğrulamasını gerçek HTTPS ve GitHub artifact attestation doğrulamasına bağlama
- [ ] Güncelleme servisi ve Settings UI
- [ ] Inactive Slot B staging ve end-to-end install/boot/confirm/rollback

## M10 — PCI, ağ ve ATA QEMU doğrulaması

- [x] PCI Configuration Mechanism #1 enumeration
- [x] QEMU e1000 BAR0 MMIO ve DMA ring bring-up
- [x] Primary IDE LBA28 ATA PIO sector read
- [x] DHCPv4 lease, ARP DNS neighbour ve api.github.com A kaydı
- [x] QEMU normal OVMF + 1024 MB açılış ve Secure Boot shim açılış testleri
- [x] PS/2 desktop QMP interaction test
- [ ] Fiziksel NIC/storage/USB hardware validation

## M11 — OS içi güncelleme için kalan işler

- [x] Host-side Windows USB updater, paket doğrulama, yedek ve geri yükleme
- [x] UEFI NVRAM A/B boot control record ve boot-success/rollback primitives
- [x] FAT32 üzerinde sınırlı root 8.3 file create/read yolu
- [ ] Kernel içinde TLS/HTTPS, sertifika doğrulama ve GitHub Releases client
- [ ] Artifact attestation doğrulamasının OS içine taşınması
- [ ] Slot B için staging, bootloader manifest/slot seçimi ve Settings UI bağlantısı
- [ ] Journal/atomic install veya test edilmiş power-loss-safe update transaction
- [ ] Fiziksel USB standard UEFI ve Secure Boot update/restore

MVP 0.3.2 sonunda host-side updater kullanılabilir ve QEMU içindeki temel ağ/depolama yolları doğrulanmıştır. Ancak Settings'ten GitHub Release indirip inactive slot'a kuran tam OS-native updater henüz tamamlanmamıştır. Gerçek Release attestation ve fiziksel USB/donanım testleri ayrıca yapılmalıdır.


## M12 — Dock ve imleç redraw kararlılığı (MVP 0.3.4)

- [x] Fare imleci eski/yeni alanlarını sahne yeniden çizimiyle doğru sırada temizleme ve oluşturma
- [x] QEMU fare hareketi testinde ara konumlarda imleç görünürlüğünü kontrol etme
- [x] Dock hover invalidation'ını hedef değişimine bağlama; tam dock şeridinin tekrarlı redraw'ını önleme
- [x] Dock hover/çıkış ve durağan durum framebuffer görüntülerini karşılaştırma
- [x] 1280×720 ve 1024×768 QEMU test senaryolarını çalıştırma

Bu kilometre taşı emüle PS/2/QEMU framebuffer yolunu doğrular. Fiziksel monitör, USB HID, GPU compositor veya gerçek donanım ekran zamanlaması doğrulaması değildir.


## M13 — MVP 0.3.6 dosya iş akışı

- [x] RAMFS kapasitesini 48 girişe çıkarma
- [x] Dahili Çöp Kutusu ve özgün üst klasörü koruyan taşıma
- [x] Çöp Kutusu öğesini ad çakışması kontrolüyle geri yükleme
- [x] Çöp Kutusu'nu kalıcı boşaltma
- [x] Dosya Yöneticisi'nde Çöp Kutusu gezinmesi ve bağlam menüsü
- [x] RAMFS TXT dosyasını çok satırlı düzenleme/kaydetme (256 bayt sınırı)
- [x] Terminal'de çok kelimeli `write`, `trash`, `restore`, `empty-trash`
- [x] QEMU QMP entegrasyon kapsamını yeni dosya işlemleriyle genişletme
- [ ] Wi-Fi sürücüsü ve gerçek kablosuz ağ bağlantısı
- [ ] ACPI/EC pil ve şarj telemetrisi
- [ ] CPUID cihaz modeli ve scheduler/timer tabanlı CPU kullanım ölçümü
- [ ] Güvenilir RAM telemetrisini masaüstü göstergesine bağlama
- [ ] Kalıcı kullanıcı hesabı, parola ve profil deposu
- [ ] USB HID / dosya seçimi ve bilgisayardan profil resmi yükleme
- [ ] Kalıcı File Manager depolaması, uzun dosya adları ve genişletilmiş dosya sistemi

Bu kilometre taşında yalnızca [x] olarak işaretlenen dosya/terminal çalışmaları uygulanmıştır. Diğer maddeler sürücü veya kernel altyapısı gerektirir; görsel placeholder olarak işaretlenmemiştir.
