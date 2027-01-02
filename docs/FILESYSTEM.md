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
| FAT32 | 512-byte sector ve root 8.3 file read/create ile sınırlı |
| Yeniden başlatma sonrası kalıcı File Manager verisi | Henüz yok |

RAMFS sınırları: 48 toplam giriş, giriş başına en fazla 32 UTF-8 baytı dosya/klasör adı ve dosya başına 256 bayt içerik. Çöp Kutusu aynı giriş havuzunda bir klasör ve öğeler olarak yer kaplar. Silinen öğeler üst klasör kimliğini RAM'de saklar; ad çakışması varsa geri yükleme reddedilir. RAMFS verileri ve Çöp Kutusu durumu yeniden başlatmada kaybolur.

## Kalıcı depolama temeli

1. BlockDevice sözleşmesi okuma/yazma isteklerinin sektör sayısı, buffer uzunluğu ve aygıt sınırlarını kontrol eder.
2. ATA PIO sürücüsü legacy primary IDE master üzerinde LBA28/512-byte sektör okuma ve yazma uygular. QEMU CI ayrı 64 MB IDE diskinden sector 0 okur; gerçek dahili disk kullanılmaz.
3. GPT header ve partition entry CRC/bounds parser'ı ile MBR primary partition parser'ı platform-core içindedir. Tam bir partition manager veya AHCI/NVMe sürücüsü değildir.
4. FAT32 volume 512-byte sector, FAT cluster chain ve root directory 8.3 file okuma/yazmayı destekler. Yeni dosyada boş cluster ayrılır, iki FAT kopyası güncellenir ve directory entry son aşamada yazılır.
5. FAT32 root-file create/read yolu ayrı sentetik host diskinde test edilir; bu test QEMU gerçek disk reboot persistence testi değildir.

FAT32 uygulaması sınırlıdır: subdirectory, long filename (LFN), rename/delete, journal, power-loss atomicity ve full consistency recovery yoktur. Kısmi yazma veya elektrik kesintisinde tutarlı kalacağı garanti edilmez. QEMU diskindeki yazılan dosyanın reboot sonrası yeniden okunması henüz CI kriteri değildir.

## Güvenlik sınırı

Geliştirme/test sürecinde Windows'un dahili diski, EFI System Partition'ı veya Boot Manager'ı kullanılmaz. ATA CI yalnızca test için üretilen ayrı QEMU disk imajını kullanır. Fiziksel SATA/AHCI/NVMe ve USB Mass Storage sürücüleri henüz bulunmadığından dahili laptop/USB depolama desteği iddia edilmez.

## MVP 0.3.2 USB güncellemesi ve kalıcılık sınırı

MVP 0.3.2'deki USB güncelleyici kernel dosya sistemi değildir. Windows host üzerindeki scripts/Update-Usb.ps1, mevcut FAT32 EFI medyasını Windows Storage API üzerinden denetler ve YVANO bootloader/kernel dosyalarını değiştirir. Kernel masaüstündeki File Manager hâlâ RAMFS kullanır; RAMFS verileri yeniden başlatmada kaybolur.

Kernel FAT32 root-file yazma desteği güncelleme paketi için genel amaçlı veya güç kesintisine dayanıklı bir staging sistemi değildir. Slot B'ye payload hazırlayan bir OS-native updater ve reboot sonrası doğrulama henüz yoktur.
