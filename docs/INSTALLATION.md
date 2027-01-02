# YVANO OS MVP 0.3.1 — güvenli sanal test

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

## Fiziksel cihaz uyarısı

MVP 0.3.1 için fiziksel Acer/Windows bilgisayarda USB'den açılış veya kurulum yapılmayacaktır. Bu sürümün test yolu yalnızca QEMU/OVMF sanal makinesidir.

**Şunları yapmayın:**
- BIOS/UEFI Boot Order veya Secure Boot ayarlarını değiştirmeyin.
- Secure Boot'u kapatmayın; PK, KEK, db, dbx veya MOK/NVRAM kayıtlarını değiştirmeyin.
- TPM'yi temizlemeyin veya BitLocker koruyucularını değiştirmeyin.
- Windows Boot Manager, Windows EFI System Partition veya dahili disk bölümlerine yazmayın.
- `prepare-secure-boot.ps1` betiğini MVP 0.3.1 doğrulama sürecinin parçası olarak çalıştırmayın.
- YVANO EFI imajlarını fiziksel bilgisayarda başlatmayı denemeyin.

Bu karar, önceki fiziksel denemede yaşanan BitLocker kurtarma ekranının tekrarını önlemek içindir.

## 1. Ön koşullar

- Windows 11
- Rust stable ve `x86_64-unknown-uefi` hedefi
- QEMU/OVMF (bu depodaki PowerShell betiği MSYS2 UCRT64 kurulum yolunu kullanır)
- Git deposunun `mvp/0.3.1` dalı

## 2. Derleme

Depo kökünde PowerShell açın:

```powershell
git switch mvp/0.3.1
git pull --ff-only
.\scripts\build.ps1
```

Betik yalnızca depo içindeki `target\` ve `build\esp\` klasörlerine çıktı üretir.

## 3. QEMU/OVMF üzerinde çalıştırma

```powershell
.\scripts\run-qemu.ps1
```

İkinci bellek yapılandırması:

```powershell
.\scripts\run-qemu.ps1 -MemoryMB 1024
```

QEMU'ya yalnızca deponun `build\esp\` klasörü sanal USB medya olarak bağlanır. Betik ana makinenin fiziksel disklerini, Windows EFI bölümünü veya Windows Boot Manager'ı sanal makineye eklemez. OVMF değişken dosyası depo içindeki `build\OVMF_VARS.fd` dosyasıdır ve her çalıştırmada temiz bir şablondan oluşturulur.

Masaüstündeki Kapat/Yeniden Başlat kontrolleri ve terminaldeki `poweroff`, `shutdown`, `kapat`, `reboot`, `restart` komutları sanal makineye UEFI Runtime isteği gönderir. Yerel QEMU betiği reboot olayını engellemez.

## 4. Test kapsamı ve sınırlar

GitHub Actions, Secure Boot açık OVMF/QEMU konuğunda imzalı shim → YVANO bootloader → imzalı kernel zincirini izole sanal firmware değişkenleriyle doğrular. Bu test ana makinenin firmware değişkenlerine veya güvenlik anahtarlarına dokunmaz.

QEMU etkileşim testleri; görev çubuğu hover geçişlerini, hızlı terminal yazımını, dosya adı yeniden adlandırma alanını, çoklu pencereyi, pencere sürükleme/resize işlemlerini, uygulama geçişini ve menü/terminal üzerinden yeniden başlatma ile kapatmayı kapsar.

QEMU sonuçları fiziksel Wi-Fi, GPU/compositor, laptop klavye/touchpad veya gerçek cihaz ACPI davranışını kanıtlamaz. Wi-Fi sürücüsü/ağ yığını, NTP/saat dilimi, GPU hızlandırması, USB HID ve kalıcı FAT32 depolama tamamlanana kadar fiziksel cihaz testi kapsam dışıdır.
