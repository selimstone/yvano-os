# Secure Boot — MVP 0.3.1 doğrulama notu

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

## Kesin kullanım sınırı

**Bu belge fiziksel bilgisayarda Secure Boot kurulumu veya MOK kaydı yapmak için değildir. MVP 0.3.1 testleri yalnızca GitHub Actions içindeki izole QEMU/OVMF konuğunda yapılır.** Kullanıcı bilgisayarının firmware değişkenleri, Secure Boot anahtarları, TPM, BitLocker veya Windows önyükleme bölümleri değiştirilmez.

MVP 0.3.1 kapsamında:
- Secure Boot kapatılmaz.
- PK, KEK, db, dbx veya MOK/NVRAM kayıtları değiştirilmez.
- MokManager üzerinden anahtar kaydı yapılmaz.
- YVANO EFI dosyaları fiziksel bilgisayarda çalıştırılmaz.
- `scripts/prepare-secure-boot.ps1` fiziksel USB hazırlamak için kullanılmaz.

## İzole CI güven zinciri

GitHub Actions, kendi kendine yeten ve geçici OVMF değişken dosyası kullanan bir konukta şu zinciri doğrular:

1. `EFI/BOOT/BOOTX64.EFI`: Fedora shim 16.1-7 paketinden Microsoft tarafından imzalanmış x86-64 shim.
2. `EFI/BOOT/mmx64.efi`: Fedora Secure Boot CA ile imzalı MokManager.
3. `EFI/BOOT/grubx64.efi`: Shim'in ikinci aşama dosya adı altında kullanılan YVANO UEFI bootloader'ı.
4. `EFI/BOOT/YVANO.EFI`: YVANO Rust UEFI kernel imajı.

YVANO bootloader ve kernel içine SBAT metadata linker aşamasında gömülür. CI'ya özel geçici MOK sertifikası yalnızca test konuğunun MOK listesine eklenir; imzalı test dosyaları ve özel anahtar ana makineye aktarılmaz.

## Test kapsamı

CI şunları doğrular:
- Shim ve MokManager imza zincirleri.
- Her iki YVANO PE/COFF imajının izole test anahtarıyla imzalanması.
- Secure Boot açık OVMF üzerinden shim → bootloader → kernel açılışı.
- Standart OVMF açılışı, farklı bellek ve ekran yapılandırmaları.
- QEMU masaüstü etkileşimleri.

Bu testler fiziksel bilgisayarın GPU, Wi-Fi, klavye/touchpad, ACPI veya firmware davranışını doğrulamaz. Fiziksel test ancak ayrı güvenlik incelemesi ve açıkça onaylanmış bir planla başka bir sürüm kapsamında ele alınabilir.
