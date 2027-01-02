# YVANO OS — Dosya Sistemi Durumu

## MVP 0.3.0: RAM dosya sistemi

Dosya Yöneticisi, çekirdek içinde sabit kapasiteli ve geçici bir RAM dosya sistemi kullanır.

| Özellik | Durum |
|---|---|
| Kök dizin ve alt klasörler | Mevcut |
| Dosya/klasör listeleme | Mevcut |
| Dosya önizleme | Mevcut |
| Yeni klasör oluşturma | Mevcut |
| Yeni dosya oluşturma | Mevcut |
| Yeniden adlandırma | Mevcut |
| Dosya silme | Mevcut |
| Klasör silme (alt içerikle) | Mevcut |
| Dosya kopyalama | Mevcut |
| Klasör kopyalama (özyinelemeli) | Mevcut |
| Kalıcı blok aygıtı | Yok |
| GPT/MBR bölüm keşfi | Yok |
| FAT32 okuma/yazma | Yok |
| Yeniden başlatma sonrası veri kalıcılığı | Yok |

RAMFS sınırları: 32 toplam giriş, giriş başına en fazla 32 UTF-8 baytı dosya/klasör adı ve dosya başına 256 bayt içerik. Depolama kapasitesi dolduğunda işlem başarısız olur; uygulama olmayan bir başarı üretmez. Veriler yeniden başlatmada kaybolur.

## Kalıcı depolama için eksik mimari

1. Block-device arabirimi: sektör boyutu, sektör sayısı, okuma ve yazma.
2. QEMU için ayrı sanal disk imajı ve güvenli test aygıtı.
3. Aygıt sürücüsü ve bölüm tablosu keşfi.
4. FAT32 BPB, FAT zinciri, dizin girdileri ve uzun dosya adları.
5. Tutarlı yazma, hata kurtarma ve yeniden başlatma sonrası veri doğrulaması.

USB xHCI / Mass Storage ve gerçek donanım sürücüleri tamamlanmadan fiziksel USB depolama desteği iddia edilmez.

## Güvenlik sınırı

Geliştirme/test sürecinde Windows'un dahili diski, EFI System Partition'ı veya Boot Manager'ı kullanılmaz. Kalıcı yazma testleri eklendiğinde yalnızca ayrı QEMU disk imajı hedeflenmelidir.


## MVP 0.3.2 USB güncellemesi ve kalıcılık sınırı

MVP 0.3.2'deki USB güncelleyici kernel dosya sistemi değildir. Windows host üzerindeki scripts/Update-Usb.ps1, mevcut FAT32 EFI medyasını Windows Storage API üzerinden denetler ve YVANO bootloader/kernel dosyalarını doğrudan değiştirir. Kernel hâlâ RAMFS kullanır; RAMFS verileri yeniden başlatmada kaybolur.

USB updater yalnızca önyükleme dosyaları ve EFI/BOOT/YVANO.VERSION işaretçisini değiştirir. Dosyalar önceden YVANO-UPDATE-BACKUPS klasörüne yedeklenir. USB'ye kalıcı kullanıcı dosyası sistemi eklenmiş değildir; block-device, GPT/MBR ve FAT32 kernel sürücüsü hâlâ yoktur.
