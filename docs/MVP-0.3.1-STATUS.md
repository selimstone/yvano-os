# YVANO OS MVP 0.3.1 — geliştirme durumu

## Bu dalda uygulanan değişiklikler

- Görev çubuğu hover geçişlerinde tüm alt paneli yeniden çizmek yerine yalnızca eski ve yeni hover kontrolünün hasar alanı işaretlenir. Boş görev çubuğu alanlarında hover kaynaklı tam panel yenilemesi yapılmaz.
- Terminale karakter yazılırken yalnızca giriş satırının bulunduğu dar alan yeniden çizilir. Komut çalıştırıldığında komut çıktısı ve giriş satırını içeren konsol bölgesi yenilenir.
- Başlat menüsü ekranın ortasından kaldırıldı; görev çubuğundaki Başlat düğmesinin üstüne, sol kenarıyla hizalı konuma alındı. Çizim, tıklama ve hasar geometrisi aynı ortak konum hesabını kullanır.
- Başlat düğmesindeki genel metin harfi yerine framebuffer primitive'leriyle çizilen geometrik Y işareti eklendi.
- Terminal ve Sistem Bilgisi ekranındaki sürüm etiketi ile EFI SBAT ürün sürümü 0.3.1 olarak güncellendi.
- QEMU PS/2 etkileşim senaryosuna görev çubuğunun tüm hover hedeflerinde geçiş turu ve daha hızlı terminal tuş gönderimi eklendi.

## Henüz tamamlanmayan kapsam

- QEMU'da bu commit için CI yeniden çalıştırılmalı; yeni hızlı tuş testi ve menü koordinatları doğrulanmalıdır.
- Görüntü, pencere ve metin sorunlarının tam görsel regresyonu henüz kanıtlanmış değildir. QEMU otomasyonu hareket ve girdi olaylarını sürer; piksel bazlı titreşim / frame-time testi henüz yoktur.
- Pencere sürükleme hâlâ GOP framebuffer üzerinde doğrudan CPU çizimidir. Donanımsal compositor, çift tamponlama, vsync veya GPU hızlandırması eklenmemiştir; fiziksel cihazdaki siyah ekran / tarama artefaktlarının giderildiği iddia edilmez.
- Font atlası, framebuffer piksel biçimi ve çözünürlük/DPI farklılıkları için kapsamlı çoklu çözünürlük görsel doğrulaması henüz yoktur.
- Wi-Fi için PCI aygıt keşfi, yonga seti sürücüsü, firmware yükleme, ağ yığını ve gerçek bağlantı desteği henüz yoktur. Görev çubuğundaki simge donanım desteği anlamına gelmez.
- RTC, CMOS kaynağıdır. Saat dilimi dönüşümü, güvenilir ağ zamanı/NTP ve saat düzeltme mekanizması henüz yoktur.
- Kapatma / yeniden başlatma menüsü, ACPI güç kapatma ve terminal poweroff / reboot komutları henüz uygulanmamıştır.
- RAMFS geçicidir; yeniden başlatmada dosyalar silinir. Kalıcı blok aygıtı / FAT sürücüsü bu dalda henüz eklenmemiştir.
- USB HID / I2C HID ve fiziksel dizüstü touchpad/klavye doğrulaması yapılmamıştır. Mevcut giriş yolu PS/2 polling'dir.

## Güvenlik sınırı

Geliştirme ve test yalnızca QEMU/OVMF üzerinde yapılmalıdır. Gerçek cihaz firmware'i, Secure Boot anahtarları, TPM, BitLocker, Windows Boot Manager, Windows EFI System Partition ve dahili disk bölümlerine yazan bir işlem bu dalda yoktur. Fiziksel donanım testinin güvenli olduğu doğrulanmadan gerçek cihazda açılış denemesi yapılmamalıdır.
