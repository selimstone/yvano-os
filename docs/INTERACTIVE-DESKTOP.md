# YVANO OS — Etkileşimli masaüstü durumu

> **Kapsam:** `mvp/0.3.6` dalı, masaüstü çizimini küçük hasar bölgeleriyle birleştirir, duvar kâğıdı seçimi ekler ve imleç yenilemesini iyileştirir. Main dalı bu dal birleştirilene kadar değişmez.

## MVP 0.3.6 koyu masaüstü ve imleç katmanı

- Ortak renk belirteçleri `kernel/src/theme.rs` içindedir. Masaüstü, pencere, başlat menüsü, dock, dosya yöneticisi, terminal ve bildirim yüzeyleri 3.1 sürümündeki koyu grafit/mavi paleti paylaşır.
- Duvar kâğıdı, grafit-mavi, kuzey ışıkları, gün batımı ve çam ormanı seçeneklerinden oluşur. Prosedürel gradyan ve katmanlı dağ sırtı çözünürlük oranlarına göre çizilir; seçilen seçenek UEFI NVRAM'de saklanır.
- Sol masaüstü kısayolları kaldırılmıştır. YVANO başlatıcısı ve dört gerçek uygulama, ekran boyutuna göre ölçülenen kompakt alt-orta dock'tadır. Dar ekranlarda saat paneli gizlenir, bildirim düğmesi dock'tan ayrı kalır.
- Başlat menüsü YVANO işaretini, uygulama kartlarını ve çalışan klavye aramasını içerir. Arama Files, System Info, Settings ve Terminal uygulamalarını bulur; Enter ilk eşleşeni açar.
- Başlat menüsünün altındaki **Kapat** ve **Yeniden Başlat** düğmeleri onay ister. Yeniden başlatma önce UEFI `COLD` reset isteğini gönderir; çağrı geri dönerse x86 CF9 chipset reset ve 8042 reset darbeleri denenir. Kapatma UEFI `SHUTDOWN` isteğini kullanır. Başarısız istek menüde gösterilir; gerçek donanım davranışı firmware/chipset desteğine bağlıdır.
- Pencere başlık çubuğunda solda kırmızı kapat, sarı küçült ve yeşil büyüt/geri yükle daireleri bulunur. Üç hedef de pencere yöneticisinin gerçek işlemlerine bağlıdır; pencere sürükleme, boyutlandırma, odak ve z-sırası korunur.
- Masaüstü ve Dosya Yöneticisi sağ tık menüleri ekran sınırlarına göre yerleştirilir; dışarı tıklama ve Escape menüyü kapatır.
- Ok, el, I-beam ve boyutlandırma imleçleri `kernel/src/cursor.rs` içinde YVANO için özgün geometrik/piksel şekilleriyle çizilir. Üçüncü taraf `.cur`/`.ani` kaynağı veya harici imleç dosyası yoktur. Opak üç renkli palet alfa karıştırmadan doğrudan framebuffer'a yazılır; eski/yeni imleç alanları clip-aware compositor ile yenilenir.
- Dosya Yöneticisi, Home/Belgeler/Projeler arasında gerçek RAMFS gezinmesi ve oluşturma, kopyalama, yeniden adlandırma, silme, önizleme işlemlerini destekler. RAMFS geçicidir; kalıcı disk değildir.
- Terminal, gerçek RAMFS üzerinde `ls`, `pwd`, `cd`, `cat`, `mkdir`, `touch`, `write`, `cp`, `mv` (aynı dizinde yeniden adlandırma) ve `rm` yerleşik komutlarını çalıştırır; ayrıca `help`, `clear`, `about`, `status` destekler. Harici süreç çalıştırmaz ve veriler yeniden başlatmada kaybolur.
- Settings duvar kâğıdı seçimini kalıcı olarak saklar; diğer donanım ayarları için servis henüz yoktur. System Info GOP, PS/2 ve depolama sınırlamalarını gösterir.
- Sistem tepsisi yalnızca RTC saat/tarih ve gerçek bildirim merkezini gösterir. Ağ, ses ve pil durumu raporlanmadığından sahte göstergeler kaldırılmıştır.
- Arayüz ve uygulama içerikleri statik framebuffer yüzeyleridir; UEFI Boot Services kapandıktan sonra heap veya GPU kullanımı yoktur. Pointer-only harekette yalnızca eski ve yeni 24×28'e kadar imleç alanları clip-aware scene recomposition ile çizilir; imleç bu çizimin son katmanıdır. Hover hedefi değişince yalnızca eski/yeni kart veya düğme dikdörtgeni invalidation alır. Saat snapshot'ı yalnızca görünür saat/dakika/tarih alanlarını izler; saniye değişimi gereksiz taskbar redraw üretmez.

## Bilinen sınırlar

- RAMFS sabit kapasiteli ve uçucudur: en fazla 32 giriş, 32 UTF-8 baytlık adlar ve dosya başına 256 bayt içerik. Yeniden başlatmada silinir. Platform-core'de ayrı test edilen ATA PIO, GPT/MBR ve sınırlı FAT32 root 8.3 işlemleri vardır; bunlar File Manager'a bağlı kalıcı disk desteği değildir.
- Terminal komut satırı 56 baytla sınırlıdır; `write` tek sözcüklü içerik alır. Genel amaçlı shell, süreç çalıştırma, borular ve geçmiş yoktur.
- Duvar kâğıdı seçimi dışındaki Settings seçenekleri salt okunurdur. Ağ, ses, pil, kullanıcı hesabı ve oturum kilidi uygulanmamıştır.
- Girdi yalnızca i8042/PS/2 polling yoludur. USB HID ve I²C HID yoktur; QEMU testi fiziksel klavye/touchpad uyumluluğunu kanıtlamaz.
- RTC CMOS tabanlıdır; ağ saati, zamanlayıcı ve scheduler yoktur. `.ani` imleç animasyonları etkin değildir.
- GOP framebuffer CPU ile çizilir; GPU hızlandırması veya compositor yoktur. Font atlası ASCII ve Türkçe karakterlerle sınırlıdır.

## QEMU testi

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

CI QEMU QMP ile dock/menü aramasını, dosya işlemlerini, Terminal RAMFS komutlarını, pencere düğmelerini ve sürükleme/boyutlandırmayı sınar; gerçek framebuffer ekran görüntülerini saklar. Hareketin ara karelerinde özgün imlecin cyan/beyaz piksel imzası aranır. Açık Start menüsünde aynı uygulama kartının içinde tekrarlanan hareketin save-under fast path kullandığı seri tanı işaretiyle doğrulanır. Durağan cursor, dock hover/çıkış, Start menüsü, File Manager ve pencere sürükleme sonrası ekran çiftleri RGB piksel bazında karşılaştırılır (RTC yazı alanı zaman değişebildiği için maskelenir). Aynı senaryo 1280×720 ve 1024×768 çözünürlüklerde çalışır; kapatma ve cold-reset istekleri de QEMU seri kaydında doğrulanır. Bunlar fiziksel donanım güç işlemi, monitör tearing ölçümü veya kalıcı depolama testi değildir.


## MVP 0.3.6 dosya ve terminal etkileşimleri

- Dosya Yöneticisi sol gezinme listesinde Çöp Kutusu bulunur; Home listesindeki dahili klasör normal öğe olarak yinelenmez.
- Normal öğe bağlam menüsündeki silme eylemi onu Çöp Kutusu'na taşır. Çöp Kutusu içindeki menü geri yükleme ve kalıcı silme eylemleri sunar.
- TXT dosyası açıldığında **Düzenle** düğmesi editör kipini başlatır. Klavye metni 256 baytlık RAMFS sınırı içinde saklanır; Enter yeni satır, Kaydet içeriği RAMFS'e yazar, Escape değişiklikleri iptal eder.
- Terminal `write dosya metin...` biçiminde boşluklu içerik saklar; `trash`, `restore` ve `empty-trash` komutları RAMFS üzerinde çalışır.
- Tüm dosyalar geçici RAM'dedir; yeniden başlatmada kaybolur. Bu dalda gerçek Wi-Fi, pil/şarj veya CPU yüzdesi göstergesi eklenmemiştir.
- 96×96 RGBA ikon seti uygulama simgelerini, klasör/TXT/Çöp Kutusu dosya öğelerini ve Sistem Bilgisi'ndeki destek durumu simgelerini aynı grafit/cam ve mavi vurgu konseptine taşır. Wi-Fi ve pil simgeleri canlı telemetri olarak sunulmaz; sürücü/sensör yok uyarısı yanında kullanılır.
