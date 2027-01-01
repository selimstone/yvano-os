# Secure Boot — durum, risk ve geliştirme planı

## Mevcut durum

MVP 0.3.0, x86-64 UEFI PE/COFF biçiminde iki EFI imajı üretir:

- `EFI/BOOT/BOOTX64.EFI`: YVANO bootloader
- `EFI/BOOT/YVANO.EFI`: YVANO kernel

Bu iki dosya mevcut CI artefaktında imzalanmamıştır. Windows üzerinde `Get-AuthenticodeSignature` her ikisi için de `NotSigned` bildirmiştir. Bu komutun çıktısı tek başına firmware davranışını kanıtlamaz; ancak imzasız EFI imajları Secure Boot güven zincirini karşılamaz ve firmware/UEFI `LoadImage` doğrulaması tarafından reddedilebilir.

Bootloader kernel'i UEFI `LoadImage` / `StartImage` ile başlattığından yalnızca ilk dosyanın değil, kernel EFI imajının da Secure Boot tarafından güvenilir bulunması gerekir.

## Fiziksel cihazda güvenlik politikası

- Secure Boot kapatılmayacak.
- PK, KEK, db veya dbx firmware anahtarları değiştirilmeyecek.
- Windows Boot Manager, dahili EFI System Partition veya Windows sistem diski değiştirilmeyecek.
- Secure Boot uyumlu zincir sanal ortamda doğrulanmadan fiziksel cihazda YVANO başlatılmayacak.
- USB belleğin firmware listesinde görünmesi, EFI imajının güvenilir veya çalışabilir olduğu anlamına gelmez.

## Gerekli mühendislik işi

1. Güvenilir bir ilk aşama seçmek: UEFI firmware'in mevcut güven veritabanında zaten güvenilen, uygun şekilde imzalanmış bir ara yükleyici (ör. uygun bir dağıtımın Microsoft tarafından imzalanmış shim'i) değerlendirilmelidir. İndirilen ikili dosyanın kaynağı, sürümü, imza zinciri ve iptal/SBAT durumu doğrulanmalıdır.
2. YVANO için ikinci aşama imza anahtarı ve imza akışı tasarlamak. Özel anahtar CI sırlarında veya geliştirici makinesinde güvenli tutulmalı; depoya ya da USB'ye konulmamalıdır.
3. Shim/MOK veya eşdeğer desteklenen güven zinciri üzerinden YVANO bootloader imzasını doğrulatmak. Kernel de UEFI `LoadImage` doğrulamasından geçeceği için ayrıca imzalanmalı ve zincir içinde güvenilir olmalıdır.
4. Secure Boot açık OVMF/QEMU test ortamı kurmak. Hem ilk aşama hem YVANO bootloader hem kernel doğrulaması ve beklenen reddetme durumları otomatik test edilmelidir.
5. İmzalı medya artefaktı ve imza doğrulama raporu üretmek. İmza anahtarı olmadan CI'nın "Secure Boot destekli" artefakt yayımladığı iddia edilmemelidir.

## Önemli sınırlama

Kendi kendine imzalanmış bir sertifika üretip EFI dosyalarına imza eklemek tek başına yeterli değildir. Firmware veya güvenilir ara yükleyicinin bu sertifikaya güvenmesi gerekir. Firmware anahtar deposuna elle anahtar eklemek bu proje için güvenli varsayılan değildir; kullanıcı cihazında böyle bir işlem yapılması istenmemektedir.

## Şu anki doğrulama

- UEFI USB medya dosyaları üretildi ve USB üzerinde dosya varlığı kontrol edildi.
- Acer Aspire A315-56 firmware'i SanDisk USB belleği `USB HDD: SanDisk` olarak listeledi.
- Fiziksel YVANO kernel açılışı gerçekleştirilmedi.
- Secure Boot uyumlu zincir henüz uygulanmadı veya doğrulanmadı.
