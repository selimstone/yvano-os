# YVANO OS — Etkileşimli masaüstü durumu

> **Kapsam:** Güncel main, MVP 0.3.4 masaüstünü 0.1.0–0.3.2 çekirdek ve platform temeli üzerinde taşır. Bu belge, ilgili teknik alanın uygulama durumunu ve sınırlarını açıklar.

## MVP 0.3.4 koyu masaüstü

- Ortak renk belirteçleri `kernel/src/theme.rs` içindedir. Masaüstü, pencere, başlat menüsü, dock, dosya yöneticisi, terminal ve bildirim yüzeyleri 3.1 sürümündeki koyu grafit/mavi paleti paylaşır.
- Duvar kâğıdı, 3.1 sürümündeki özgün prosedürel grafit-mavi gradyanı ve katmanlı dağ sırtı siluetini çözünürlük oranlarına göre çizer; ayrı bir raster görsel gerilmez.
- Sol masaüstü kısayolları kaldırılmıştır. YVANO başlatıcısı ve dört gerçek uygulama, ekran boyutuna göre ölçülenen kompakt alt-orta dock'tadır. Dar ekranlarda saat paneli gizlenir, bildirim düğmesi dock'tan ayrı kalır.
- Başlat menüsü YVANO işaretini, uygulama kartlarını ve çalışan klavye aramasını içerir. Arama Files, System Info, Settings ve Terminal uygulamalarını bulur; Enter ilk eşleşeni açar.
- Başlat menüsünün altındaki **Kapat** ve **Yeniden Başlat** düğmeleri onay ister; UEFI `ResetSystem` çağrısına sırasıyla `SHUTDOWN` ve `COLD` reset türlerini gönderir. Reset çağrısı Boot Services sonrasında geri dönerse hata menüde gösterilir. QEMU testi reset talebinin gönderildiğini doğrular, fiziksel cihazın kapanma/yeniden başlama davranışını değil.
- Pencere başlık çubuğunda solda kırmızı kapat, sarı küçült ve yeşil büyüt/geri yükle daireleri bulunur. Üç hedef de pencere yöneticisinin gerçek işlemlerine bağlıdır; pencere sürükleme, boyutlandırma, odak ve z-sırası korunur.
- Masaüstü ve Dosya Yöneticisi sağ tık menüleri ekran sınırlarına göre yerleştirilir; dışarı tıklama ve Escape menüyü kapatır.
- `W11 Cursor Light Free by Jepri Creations` tema dosyaları, hotspot bilgileri korunarak boot öncesi sabit belleğe çözümlenir. Ok, el, I-beam ve pencere boyutlandırma imleçleri orijinal `.cur` piksellerini kullanır. Kullanım ve atıf: [`ATTRIBUTION.txt`](../kernel/assets/cursors/w11-light/ATTRIBUTION.txt). `.ani` animasyonları mevcut zamanlayıcılı imleç durumu olmadığı için kullanılmaz.
- Dosya Yöneticisi, Home/Belgeler/Projeler arasında gerçek RAMFS gezinmesi ve oluşturma, kopyalama, yeniden adlandırma, silme, önizleme işlemlerini destekler. RAMFS geçicidir; kalıcı disk değildir.
- Terminal, gerçek RAMFS üzerinde `ls`, `pwd`, `cd`, `cat`, `mkdir`, `touch`, `write`, `cp`, `mv` (aynı dizinde yeniden adlandırma) ve `rm` yerleşik komutlarını çalıştırır; ayrıca `help`, `clear`, `about`, `status` destekler. Harici süreç çalıştırmaz ve veriler yeniden başlatmada kaybolur.
- Settings yalnızca mevcut çekirdek/donanım durumunu gösterir; henüz ayar değiştiren sistem servisi yoktur. System Info GOP, PS/2 ve depolama sınırlamalarını gösterir.
- Sistem tepsisi yalnızca RTC saat/tarih ve gerçek bildirim merkezini gösterir. Ağ, ses ve pil durumu raporlanmadığından sahte göstergeler kaldırılmıştır.
- Arayüz ve uygulama içerikleri statik framebuffer yüzeyleridir; UEFI Boot Services kapandıktan sonra heap veya GPU kullanımı yoktur. Görsel güncellemeler dirty-region çizim yolunu kullanır. Saat snapshot'ı yalnızca görünür saat/dakika/tarih alanlarını izler; saniye değişimi gereksiz taskbar redraw üretmez. Dock, Start menüsü, başlık kontrolleri ve context-menu hover bölgeleri sadece hover hedefi değişince yeniden birleştirilir. Eski/yeni cursor pikselleri sahneyi duvar kâğıdından yukarı yeniden kurarak temizlenir. Fare hareketinde cursor görünürlük kontrolü ve dock hover/çıkış framebuffer karşılaştırmaları QEMU'da iki çözünürlükte çalıştırılır; aynı dock hedefi üzerinde kalmak tam alt şerit redraw'ı tetiklemez.

## Bilinen sınırlar

- RAMFS sabit kapasiteli ve uçucudur: en fazla 32 giriş, 32 UTF-8 baytlık adlar ve dosya başına 256 bayt içerik. Yeniden başlatmada silinir. Platform-core'de ayrı test edilen ATA PIO, GPT/MBR ve sınırlı FAT32 root 8.3 işlemleri vardır; bunlar File Manager'a bağlı kalıcı disk desteği değildir.
- Terminal komut satırı 56 baytla sınırlıdır; `write` tek sözcüklü içerik alır. Genel amaçlı shell, süreç çalıştırma, borular ve geçmiş yoktur.
- Settings salt okunurdur. Ağ, ses, pil, kullanıcı hesabı, oturum kilidi ve kalıcı tema ayarları uygulanmamıştır.
- Girdi yalnızca i8042/PS/2 polling yoludur. USB HID ve I²C HID yoktur; QEMU testi fiziksel klavye/touchpad uyumluluğunu kanıtlamaz.
- RTC CMOS tabanlıdır; ağ saati, zamanlayıcı ve scheduler yoktur. `.ani` imleç animasyonları etkin değildir.
- GOP framebuffer CPU ile çizilir; GPU hızlandırması veya compositor yoktur. Font atlası ASCII ve Türkçe karakterlerle sınırlıdır.

## QEMU testi

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

CI QEMU QMP ile dock/menü aramasını, dosya işlemlerini, Terminal RAMFS komutlarını, pencere düğmelerini ve sürükleme/boyutlandırmayı sınar; gerçek framebuffer ekran görüntülerini saklar. Durağan cursor, dock hover/çıkış, Start menüsü, File Manager ve pencere sürükleme sonrası ekran çiftleri RGB piksel bazında karşılaştırılır (RTC yazı alanı zaman değişebildiği için maskelenir). Aynı senaryo 1280×720 ve 1024×768 çözünürlüklerde çalışır; kapatma ve cold-reset istekleri de QEMU seri kaydında doğrulanır. Bunlar fiziksel donanım güç işlemi, monitör tearing ölçümü veya kalıcı depolama testi değildir.
