# YVANO OS Güncelleme Sistemi — MVP 0.3.2

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## Durum özeti

MVP 0.3.2'de Windows host-side USB güncelleyici, release paket/manifest/payload doğrulaması, GitHub Actions attestation üretim workflow'u, MOK imzalama, yedekleme ve geri yükleme araçları vardır.

Kernel tarafında QEMU ile doğrulanmış sınırlı ağ ve depolama katmanları eklendi: Intel 82540EM e1000 BAR0 MMIO RX/TX, DHCPv4, ARP, DNS A çözümleme, primary IDE LBA28 ATA PIO BlockDevice ve FAT32 512-byte root 8.3 file read/create. UEFI bootloader ayrıca CRC kontrollü NVRAM A/B boot-control kaydından slot seçebilir; kernel masaüstü sağlıklı açıldıktan sonra pending slotu onaylar.

Bunlar tam OS-native updater değildir. Settings içinden çalışan TLS/HTTPS istemcisi, sertifika/hostname doğrulama, GitHub Release/asset indirme, işletim sistemi içinde artifact attestation doğrulaması, Slot B için payload staging ve Settings UI entegrasyonu henüz yoktur. FAT32 yazma da sınırlıdır; journal/power-loss atomicity ve reboot persistence testi yoktur. Fiziksel USB ve gerçek laptop NIC/storage doğrulaması ayrıca yapılmalıdır.

## MVP 0.3.2'de çalışan tasarım

1. Cargo workspace sürümü, sürüm kaynaklarından biridir.
2. scripts/build.ps1 UEFI bootloader ve kernel imajlarını derler ve EFI/BOOT/YVANO.VERSION dosyasını üretir.
3. scripts/New-UpdatePackage.ps1 bu imajları ve sürüm işaretçisini ZIP paketine alır; paket ve her payload dosyası için boyut ve SHA-256 kaydı içeren manifest üretir.
4. update/manifest.schema.json manifest sözleşmesini tanımlar.
5. .github/workflows/release.yml, kararlı bir vMAJOR.MINOR.PATCH etiketi main üzerinde bulunan commit'i işaret ediyorsa paketi üretir, GitHub artifact attestation oluşturur ve Release asset'lerini yayımlar.
6. Windows ana makinesinde scripts/Update-Usb.ps1 GitHub Release manifest ve ZIP dosyalarının attestation'ını, boyutlarını ve hash'lerini doğrular.
7. Standart UEFI medyasında bootloader ve kernel güncellenir. Secure Boot medyasında shim (BOOTX64.EFI) ve MokManager (mmx64.efi) korunur; yalnızca YVANO ikinci aşama bootloader'ı (grubx64.efi) ve kernel, ilgili USB'deki açık MOK sertifikasının özel anahtarıyla yeniden imzalanır.
8. Önceki EFI dosyaları USB üzerindeki YVANO-UPDATE-BACKUPS klasörüne alınır; işlem hatasında script bunları geri kopyalamayı dener.

## Güven sınırları

- Paket SHA-256 kontrolü aktarımın ve dosya içeriğinin beklenen değerle eşleşmesini sağlar; tek başına yayıncı kimliğini kanıtlamaz.
- GitHub artifact attestation doğrulaması, dosyanın belirtilen repository ve release workflow bağlamında üretildiğini doğrulamak için kullanılır.
- Secure Boot MOK imzası, firmware shim zincirinin YVANO EFI imajını kabul etmesi içindir; GitHub provenance kontrolünün yerine geçmez.
- Shim, MokManager, firmware PK/KEK/db/dbx, Windows Boot Manager ve dahili EFI System Partition değiştirilmez.
- USB bölümü yeniden biçimlendirilmez.
- Mevcut güncelleyici A/B bölümleme veya elektrik kesintisine dayanıklı atomik güncelleme sağlamaz. Dosya yedekleri manuel kurtarma içindir; güç kesintisi veya USB çıkarılması sırasında bozulmayı kesin olarak önlemez.

## Kullanım

Önce GitHub CLI oturumunu açın ve Windows PowerShell'i yönetici olarak başlatın. USB sürücü harfini Windows Disk Yönetimi veya Get-Partition ile doğrulayın.

YVANO.VERSION bulunan medyada mevcut sürüm otomatik tespit edilir:

    .\scripts\Update-Usb.ps1 -DriveLetter E -WhatIf

İşlemi uygulamak için -WhatIf kaldırılır. İlk 0.3.0 medyalarında YVANO.VERSION bulunmuyorsa sürümü açıkça belirtin:

    .\scripts\Update-Usb.ps1 -DriveLetter E -CurrentVersion 0.3.0 -WhatIf

Sonra aynı komutu -WhatIf olmadan yeniden çalıştırın. Betik ayrıca gerçek işlemden önce tam onay metni ister. TargetVersion parametresi belirli bir kararlı GitHub Release seçmek içindir.

Güvenli Secure Boot medyası güncellemesi için o USB'yi ilk hazırlayan Windows hesabındaki yerel MOK sertifikasının özel anahtarı mevcut ve geçerli olmalıdır. Yalnızca USB'deki açık sertifika yeterli değildir. Windows host updater firmware'in MOK enrollment listesini doğrulayamaz; hedef makinede public MOK daha önce enroll edilmiş olmalı veya bir sonraki açılışta MokManager üzerinden enroll edilmelidir.

## 0.3.2 kapsamı dışındaki gelecek işler

Ayarlar içinden güncelleme için en azından güvenilir ağ sürücüleri, TLS/HTTP istemcisi, kalıcı güncelleme staging alanı, yazılabilir block-device sürücüsü, bölüm keşfi ve güncellemeyi firmware boot zinciriyle koordine eden bir boot/update service gerekir. Daha güvenli bir ürün akışında A/B system slot veya journaled staging ve boot-success işaretçisiyle otomatik rollback tasarlanmalıdır. Bu bileşenler mevcut mimaride olmadığından MVP 0.3.2'de tamamlanmış gibi gösterilmez.


## USB geri yükleme

Her başarılı güncelleme, USB'nin önceki EFI dosyalarını ve bunların SHA-256 özetlerini `backup-manifest.json` içinde saklar. Yedek dosyalarını doğrulamak ve önceki sürümü geri yüklemek için Windows PowerShell'i yönetici olarak açın:

    .\scripts\Restore-Usb.ps1 -DriveLetter E -BackupDirectory "E:\YVANO-UPDATE-BACKUPS\from-0.3.0-to-0.3.2-20270102T000000Z" -WhatIf

Önizleme yedeği doğrular ve USB'ye yazmaz. Geri yüklemeyi uygulamak için `-WhatIf` kaldırılır ve istenen onay ifadesi girilir. Secure Boot yedeklerinde imzalar USB'deki MOK açık sertifikasıyla karşılaştırılır. Geri yükleme öncesinde mevcut USB dosyalarının ikinci bir güvenlik kopyası alınır.

Bu araç elle başlatılan kurtarmadır; UEFI bootloader seviyesinde otomatik geri alma veya elektrik kesintisine karşı atomik A/B güncelleme değildir. Güncelleme veya geri yükleme sırasında USB çıkarılmamalı ve bilgisayar kapatılmamalıdır.

## Release manifest alanları

Manifest, Settings entegrasyonu için makine tarafından okunabilir sürüm bilgisi taşır:
- `critical`: güncellemenin kritik olarak işaretlenip işaretlenmediği (boolean).
- `compatibility`: minimum desteklenen sürüm, mimari, UEFI firmware, boot protocol sürümü ve güncelleme hedefi.
- `changelog.features`, `changelog.fixes`, `changelog.security`: ayrı kategorilerde sürüm notları.

Bu alanlar kullanıcı arayüzünde gösterilebilir; ancak `critical` alanı imza/attestation doğrulamasını veya açık işlem onayını atlatmaz.


## CI doğrulama kapsamı

Windows Update Tooling workflow'u:
- UEFI bootloader ve kernel derlemesini yapar.
- PowerShell script'lerinin sözdizimini doğrular.
- 0.3.2 ZIP paketini üretip manifest, dosya boyutları ve SHA-256 değerlerini karşılaştırır.
- Sanal FAT32 USB üzerinde güncelleme, ikinci dosya yazımı sırasında zorlanmış hata ve otomatik geri dönüş, yedek bozulma kontrolü, eski sürüme manuel geri yükleme, güvenlik kopyasından tekrar ileri sürüme dönme ve `YVANO.VERSION` bulunmayan eski medya senaryosunu test eder.

Sanal USB testi, gerçek bir USB kontrolcüsü veya firmware üzerinde çalışmaz. GitHub CLI ve attestation doğrulama komutları testte taklit edilir; bu CI adımı gerçek bir GitHub Release'in imzasını doğruladığı anlamına gelmez. Fiziksel USB ve gerçek Release attestation testleri ayrıca yapılmalıdır.


## Kernel transport and storage implementation

The kernel links a no_std yvano-platform-core crate. Its 41 host tests cover block I/O bounds, GPT/MBR/FAT32 metadata, FAT32 root-file creation/readback, Ethernet/IPv4/UDP/TCP parsing, DHCP/ARP/DNS, SHA-256, manifest validation and A/B boot-control policy.

Under QEMU/OVMF, CI verifies:
- PCI discovery sees the emulated 82540EM network controller.
- ATA PIO reads sector 0 from a disposable IDE disk.
- e1000 BAR0 MMIO initializes, transmits/receives frames and obtains a DHCP lease.
- ARP resolves the DHCP-provided DNS server and DNS resolves api.github.com.
- Normal UEFI boot, 1024 MB boot, Secure Boot shim boot and PS/2 desktop QMP interaction all pass.

FAT32 read/write is intentionally limited to 512-byte sectors and root-directory 8.3 file operations. It updates both FAT copies and commits a root entry after data writes, but has no journal or power-loss-atomic transaction. It has not been tested for reboot persistence on a QEMU disk.

The ATA driver is legacy primary IDE LBA28 only, not AHCI/NVMe. The e1000 driver is validated against QEMU Intel 82540EM only, not the physical laptop network adapter. No xHCI/USB Mass Storage or Wi-Fi driver is included.

## Remaining work for Settings-driven OS updates

The kernel is not yet able to safely download and apply an OS release from Settings. Required work still includes TCP retransmission/congestion/connection hardening, TLS 1.2/1.3 with certificate and hostname validation, HTTP response handling for GitHub API and release assets, in-OS verification of GitHub artifact attestations, staging the verified payload into the inactive EFI slot, setting the pending A/B boot record, and exposing progress/errors/confirmation in Settings.

The bootloader and kernel already understand the persistent A/B boot-control record and boot-health confirmation, but no Settings update service currently writes the inactive slot or creates a pending update. Host-side USB updater remains the currently usable update path; physical USB and real Release attestation require separate tests.
