# YVANO OS MVP — USB ile güvenli deneme

> **Önemli durum:** MVP 0.3.0'un UEFI dosyaları şu anda imzasızdır. Secure Boot açık olan gerçek bilgisayarda USB'den başlatma denemesi yapmayın. Secure Boot'u kapatmayın, firmware anahtarlarını değiştirmeyin ve Windows Boot Manager ayarlarına müdahale etmeyin. Güncel durum ve geliştirme planı için [SECURE-BOOT.md](SECURE-BOOT.md) belgesini okuyun.

## 1. Medya dosyalarını oluşturun

Windows PowerShell'de depo kök dizininden:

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
2. Yalnızca doğru çıkarılabilir USB belleği FAT32 biçiminde hazırlayın.
3. `build\esp` klasörünün içeriğini USB'nin kök dizinine kopyalayın. USB kökünde `EFI` klasörü bulunmalıdır.

**Dikkat:** Biçimlendirme seçilen USB'deki tüm verileri siler. Windows'un kurulu olduğu diski, başka dahili diski veya EFI System Partition'ı kesinlikle seçmeyin.

## 3. Mevcut fiziksel cihaz testi

MVP 0.3.0 USB'si geliştirici tarafından hazırlanıp dosya bütünlüğü açısından doğrulanmıştır. Bir Acer Aspire A315-56 cihazında firmware USB belleği `USB HDD: SanDisk` olarak listelemiştir; ancak YVANO kernel'i fiziksel cihazda başlatılmamıştır. Cihazda UEFI modu ve Secure Boot etkin durumdadır.

İki EFI dosyası için Windows `Get-AuthenticodeSignature` sonucu `NotSigned` olmuştur. Bu nedenle **bu cihazda USB'yi başlatmayı denemeyin**. Secure Boot'u kapatmak veya firmware güven veritabanına anahtar eklemek bu MVP için önerilen bir çözüm değildir.

## 4. Güvenli doğrulama kapsamı

GitHub Actions, UEFI medyasını QEMU + OVMF sanal makinesinde başlatır ve masaüstü etkileşimlerini sanal PS/2 olaylarıyla test eder. Bu testler fiziksel Acer donanımında açılışı, USB HID desteğini veya Secure Boot imza zincirini kanıtlamaz.

YVANO MVP dahili diske, Windows bölümlerine, EFI System Partition'a veya Windows Boot Manager'a yazan bir kurulum adımı içermez. Kalıcı kurulum ve çift önyükleme yapılandırması bu projenin mevcut kapsamı dışındadır.
