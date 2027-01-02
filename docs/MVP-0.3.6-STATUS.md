# YVANO OS — MVP 0.3.6 Durum Raporu

**Dal:** `mvp/0.3.6`  
**Temel:** MVP 0.3.5 masaüstü ve kernel mimarisi  
**Sürüm:** 0.3.6 geliştirme dalı; main'e birleştirme ve GitHub Release durumu ayrıca doğrulanmalıdır.

## Uygulanan değişiklikler

- RAMFS kapasitesi 48 girdiye çıkarıldı; dosya adı 32 UTF-8 bayt, dosya içeriği 256 bayt ile sınırlıdır.
- Dahili `copkutusu` klasörü Çöp Kutusu olarak gösterilir; dosya/klasörler geri alınabilir biçimde taşınır.
- TXT editörü çok satırlı düzenleme/kaydetme, Terminal ise `write`, `trash`, `restore` ve `empty-trash` komutlarını destekler.
- File Manager RAMFS durumu, yalnızca FAT32 volume label değeri tam olarak `YVANO DATA` olan ayrılmış veri hacmine kaydedilir. Kernel bu hacmi legacy primary IDE master LBA28 PIO yolundan bulur; uygun hacim yoksa başka diske yazmaz.
- Kalıcı kayıt deposu 16 slot kullanır. Her slot iki bankalı 32 KiB dosya, generation ve CRC-32 doğrulaması taşır. Slot 0 açılış sayacını, slot 1 File Manager snapshot'ını saklar. Dosya işlemlerinden sonra snapshot kaydedilir; açılışta sınır/parent kontrollerinden sonra RAMFS'e geri yüklenir.
- Platform-core `AccountRecord` API'si sınırlı kullanıcı adı, passwordless/password kayıt ve avatar byte payload'ı sunar. Parola türetme PBKDF2-HMAC-SHA256 ile yapılır; salt platform entropy kaynağından verilmelidir.
- Parola doğrulama hatası giderildi: türetilen özet, depolanan özetle sabit uzunlukta karşılaştırılır; ikinci SHA-256 uygulanmaz.
- QEMU, UEFI, Secure Boot ve Windows PowerShell test senaryoları genişletildi.

## Bu sürümde tamamlanmayanlar

| İstenen özellik | Durum | Sınır |
|---|---|---|
| Wi-Fi bağlantısı | Yok | Gerçek kablosuz sürücü, tarama/association ve güvenlik protokolleri |
| Pil/şarj telemetrisi | Yok | ACPI battery/EC sürücüsü ve fiziksel platform doğrulaması |
| RAM kullanım göstergesi | Kısmi altyapı | Fiziksel frame sayımı var; heap/process canlı telemetrisi ve UI göstergesi yok |
| CPU bilgi/kullanım göstergesi | Kısmi/yok | CPUID marka/model sunumu ve scheduler/timer tabanlı kullanım hesabı yok |
| İlk açılış hesabı/login/session UI | Yok | AccountRecord API var; boot akışına, kalıcı account storage'a ve oturum kilidine bağlanmadı |
| Profil fotoğrafı seçme/yükleme | Yok | Avatar payload alanı var; USB dosya seçimi ve profil UI bağlantısı yok |
| Modern/USB disk desteği | Yok | AHCI, NVMe, USB Mass Storage ve genel volume manager yok |
| Wi-Fi/ağ ayarları | Yok | Ağ yapılandırma servisi ve kullanıcı ayar UI'sı yok |

## Kalıcılık ve donanım sınırları

File Manager verisi her ortamda otomatik kalıcı değildir. Kalıcılık yalnızca kullanıcı tarafından ayrıca hazırlanmış FAT32 `YVANO DATA` hacmi, legacy primary IDE LBA28 PIO yolu ve desteklenen root 8.3 dosya işlemleri bulunduğunda çalışır. Bu kod otomatik bölüm oluşturmaz veya format atmaz. USB, AHCI ve NVMe diskler desteklenmez. Bankalı kayıt önceki sağlam kaydı korumayı hedefler; FAT metadata güncellemeleri güç kesintisine karşı tam atomik değildir. Uygun hacim bulunmazsa RAMFS oturumluk kalır ve yeniden başlatmada kaybolur.

e1000 yolu QEMU Intel 82540EM emülasyonuna yöneliktir; Wi-Fi değildir. PS/2 girdisi USB HID desteği anlamına gelmez. GPU hızlandırması, ses, pil telemetrisi ve fiziksel laptop donanım uyumluluğu iddia edilmez.

## Test durumu

Test sonuçları, ilgili GitHub Actions koşusu tamamlanmadan başarılı ilan edilmemelidir. CI; rustfmt, host platform-core testleri, Clippy, UEFI build, Secure Boot shim, QEMU/OVMF açılış ve PS/2 etkileşim senaryolarını çalıştırır. Update Tooling Windows PowerShell build, package/manifest/hash doğrulaması ve sanal FAT32 USB güncelleme/geri alma akışını test eder. Bu testler gerçek fiziksel laptop, gerçek USB aygıtı veya güç kesintisi dayanıklılığı doğrulaması değildir.
