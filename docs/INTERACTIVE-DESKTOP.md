# YVANO OS — Etkileşimli masaüstü durumu

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## MVP 0.3.0 içinde uygulananlar

- Inter Variable TTF, `fontdue` ile firmware hizmetleri açıkken ASCII ve Türkçe karakterler için glif atlasına rasterize edilir.
- Framebuffer yazı çizimi gri ton coverage değerlerini alpha blending ile kullanır; desteklenmeyen karakterlerde bitmap fallback bulunur.
- Alt panel solda YVANO başlatıcısı ve arama yüzeyi, merkezde Dosyalar/Ayarlar/Terminal uygulamaları ve uygulama ızgarası, sağda sistem göstergeleri, CMOS saat/tarih ve bildirim düğmesi sunar.
- Bildirim merkezi sabit kapasiteli kayıtları, okunmamış sayısını, okundu işaretleme ve temizleme davranışını yönetir.
- CMOS RTC saat/tarih verisini sağlar; QEMU başlatma betiği yerel ana makine saati için `-rtc base=localtime` kullanır.
- Dosya Yöneticisi, geçici RAMFS üzerinde klasör/dosya listeler, klasörlere girer, dosya önizler ve oluşturma, kopyalama, yeniden adlandırma, silme işlemlerini yürütür.
- Dosya satırlarının sağ tık menüsünde Aç, Kopyala, Yeniden adlandır ve Sil seçenekleri vardır.
- PS/2 Türkçe Q eşlemesi Türkçe harfleri Unicode karakterlere çevirir.
- Pencere yöneticisi odaklama, taşıma, yeniden boyutlandırma, büyütme/geri yükleme, küçültme, görev çubuğundan geri getirme ve kapatmayı destekler.
- CI, QEMU QMP üzerinden sanal PS/2 olayları göndererek bu etkileşimlerin önemli bölümünü test eder ve gerçek konuk ekran görüntüleri saklar.

- Framebuffer çizimi, tam masaüstü çizimine ek olarak imleç, başlık çubuğu, görev çubuğu ve değişen pencere alanları için clip/dirty-region yolunu kullanır. Pencere taşıma hızlı yolunda hedef konum önce çizilir, ardından eski konumda açığa çıkan alanlar ve pencere gölgesinin şeffaf köşeleri yeniden oluşturulur.
- Zaten önde olan pencerenin görev çubuğu sekmesine yeniden basmak z-sırasını değiştirmez ve framebuffer yenilemesi üretmez.
- Pencere kapatma ve küçültme, eski pencere alanı ile görev çubuğu bölgesini hasar alanı olarak günceller; diğer ekran alanları clip dışında kalır.

## Sınırlamalar

- RAMFS 32 toplam giriş, 32 UTF-8 bayt isim ve 256 bayt dosya içeriği sınırlarına sahiptir. Yeniden başlatmada her şey sıfırlanır; blok aygıtı, bölüm keşfi veya FAT32 yoktur.
- Wi-Fi, ses ve pil simgeleri görseldir; ilgili donanım sürücüleri ve gerçek telemetri henüz yoktur.
- Girdi yalnızca i8042/PS/2 polling yoludur. USB HID ve I2C HID yoktur; QEMU testi fiziksel Acer klavye/touchpad desteği anlamına gelmez.
- RTC CMOS tabanlıdır; ağ zamanı, saat dilimi ayarı ve kesme/timer tabanlı scheduler yoktur.
- Inter atlası ASCII ve Türkçe harflerle sınırlıdır; atlas dışındaki karakterlerde bitmap fallback görülebilir.
- GOP framebuffer CPU ile çizilir; GPU hızlandırması ve compositor yoktur.
- Settings penceresi bilgi sunar; henüz gerçek sistem ayarı uygulamaz.

## QEMU testi

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

CI seri log işaretleri, QEMU QMP olayları ve ekran görüntüleri emülatör davranışını doğrular. Bunlar fiziksel donanım testi veya kalıcı depolama doğrulaması değildir.
