# YVANO OS — Dosya Sistemi Durumu

> **Kapsam:** mvp/0.3.6 dalı, MVP 0.3.5 masaüstünü 0.1.0–0.3.2 çekirdek ve platform temeli üzerinde taşır. Bu belge, ilgili teknik alanın uygulama durumunu ve sınırlarını açıklar.

## MVP 0.3.0: RAM dosya sistemi

Dosya Yöneticisi, çekirdek içinde sabit kapasiteli ve geçici bir RAM dosya sistemi kullanır.

| Özellik | Durum |
|---|---|
| Kök dizin ve alt klasörler | Mevcut |
| Dosya/klasör listeleme | Mevcut |
| Dosya önizleme | Mevcut |
| TXT düzenleme | 256 bayta kadar çok satırlı düzenleme ve kaydetme |
| Yeni klasör oluşturma | Mevcut |
| Yeni dosya oluşturma | Mevcut |
| Yeniden adlandırma | Mevcut |
| Dosya/klasör silme | Çöp Kutusu'na taşıma; içerik hemen yok edilmez |
| Geri yükleme | Özgün üst klasöre; ad çakışması kontrolüyle |
| Kalıcı silme | Çöp Kutusu'ndan tek öğe veya boşaltma işlemi |
| Dosya kopyalama | Mevcut |
| Klasör kopyalama (özyinelemeli) | Mevcut |
| Kalıcı ATA block-device | Sınırlı: legacy primary IDE LBA28 PIO |
| GPT/MBR | Bounded header/entry/primary partition parser; genel volume manager henüz yok |
| FAT32 | 512-byte sector, root 8.3 file read/create/overwrite ve root-directory cluster extension |
| Yeniden başlatma sonrası kalıcı File Manager verisi | Var: yalnızca uygun `YVANO DATA` FAT32 hacminde; yoksa RAM-only |

RAMFS sınırları: 48 toplam giriş, giriş başına en fazla 32 UTF-8 baytı dosya/klasör adı ve dosya başına 256 bayt içerik. Çöp Kutusu aynı giriş havuzunda bir klasör ve öğeler olarak yer kaplar. Silinen öğeler üst klasör kimliğini RAM'de saklar; ad çakışması varsa geri yükleme reddedilir. Uygun `YVANO DATA` hacmi bağlanırsa RAMFS snapshot'ı kalıcı kayda yazılır ve açılışta geri yüklenir; hacim yoksa bu oturumluk RAMFS verileri yeniden başlatmada kaybolur.

## Kalıcı depolama temeli

1. BlockDevice sözleşmesi okuma/yazma isteklerinin sektör sayısı, buffer uzunluğu ve aygıt sınırlarını kontrol eder.
2. ATA PIO sürücüsü legacy primary IDE master üzerinde LBA28/512-byte sektör okuma ve yazma uygular. QEMU CI ayrı 64 MB IDE diskinden sector 0 okur; gerçek dahili disk kullanılmaz.
3. GPT header ve partition entry CRC/bounds parser'ı ile MBR primary partition parser'ı platform-core içindedir. Tam bir partition manager veya AHCI/NVMe sürücüsü değildir.
4. FAT32 volume 512-byte sector, FAT cluster chain ve root directory 8.3 file okuma/yazmayı destekler. Yeni dosyada boş cluster ayrılır, iki FAT kopyası güncellenir ve directory entry son aşamada yazılır. Mevcut sabit boyutlu root dosyaları da güncellenebilir; root directory cluster zinciri dolduğunda genişletilir.
5. FAT32 dosya okuma/yazma ve persistent journal yolu sentetik host block-device testlerinde doğrulanır. Ayrıca CI, geçici QEMU FAT32 veri diskine kayıt yazar ve aynı sanal diski ikinci kez başlatarak kaydı yeniden okur.

FAT32 uygulaması sınırlıdır: subdirectory, long filename (LFN), rename/delete, FAT journal ve full consistency recovery yoktur. İki bankalı kayıt günlüğü bir önceki sağlam kaydı korumayı hedefler; FAT metadata güncellemeleri güç kesilmesine karşı tam atomik değildir. QEMU reboot testi normal guest restart durumunu doğrular, güç kesintisini değil.

## Güvenlik sınırı

Geliştirme/test sürecinde Windows'un dahili diski, EFI System Partition'ı veya Boot Manager'ı kullanılmaz. ATA CI yalnızca test için üretilen ayrı QEMU disk imajını kullanır. Fiziksel SATA/AHCI/NVMe ve USB Mass Storage sürücüleri henüz bulunmadığından dahili laptop/USB depolama desteği iddia edilmez.

## MVP 0.3.2 USB güncellemesi ve kalıcılık sınırı

MVP 0.3.2'deki USB güncelleyici kernel dosya sistemi değildir. Windows host üzerindeki scripts/Update-Usb.ps1, mevcut FAT32 EFI medyasını Windows Storage API üzerinden denetler ve YVANO bootloader/kernel dosyalarını değiştirir. Kernel masaüstündeki File Manager hâlâ RAMFS kullanır; RAMFS verileri yeniden başlatmada kaybolur.

Kernel FAT32 root-file yazma desteği güncelleme paketi için genel amaçlı veya güç kesintisine dayanıklı bir staging sistemi değildir. Slot B'ye payload hazırlayan bir OS-native updater ve reboot sonrası doğrulama henüz yoktur.


## Kalıcı YVANO veri hacmi

Kalıcı kayıt katmanı, yalnızca FAT32 volume label alanı tam olarak `YVANO DATA` olan ayrılmış bir veri hacmini kabul eder. Bu kontrol başarısızsa hiçbir disk yazma isteği gönderilmez. Kernel, legacy primary IDE master aygıtında LBA28 PIO kullanır; önce superfloppy FAT32 başlangıç sektörünü, ardından MBR içindeki FAT32 tip `0x0B` / `0x0C` birincil bölümlerini dener. Protective GPT, AHCI, NVMe, USB depolama ve ikincil IDE kanalı bu sürümde desteklenmez.

Platform-core kalıcı kayıt deposu 16 yuva sunar. Her yuva iki adet 32 KiB 8.3 dosya kullanır; güncellemeler eski/aktif banka dönüşümlü yazılır. Her kayıt magic, artan nesil numarası ve CRC-32 içerir. Yazma tamamlandıktan sonra yeni banka tekrar okunup checksum ve nesil numarası doğrulanmadan başarı bildirilmez. Bu yapı önceki sağlam bankayı korumayı hedefler; FAT32 journal veya güç kesintisine karşı tam atomiklik garantisi değildir. Her kayıt yükü en fazla 32,744 bayttır.

Kernel yuva 0'da açılış sayacını, yuva 1'de File Manager RAMFS snapshot'ını saklar. Dosya oluşturma, düzenleme, yeniden adlandırma, kopyalama, taşıma ve silme işlemlerinden sonra snapshot kaydedilir; açılışta doğrulanarak geri yüklenir. `AccountRecord` platform-core veri modeli henüz bu kalıcı kayıt deposuna, ilk açılış/login akışına veya profil fotoğrafı seçimine bağlanmamıştır.
