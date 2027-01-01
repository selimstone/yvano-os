# YVANO OS MVP 0.3.0 — geliştirme durumu

## Bu dalda yapılanlar

- Alt panel, önceki düz siyah şeritten katmanlı füme/antrasit bir yuvaya dönüştürüldü; mavi kenar vurgusu ve imleç üzerine geldiğinde ikon arka planı vurgusu eklendi.
- Başlat menüsü Türkçe başlık, uygulama listesi ve oturum alt satırıyla yeniden düzenlendi. Başlat menüsündeki mevcut üç uygulama tıklanarak açılabilir.
- Pencere başlık çubuğu ve üç kontrol düğmesi görsel olarak yenilendi. Küçültme, kapatma ve büyütme/geri yükleme etkileşimleri eklendi.
- Terminal yerleşik komutları Türkçe takma adları kabul eder: `yardim`, `temizle`, `hakkinda`, `durum`. Eski İngilizce komutlar geriye dönük uyumluluk için de kabul edilir.
- Framebuffer metin yolu UTF-8 karakterleri Unicode scalar olarak işler; Türkçe büyük harfler için glifler eklendi.
- QEMU otomasyonuna pencere büyütme ve geri yükleme senaryosu eklendi.

## Doğrulanmamış veya henüz uygulanmayanlar

Bu dal henüz tamamlanmış, genel kullanıma hazır bir işletim sistemi değildir. Aşağıdaki özellikler bu dalda tamamlanmış olarak sunulmaz:

- **Inter fontu:** Çizim altyapısı hâlâ 5×7 bitmap glif kullanır. Türkçe glif desteği Inter rasterizasyonu değildir. Inter TTF dosyası, OFL lisans bildirimi ve anti-aliased rasterizer entegrasyonu bu dalda henüz yoktur.
- **Saat/tarih:** Çalışan RTC veya timer tabanlı saat kaynağı masaüstüne bağlanmamıştır. Ekranda gerçek zamanlı saat/tarih gösterimi yoktur.
- **Sağ tık:** Masaüstünde Yenile, Sistem Bilgisi ve Ayarlar; dock üzerinde Aç/Küçült/Kapat; pencerelerde Öne getir/Küçült/Büyüt-geri yükle/Kapat menüleri vardır. Dosya ve Dosya Yöneticisi bağlam menüleri yoktur.
- **Dosya işlemleri:** Kernel dosya sistemi ve Dosya Yöneticisi içermediği için klasör oluşturma, dosya açma, yeniden adlandırma, silme, kopyalama, kesme ve özellikler işlemleri uygulanmamıştır.
- **Bildirim alanı:** Bildirim servisi ve sistem tepsisi henüz bulunmaz.
- **Görsel kalite:** GOP framebuffer çizimi doğrudan CPU piksel yazımıdır. Anti-aliasing, gerçek Inter glif rasterizasyonu, compositor, GPU hızlandırma veya ölçekleme eklenmemiştir.

## Test yaklaşımı

QEMU + OVMF, sanal PS/2 klavye/fare ve QMP üzerinden emülatör entegrasyon testi kullanılır. Bu testler fiziksel bilgisayar donanımını, USB HID'yi veya kalıcı disk işlemlerini doğrulamaz. CI'da rustfmt, Clippy, UEFI build, Windows PowerShell build, QEMU boot ve masaüstü etkileşim testlerinin tamamı başarılı olmadan PR birleştirilmemelidir.

## Güvenlik

Bu dal yalnızca QEMU sanal makinesinde test edilmek üzere hazırlanır. Fiziksel disk, EFI System Partition ve Windows Boot Manager'a yazma/kurulum adımı içermez.
