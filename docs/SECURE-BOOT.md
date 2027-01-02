# Secure Boot — uygulama ve doğrulama durumu

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## Güven zinciri

MVP 0.3.0 Secure Boot medyası şu yapıyı kullanır:

1. `EFI/BOOT/BOOTX64.EFI`: Fedora shim 16.1-7 paketi içindeki Microsoft tarafından imzalanmış x86-64 shim.
2. `EFI/BOOT/mmx64.efi`: shim'in Fedora Secure Boot CA ile imzalı MokManager uygulaması.
3. `EFI/BOOT/grubx64.efi`: YVANO'nun Rust UEFI bootloader'ı. Shim'in beklediği ikinci aşama dosya adı bu şekilde kullanılır; dosya GRUB değildir.
4. `EFI/BOOT/YVANO.EFI`: YVANO Rust UEFI kernel imajı.

YVANO bootloader ve kernel içine SBAT metadata linker aşamasında gömülür. Her iki YVANO PE/COFF imajı kullanıcı bilgisayarında oluşturulan yerel MOK sertifikasıyla imzalanır. Bootloader shim üzerinden kernel'i UEFI `LoadImage` / `StartImage` çağrılarıyla yükler.

## CI doğrulaması

GitHub Actions şu testleri uygular:

- Fedora shim RPM sürümünü ve SHA-256 özetini sabitler.
- Shim imzasının Microsoft UEFI CA zincirini, MokManager imzasının Fedora Secure Boot CA zincirini kontrol eder.
- İndirilebilir şablonda YVANO imajlarını imzasız bırakır; CI için ayrı bir kopya oluşturur.
- CI'ya özel geçici MOK sertifikasıyla test kopyasındaki bootloader ve kernel'i imzalar.
- MOK sertifikasını yalnızca izole OVMF sanal makinesinin MOK listesine ekler; Secure Boot açıkken QEMU üzerinden shim → YVANO bootloader → YVANO kernel açılışını doğrular.
- Normal OVMF açılışını, 512 MB/1024 MB RAM senaryolarını ve sanal PS/2 masaüstü etkileşim testlerini çalıştırır.

CI özel anahtarı veya imzalı CI test dosyaları kullanıcıya sunulan şablona, depoya veya fiziksel makineye kopyalanmaz.

## Windows hazırlama betiği

`scripts/prepare-secure-boot.ps1`:

- Secure Boot'un açık olduğunu doğrular.
- UEFI `db` içindeki Microsoft CA sertifikasını ve shim imzasını salt okunur kontrol eder.
- MokManager'ın Fedora Secure Boot CA imzasını kontrol eder.
- `-PreflightOnly` ile USB'ye, sertifikalara veya firmware değişkenlerine dokunmadan ön kontrol yapar.
- Tam modda yerel MOK oluşturur/kullanır, PFX özel anahtar yedeği alır, bootloader ve kernel'i imzalar ve yalnızca doğrulanmış USB bölümünü biçimlendirir.

Betik doğrudan UEFI firmware değişkenlerine yazmaz. MOK kaydı ilk başlatmada MokManager kullanıcı arayüzünden elle onaylanır. Bu onay shim'in MOK listesini NVRAM'de günceller; PK/KEK/db/dbx platform anahtarlarını veya Secure Boot ayarını değiştirmez.

## Fiziksel cihaz güvenlik sınırları

- Secure Boot kapatılmaz.
- PK, KEK, db veya dbx değiştirilmez.
- Windows Boot Manager, dahili EFI System Partition veya Windows sistem diski değiştirilmez.
- Kalıcı Boot Order değiştirilmez; yalnızca tek seferlik USB başlatma kullanılır.
- USB biçimlendirme yalnızca betiğin USB olarak doğruladığı sürücü harfine uygulanır.
- Özel MOK anahtarı parola korumalı PFX olarak yerel kullanıcı profilinde kalır; USB'ye veya Git deposuna konmaz.

## Fiziksel test durumu

Acer Aspire A315-56 üzerinde firmware'in SanDisk USB'yi `USB HDD: SanDisk` olarak gördüğü ve UEFI/Secure Boot durumları doğrulanmıştır. Henüz fiziksel YVANO kernel açılışı gerçekleştirilmemiştir. QEMU testleri fiziksel USB HID veya dizüstü klavye/touchpad desteğini kanıtlamaz; mevcut YVANO girdisi PS/2 polling'dir.


## MVP 0.3.2 güncelleme davranışı

Secure Boot USB güncelleyicisi Windows ana makinesinde çalışır. Güncellemeden önce hedef USB'deki shim (BOOTX64.EFI), MokManager (mmx64.efi), YVANO bootloader (grubx64.efi), kernel (YVANO.EFI) ve MOK public certificate dosyalarının varlığını kontrol eder. Shim'in Microsoft UEFI CA imzasını, MokManager'ın Fedora Secure Boot CA imzasını ve YVANO EFI imajlarının USB'deki MOK sertifikasıyla eşleşen imzasını doğrular.

Release paketi host üzerinde attestation ve SHA-256 kontrollerinden geçtikten sonra yeni YVANO bootloader ve kernel, aynı USB'yi hazırlayan Windows kullanıcısının yerel MOK özel anahtarıyla imzalanır. Yalnızca grubx64.efi ve YVANO.EFI değiştirilir. BOOTX64.EFI shim, mmx64.efi MokManager ve YVANO-MOK.cer korunur.

Yeni EFI dosyaları kopyalanmadan önce eski dosyalar USB'deki YVANO-UPDATE-BACKUPS klasörüne yedeklenir. Bu yedek, A/B boot slot veya güç kesintisine karşı atomik geri alma değildir. MOK özel anahtarı bulunamıyorsa, imza doğrulaması başarısızsa veya attestation geçersizse USB yazma aşamasına geçilmez.
