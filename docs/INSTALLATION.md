# YVANO OS MVP — USB ile Güvenli Deneme

> **Dal kapsamı (MVP 0.2.0):** Bu dal, 0.1.0 UEFI tabanı üzerine GOP framebuffer masaüstü prototipini, PS/2 polling girişini, Başlat menüsünü ve pencere yöneticisini ekler. Inter/RTC/RAMFS File Manager, 0.3.x güncelleme altyapısı, USB HID ve kalıcı depolama bu dalda yoktur.

> **Uyarı:** Bu MVP kalıcı disk kurulum aracı değildir. Windows diskine, EFI System Partition'a veya mevcut önyükleme kayıtlarına yazmaz. Yalnızca FAT32 biçimli çıkarılabilir USB'den başlatılmak üzere hazırlanmıştır.

## 1. Medya dosyalarını oluşturun

PowerShell'de depo kök dizininde:

```powershell
.\scripts\build.ps1
```

USB'ye kopyalanacak dosyalar:

```text
build\esp\EFI\BOOT\BOOTX64.EFI
build\esp\EFI\BOOT\YVANO.EFI
```

## 2. USB belleği hazırlayın

1. En az 1 GB kapasiteli, içindeki verileri yedeklediğiniz bir USB bellek kullanın.
2. Windows Dosya Gezgini'nde **Bu Bilgisayar** bölümünden doğru USB belleğe sağ tıklayın.
3. **Biçimlendir** seçeneğini açın.
4. Dosya sistemi olarak **FAT32** seçin ve biçimlendirmeyi başlatın.
5. USB belleğin kök dizinine `build\esp` klasörünün **içeriğini** kopyalayın. USB'nin kökünde `EFI` klasörü görünmelidir.

**Dikkat:** Biçimlendirme seçilen USB'deki tüm verileri siler. Windows'un kurulu olduğu diski veya başka dahili diski kesinlikle seçmeyin. Windows, bazı büyük USB belleklerde Dosya Gezgini üzerinden FAT32 seçeneğini göstermeyebilir; bu durumda güvenilir bir FAT32 biçimlendirme aracı kullanın ve doğru çıkarılabilir diski seçtiğinizi iki kez doğrulayın.

## 3. USB'den başlatın

1. Bilgisayarı tamamen kapatın.
2. Hazırlanan USB belleği takın.
3. Bilgisayarı açarken Acer logosunda **F12** tuşuna art arda basın. F12 Boot Menu kapalıysa BIOS/UEFI ayarlarında yalnızca **F12 Boot Menu** seçeneğini etkinleştirin.
4. Önyükleme menüsünde **UEFI: USB** veya USB belleğinizin UEFI girdisini seçin.
5. Secure Boot etkinse imzasız geliştirme bootloader'ı engellenebilir. Gerekirse Secure Boot'u geçici olarak kapatın; Windows'a geri dönmeden önce önceki ayarınızı geri yükleyin.

## 4. Başarılı açılış

UEFI konsolunda aşağıdaki mesajlar görünmelidir:

```text
YVANO OS
Minimal Operating System
Kernel successfully started.
MVP Version 0.1.0
```

MVP, bu mesajlardan sonra işlemciyi duraklatma döngüsünde tutar. Masaüstü veya etkileşimli kabuk bulunmaz.

## 5. Windows'a geri dönme

1. Güç düğmesini kullanarak cihazı kapatın.
2. USB belleği çıkarın.
3. Bilgisayarı yeniden açın. Dahili diskteki Windows Boot Manager normal şekilde kullanılmalıdır.
4. BIOS/UEFI'de değiştirdiğiniz Secure Boot veya F12 Boot Menu ayarlarını önceki durumuna getirin.

YVANO MVP dahili diski, Windows bölümlerini veya EFI System Partition'ı değiştirmez; kalıcı kurulum ya da çift önyükleme yapılandırması yapmaz.
