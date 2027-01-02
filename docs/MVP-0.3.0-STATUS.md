# YVANO OS MVP 0.3.0 — geliştirme durumu

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## Bu dalda uygulananlar

- Alt panel, referanstaki düzene göre üç bölüme ayrıldı: sol tarafta YVANO başlatıcısı ve arama alanı; merkezde Dosyalar, Ayarlar, Terminal ve uygulama ızgarası; sağda sistem tepsisi, saat/tarih ve bildirim düğmesi.
- Alt panel, arama alanı ve etkileşim vurguları için yuvarlatılmış çizim primitive'leri eklendi. Pencere başlıkları, küçültme, büyütme/geri yükleme ve kapatma kontrolleri çalışır.
- Inter Variable TTF ve OFL lisansı depoya eklendi. `fontdue`, UEFI Boot Services kapanmadan önce yazı karakterlerini iki boyutta rasterize eder; sabit glif önbelleği framebuffer çiziminde kullanılır. Gri tonlu coverage değerleri alpha blending ile çizilir.
- Saat ve tarih CMOS RTC üzerinden okunur ve alt panelde gösterilir. RTC güncellemeleri polling döngüsünden yenilenir.
- Bildirim servisi, sabit kapasiteli sekiz kayıt tutar; okunmamış sayacı, paneli açıp okundu işaretleme ve tümünü temizleme davranışı vardır. Başlangıç ve RTC durum olayları bildirim üretir.
- Türkçe Q klavye eşlemesi PS/2 scancode'larını Unicode karakterlere dönüştürür. Terminal ve dosya adı alanı UTF-8 girişini, Backspace ile çok baytlı karakter silmeyi destekler.
- Dosya Yöneticisi eklendi. Sabit kapasiteli RAM dosya sistemi üzerinde klasör/dosya listeleme, klasöre girme, dosya önizleme, yeni klasör/dosya oluşturma, yeniden adlandırma, silme ve dosya/klasör kopyalama çalışır. Klasör kopyalama alt içerikleriyle özyinelemelidir.
- Dosya satırlarının sağ tık menüsünde Aç, Kopyala, Yeniden adlandır ve Sil eylemleri bulunur. QEMU test senaryosu bildirim paneli ve Dosya Yöneticisi işlemlerini de kapsayacak şekilde genişletildi.

## Bilinen sınırlar

- **Dosya sistemi geçicidir.** Dosyalar 32 girişli, sabit kapasiteli RAM dosya sisteminde tutulur; dosya içeriği giriş başına 256 baytla sınırlıdır. Yeniden başlatmada veriler kaybolur. Blok aygıtı sürücüsü, bölüm keşfi, FAT32 okuma/yazma ve kalıcı disk desteği henüz yoktur.
- **Wi-Fi, ses ve pil simgeleri görsel sistem tepsisi göstergeleridir.** Ağ, ses ve pil donanım sürücüleri veya gerçek durum raporlaması yoktur.
- **Girdi yolu PS/2 polling'dir.** USB HID, USB xHCI ve fiziksel dizüstü klavyesi/touchpad doğrulaması yoktur. Türkçe Q eşlemesi sanal PS/2 klavyede test edilir.
- **RTC kaynağı CMOS'tur.** Saat dilimi ayarı, ağ üzerinden saat eşitlemesi ve kesme/timer tabanlı scheduler yoktur.
- Inter glif önbelleği ASCII ve Türkçe harfleri kapsar; bu aralığın dışındaki semboller geçici bitmap fallback kullanabilir.
- GPU hızlandırması, compositor ve pencere efektleri yerine GOP framebuffer'a CPU üzerinden piksel yazılır.

## Secure Boot ve fiziksel cihaz sınırı

- Microsoft imzalı Fedora shim 16.1-7 ve Fedora imzalı MokManager ile çok aşamalı önyükleme zinciri eklendi.
- YVANO bootloader ve kernel içine SBAT metadata linker aşamasında gömüldü.
- YVANO imajlarının kullanıcıya ait yerel MOK sertifikasıyla imzalanmasını sağlayan Windows PowerShell betiği eklendi. Betik, `-PreflightOnly` modunda salt okunur firmware/USB uyumluluk kontrolü yapar.
- Secure Boot açık OVMF/QEMU testinde CI'ya özel MOK ile shim → YVANO bootloader → kernel zinciri başarıyla başlatıldı. CI test kopyası imzalıdır; kullanıcıya sunulan şablon YVANO imajlarını yerel imzalama için imzasız tutar.
- Acer Aspire A315-56 firmware'i USB'yi `USB HDD: SanDisk` olarak listeler; fiziksel YVANO kernel açılışı henüz yapılmamıştır. Fiziksel test yalnızca salt-okunur ön kontrol geçtikten sonra yapılacaktır.
- Secure Boot kapatılmaz; PK/KEK/db/dbx ve Windows Boot Manager/dahili EFI bölümü değiştirilmez. MOK Manager'da kullanıcı onayı, sertifikayı yalnızca shim'in MOK listesine ekler.



## Test yaklaşımı

GitHub Actions; rustfmt, Clippy, UEFI derlemesi, Windows PowerShell derlemesi ve QEMU + OVMF testlerini çalıştırır. QEMU otomasyonu 1280×720 sanal masaüstünde PS/2 olayları üzerinden Başlat menüsü, bildirim paneli, Dosya Yöneticisi dosya/klasör işlemleri ve pencere etkileşimlerini doğrular. Bu testler gerçek USB HID veya fiziksel dizüstü donanımını kanıtlamaz.

## Güvenlik

Yalnızca QEMU sanal makinesi ve üretilen sanal medya kullanılır. Fiziksel disk, Windows bölümleri, EFI System Partition veya Windows Boot Manager'a yazan kurulum adımı yoktur. Kalıcı dosya sistemi testleri tamamlanana kadar sanal RAM dosya sistemi yeniden başlatmada sıfırlanır.
