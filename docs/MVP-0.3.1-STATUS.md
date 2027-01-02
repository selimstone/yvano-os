# YVANO OS MVP 0.3.1 — geliştirme durumu

## Uygulanan değişiklikler

- Görev çubuğu hover geçişlerinde yalnızca eski ve yeni etkileşim kontrolünün hasar alanları yeniden çizilir; boş panel alanlarında bütün alt çubuk yenilenmez.
- Terminale karakter yazılırken yalnızca giriş satırı, komut yürütülünce konsolun çıktı/giriş bölgesi yeniden çizilir.
- Üstteki opak pencere sürüklenirken eski/yeni pencere ve imleç alanları birleştirilip tek clipped scene pass ile yeniden birleştirilir.
- Başlat menüsü ortadan kaldırılıp Başlat düğmesinin üstüne, sol kenarı düğmeyle hizalanacak şekilde taşındı. Çizim ve hit-test aynı geometriyi kullanır.
- Başlat simgesi geometrik Y işaretiyle yenilendi.
- Başlat menüsüne Kapat ve Yeniden Başlat kontrolleri eklendi; terminalde poweroff/shutdown/kapat ve reboot/restart komutları UEFI Runtime ResetSystem çağrısına bağlandı. Firmware çağrısı geri dönerse hata bildirimi gösterilir.
- UEFI SBAT ve arayüz sürüm bilgileri MVP 0.3.1 olarak güncellendi.
- QEMU giriş testine görev çubuğu hover geçişleri, hızlı terminal yazımı, birleşik pencere redraw işareti ve sanal güç kapatma senaryosu eklendi.

## Son doğrulama durumu

- CI commit `3bb86ff664252cfe7f7bca3bf196a2693da3b33d` üzerinde: `cargo fmt`, Clippy, UEFI derleme, lockfile kontrolü, Secure Boot açık izole OVMF açılışı, normal OVMF açılışı ve 1024 MB OVMF açılışı başarılıdır.
- Aynı commit için Windows PowerShell build, iki EFI imza kontrolü ve Secure Boot hazırlama betiği sözdizimi başarılıdır.
- QEMU masaüstü etkileşim testi hızlı terminal yazımı adımına kadar ilerledi; güç menüsünün fare-bırakma adımında QMP bağlantısı kapandığı için test süreci hata verdi. UEFI kapatma basma olayında gerçekleşebildiğinden test yalnızca basma olayı gönderip QEMU kapanışını bekleyecek şekilde düzeltilmiştir; bu düzeltme için yeni CI sonucu beklenmektedir.
- QEMU testleri gerçek donanımın GPU/tarama davranışını kanıtlamaz. Piksel başına frame-time/flicker ölçümü henüz yoktur.

## Henüz tamamlanmayan kapsam

- GOP framebuffer doğrudan CPU ile çizilir. Donanımsal compositor, çift tamponlama, vsync ve GPU hızlandırması yoktur; siyah ekran/flicker sorununun tüm fiziksel donanımlarda çözüldüğü iddia edilmez.
- Font atlasında Inter antialiasing bulunur; ancak farklı çözünürlük/DPI ölçekleri ve bütün Unicode kapsamı için tamamlanmış kalite/regresyon doğrulaması yoktur.
- Gerçek Wi-Fi desteği için PCI keşfi, belirli kablosuz yonga seti sürücüsü, firmware yükleme ve ağ yığını henüz yoktur. Wi-Fi simgesi gerçek bağlantı desteği anlamına gelmez.
- Saat kaynağı CMOS RTC'dir. Ağ zamanı/NTP, saat dilimi ve RTC düzeltme/ayarlama sistemi yoktur; fiziksel RTC'nin iki dakika geri kalması bu sürümde otomatik düzeltilmez.
- RAMFS geçicidir; yeniden başlatmada dosyalar silinir. Kalıcı blok aygıtı/FAT sürücüsü henüz yoktur.
- USB HID/I2C HID ve fiziksel dizüstü touchpad/klavye doğrulaması yapılmamıştır; mevcut giriş yolu PS/2 polling'dir.
- QEMU güç kapatma testi son CI düzeltmesinden sonra doğrulanmalıdır. Yeniden başlatma komutunun ayrıca uçtan uca QEMU doğrulaması beklenmektedir.

## Güvenlik sınırı

Geliştirme ve test yalnızca GitHub Actions içindeki izole QEMU/OVMF ortamında yapılır. Gerçek cihaz firmware'i, Secure Boot anahtarları, TPM, BitLocker, Windows Boot Manager, Windows EFI System Partition veya dahili disk bölümlerine yazan işlem yapılmamıştır. Fiziksel donanımda YVANO önyükleme testi gerçekleştirilmemelidir.
