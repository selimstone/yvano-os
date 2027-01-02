# YVANO OS — Dosya Sistemi Durumu

> **Dal kapsamı (MVP 0.3.0):** Bu dal 0.1.0–0.2.0 temeli üzerine Inter font atlasını, RTC saat/tarihini, bildirim panelini, Türkçe Q klavye eşlemesini ve geçici RAMFS Dosya Yöneticisi işlemlerini ekler. 0.3.1 çizim iyileştirmeleri, 0.3.2 ağ/depolama/güncelleme altyapısı ve 0.3.4 masaüstü tasarımı bu dalda yoktur.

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
