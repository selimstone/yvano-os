# YVANO OS Güncelleme Sistemi — MVP 0.3.2

## Durum özeti

MVP 0.3.2, YVANO UEFI medyaları için sürüm paketleme, provenance doğrulama ve Windows ana makinesinden USB güncelleme temelini ekler. Bu bir işletim sistemi içi otomatik güncelleme istemcisi değildir.

Mevcut kernel; UEFI Boot Services'ten çıktıktan sonra GOP framebuffer ve PS/2 polling masaüstü döngüsünde çalışır. Mevcut kodda TCP/IP veya Wi-Fi ağı, HTTP/TLS istemcisi, USB Mass Storage, block-device arabirimi, GPT/MBR keşfi, FAT32 dosya sistemi veya kalıcı kullanıcı alanı yoktur. RAMFS verileri yeniden başlatmada kaybolur. Ayarlar uygulaması bilgi amaçlıdır. Bu nedenle kernel kendi içinden GitHub'a bağlanamaz, paketi indiremez veya önyükleme dosyalarını güvenli biçimde değiştiremez.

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


## Kernel-side implementation progress

The kernel now links the no_std yvano-platform-core crate. It contains algorithm boundaries for block I/O, GPT/FAT32 metadata, Ethernet/IPv4/UDP/TCP packet parsing, release-version compatibility and update transaction state transitions. CI runs its unit tests on the host and the UEFI kernel runs a startup self-check.

This does not yet provide physical storage or network I/O. A block-device implementation, partition-backed FAT32 file operations, a NIC driver, DHCP/DNS, a TCP state machine and TLS/authenticated HTTP transport are still required before Settings can download or stage an update. The current boot path exits UEFI Boot Services before the desktop, so firmware file/network protocols cannot be called from the desktop loop.

## Network and storage transport progress

The kernel branch now includes an x86 legacy ATA PIO LBA28 driver implementing the shared block-device trait, plus an e1000 polling driver for the QEMU Intel 82540EM model. The network core contains DHCPv4, ARP, DNS A-query parsing and UDP frame construction. The kernel attempts to obtain a DHCP lease, resolve the MAC address of its DNS server and resolve api.github.com.

The update client is not yet able to download a release: TCP connection management, TLS certificate validation, GitHub API/asset HTTP, and artifact-attestation verification in the OS remain to be implemented. Likewise, ATA PIO is not an AHCI/NVMe driver; writable FAT32 staging is still outstanding. These limitations must remain visible in Settings and the release documentation.
