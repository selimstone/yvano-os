# YVANO OS MVP 0.3.4 — kurulum ve USB denemesi

> **Kapsam:** Bu yönerge, main dalındaki MVP 0.3.4'ü ve yalnızca belgelenen UEFI/QEMU veya kontrollü USB akışını anlatır; günlük kullanım için kurulum veya fiziksel donanım desteği iddia etmez.

Windows 11 QEMU derleme ve masaüstü kullanım adımları için [Türkçe Windows rehberine](INSTALL-WINDOWS.md) bakın.

## QEMU ile geliştirme sürümünü çalıştırma

YVANO OS 0.3.4, UEFI çıkarılabilir medya olarak derlenir. Bu depo dahili diske kalıcı kurulum veya çift önyükleme aracı sağlamaz. İlk deneme için QEMU kullanın; fiziksel USB akışı aşağıdaki Secure Boot bölümündedir.

### Windows 11 x86-64

Gereksinimler: Git, Rust stable/rustup, `x86_64-unknown-uefi` Rust hedefi ve MSYS2 UCRT64 içindeki QEMU ile EDK II firmware dosyaları. `scripts/run-qemu.ps1` şu MSYS2 yollarını bekler: `C:\msys64\ucrt64\bin\qemu-system-x86_64.exe` ve `C:\msys64\ucrt64\share\qemu\edk2-x86_64-code.fd` / `edk2-i386-vars.fd`.

PowerShell'de:

```powershell
git clone --branch main --single-branch https://github.com/selimstone/yvano-os.git
cd yvano-os
rustup target add x86_64-unknown-uefi
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

İsteğe bağlı 1024 MiB sanal bellek:

```powershell
.\scripts\run-qemu.ps1 -MemoryMB 1024
```

Derleme başarılıysa `build\esp\EFI\BOOT\BOOTX64.EFI` ve `YVANO.EFI` oluşur. QEMU 512 MiB RAM, 1 vCPU ve 1280×720 GOP ekranı ile açılır; yalnızca bu derleme medyası sanal USB olarak bağlanır. Host diski bağlanmaz.

### Linux'ta derleme

Rust stable ve `x86_64-unknown-uefi` hedefi kurulu olmalıdır. Depo kökünden:

```sh
git clone --branch mvp/0.3.4 --single-branch https://github.com/selimstone/yvano-os.git
cd yvano-os
rustup target add x86_64-unknown-uefi
cargo build --locked --release --target x86_64-unknown-uefi -p yvano-bootloader -p yvano-kernel
mkdir -p build/esp/EFI/BOOT
cp target/x86_64-unknown-uefi/release/yvano-bootloader.efi build/esp/EFI/BOOT/BOOTX64.EFI
cp target/x86_64-unknown-uefi/release/yvano-kernel.efi build/esp/EFI/BOOT/YVANO.EFI
```

Linux'ta QEMU ile açmak için `qemu-system-x86_64` ve OVMF gerekir. CI'nın kullandığı QEMU medya açılışı:

```sh
sudo apt update
sudo apt install qemu-system-x86 ovmf
CODE=/usr/share/OVMF/OVMF_CODE_4M.fd
VARS_SOURCE=/usr/share/OVMF/OVMF_VARS_4M.fd
cp "$VARS_SOURCE" build/OVMF_VARS.fd
qemu-system-x86_64 \
  -machine q35 -accel tcg -smp 1 -m 512M -rtc base=localtime \
  -vga none -device VGA,edid=on,xres=1280,yres=720 \
  -drive if=pflash,format=raw,readonly=on,file="$CODE" \
  -drive if=pflash,format=raw,file=build/OVMF_VARS.fd \
  -device qemu-xhci,id=xhci \
  -drive if=none,id=usbstick,format=raw,file=fat:rw:build/esp \
  -device usb-storage,bus=xhci.0,drive=usbstick,bootindex=1 \
  -serial stdio -no-reboot
```

Dağıtımınız OVMF dosyalarını başka konuma kurmuşsa `CODE`/`VARS_SOURCE` değerlerini kurulu dosya yollarına göre ayarlayın. Komut QEMU penceresini açar; klavye/fare testleri emüle PS/2 üzerinden yapılır.

### Doğrulama ve sorun giderme

Başarılı başlatmada YVANO masaüstü, Sistem Bilgisi penceresinde `YVANO OS 0.3.4` ve seri çıktıda `MVP Version 0.3.4` görünmelidir. Görev çubuğundaki arama alanına `files` yazıp Enter'a basarak Dosya Yöneticisi'ni açın; `xyz` gibi eşleşmeyen bir arama boş sonuç göstermelidir. Dosya Yöneticisi RAMFS kullanır; QEMU kapatılınca içeriği kaybolur.

- `x86_64-unknown-uefi` hedefi bulunamazsa `rustup target add x86_64-unknown-uefi` komutunu yeniden çalıştırın.
- Derleme başarılı ama `run-qemu.ps1` QEMU/firmware dosyalarını bulamıyorsa MSYS2 UCRT64 kurulumunu ve betikte belirtilen dosya yollarını doğrulayın.
- Secure Boot açık fiziksel makinede standart geliştirme EFI imajlarını başlatmayın; imzasızdır. Fiziksel USB hazırlığı için aşağıdaki Secure Boot akışını kullanın.
- Fiziksel klavye/touchpad masaüstünde çalışmayabilir; bu sürüm PS/2 polling kullanır ve USB HID/I2C HID sürücüsü içermez. Yerel bilgisayar veya donanım üzerinde kurulum/test yapılmış olduğu iddia edilmez.

Bu sürüm kalıcı disk kurulumu değildir. QEMU, UEFI medya açılışını ve emüle masaüstü etkileşimlerini sınamak içindir; gerçek cihaz doğrulamasını kullanıcı ayrı yapmalıdır.

Bu yönerge, Secure Boot açık x86-64 UEFI bilgisayar için hazırlanmıştır. Standart `build.ps1` çıktısını doğrudan başlatmayın; oradaki YVANO EFI dosyaları imzasız geliştirme imajlarıdır.

## 1. Ön koşullar

- Windows PowerShell'i **Yönetici olarak** açın.
- GitHub CLI kurulu ve oturum açılmış olmalıdır: `gh auth status`.
- Repo `mvp/0.3.4` dalında güncel olmalıdır.
- Yalnızca YVANO için kullanılacak FAT32 USB belleği takın. Hazırlama betiği varsayılan olarak `D:` sürücüsünü ve 12–18 GB USB diski doğrular.

Depo kökünde:

```powershell
git switch main
git pull --ff-only origin main
```

## 2. Salt-okunur ön kontrol

Son başarılı GitHub Actions çalışmasının Run ID değerini kullanın:

```powershell
.\scripts\prepare-secure-boot.ps1 -RunId <SUCCESSFUL_RUN_ID> -DriveLetter D -PreflightOnly
```

Bu aşama Secure Boot'un açık olduğunu, UEFI `db` içindeki Microsoft CA sertifikasını, shim ve MokManager imzalarını kontrol eder. Şablonu geçici klasöre indirir. **USB'yi biçimlendirmez, USB'ye dosya yazmaz, sertifika oluşturmaz ve firmware/NVRAM değişkenlerine yazmaz.** Ön kontrol hata verirse devam etmeyin; hiçbir disk değişikliği yapılmaz.

## 3. Secure Boot medyasını hazırlama

Ön kontrol başarılıysa aynı komutu `-PreflightOnly` olmadan çalıştırın:

```powershell
.\scripts\prepare-secure-boot.ps1 -RunId <SUCCESSFUL_RUN_ID> -DriveLetter D
```

Betik:

1. YVANO için yerel Code Signing MOK sertifikası oluşturur veya mevcut olanı kullanır.
2. Özel anahtarı parola korumalı PFX olarak `%USERPROFILE%\YVANO-SecureBoot` klasörüne yedekler. Bu dosyayı paylaşmayın ve USB'ye kopyalamayın.
3. YVANO bootloader ve kernel EFI imajlarını bu yerel sertifikayla imzalar.
4. Biçimlendirmeden hemen önce D: sürücüsünün 12–18 GB USB disk olduğunu tekrar kontrol eder.
5. Yalnızca açıkça `YVANO-USB` onayı verildiğinde D: bölümünü FAT32 biçimlendirir ve imzalı dosyaları kopyalar.

Betik PK/KEK/db/dbx platform anahtarlarına, Secure Boot ayarına, Windows Boot Manager'a veya dahili EFI System Partition'a yazmaz. Ön kontrol veya imza doğrulaması başarısızsa USB biçimlendirmeye geçmez.

## 4. İlk başlatma ve MOK kaydı

1. Bilgisayarı tek seferlik UEFI boot menüsünden SanDisk/USB seçeneğiyle başlatın. Kalıcı Boot Order değiştirmeyin.
2. Shim, henüz güvenilir olmayan YVANO ikinci aşamasını gördüğünde MokManager ekranını açmalıdır.
3. `Enroll key from disk` seçeneğini kullanın.
4. USB'deki `EFI\BOOT\YVANO-MOK.cer` dosyasını seçip kaydı ekranda onaylayın.
5. Yeniden başlatın ve tek seferlik boot menüsünden USB'yi tekrar seçin.

Bu kullanıcı onayı, sertifikayı shim'in MOK listesine kaydeder. MOK listesi shim'e ait ayrı bir güven veritabanıdır; Secure Boot'u kapatmaz ve firmware'in PK/KEK/db/dbx platform anahtarlarını değiştirmez. MOK kaydı NVRAM'de tutulur; bu nedenle fiziksel cihazda kullanıcı onayı olmadan yapılmaz. Betik bu kaydı kendisi yazmaz.

## 5. Test kapsamı ve sınırlar

GitHub Actions; Secure Boot açık OVMF/QEMU ortamında Microsoft imzalı shim, MOK ile imzalanmış YVANO bootloader ve YVANO kernel zincirini doğrular. Ayrıca 512 MB/1024 MB açılış ve sanal PS/2 masaüstü etkileşimleri test edilir.

Bu, fiziksel dizüstü donanımının tümünü doğrulamaz. YVANO'nun mevcut girdi yolu PS/2 polling'dir; USB HID sürücüsü bulunmadığından Acer'ın dahili klavyesi/touchpad'i masaüstünde çalışmayabilir. Gerçek donanım testi ilk açılışta ayrıca doğrulanmalıdır.

YVANO MVP dahili diske, Windows bölümlerine, EFI System Partition'a veya Windows Boot Manager'a kurulum yapmaz. Kalıcı kurulum ve çift önyükleme yapılandırması bu sürümün kapsamında değildir.


## Mevcut YVANO USB medyasını güncelleme — MVP 0.3.2

Bu işlem YVANO masaüstünün içinden değil, Windows ana makinesinden gerçekleştirilir. Yalnızca ayrı bir FAT32 YVANO USB medyası üzerinde kullanın. Dahili disk, sistem diski veya Windows EFI bölümü hedeflenemez.

Ön koşullar:
- Yönetici yetkili Windows PowerShell.
- GitHub CLI 2.49.0 veya üzeri ve selimstone/yvano-os için oturum açılmış GitHub CLI.
- Hedef USB'nin FAT32 ve Windows tarafından USB BusType olarak görülmesi.
- Secure Boot medyasında, USB üzerinde kayıtlı YVANO-MOK.cer ile eşleşen özel anahtarın bu Windows kullanıcısının Cert:\CurrentUser\My deposunda bulunması.
- İlk 0.3.0 USB'lerinde sürüm marker bulunmadığından mevcut sürümün açıkça belirtilmesi.

Önce sürücü harfini dikkatlice belirleyin. Ardından yalnızca doğrulama ve plan çıktısı almak için:

    .\scripts\Update-Usb.ps1 -DriveLetter E -CurrentVersion 0.3.0 -WhatIf

YVANO.VERSION dosyası olan yeni medyada CurrentVersion parametresi atlanabilir. Belirli Release seçmek için TargetVersion verilebilir. WhatIf çıktısı doğru USB'yi ve sürümü gösteriyorsa aynı komutu -WhatIf olmadan çalıştırın ve istenen YVANO-UPDATE E onayını yazın.

Araç release manifest ve ZIP attestation'ını, paket SHA-256 değerlerini ve payload dosyalarını yazma öncesinde doğrular. Secure Boot medyasında shim, MokManager ve MOK public certificate korunur; yeni YVANO EFI dosyaları yerel MOK özel anahtarıyla yeniden imzalanır. Önceki EFI dosyaları YVANO-UPDATE-BACKUPS klasörüne kopyalanır.

Bu akış bir A/B veya elektrik kesintisine dayanıklı atomik güncelleme değildir. Güncelleme boyunca USB'yi çıkarmayın veya bilgisayarı kapatmayın. Önce ayrı test USB'sinde deneyin. İşlem sırasında USB çıkarılırsa yedek klasöründen Windows üzerinden manuel geri yükleme gerekebilir.

Bu sürümde Ayarlar içinden güncelleme arayüzü, gerçek internet bağlantısı veya kernel seviyesinde USB depolama desteği bulunmaz.
