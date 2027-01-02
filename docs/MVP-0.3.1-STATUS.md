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

- CI run [#53226257406](https://github.com/selimstone/yvano-os/actions/runs/53226257406), commit `04739a3ba2c393f4870df6256d4fc953e99a9af8` üzerinde tamamen başarılıdır: `cargo fmt`, Clippy, UEFI derlemesi, lockfile kontrolü, Secure Boot açık izole OVMF açılışı, normal OVMF açılışı, 1024 MB OVMF açılışı, QEMU masaüstü etkileşimi ve Windows PowerShell build/Authenticode kontrolleri PASS.
- QEMU masaüstü etkileşim testi başarıyla tamamlandı: pencere taşıma/yeniden çizim, görev çubuğu hover geçişleri, hızlı terminal yazımı, dosya yöneticisi/çoklu pencere akışı ve Başlat menüsünden UEFI kapatma PASS. Sanal kapatma testi yalnızca düğmeye basma olayını gönderir; guest kapandığında QMP bağlantısının kapanması beklenir.
- QEMU testleri 1280×720 sanal GOP ekranında işlevsel etkileşimi doğrular; gerçek donanımın GPU/tarama davranışını kanıtlamaz. Piksel başına frame-time/flicker ölçümü henüz yoktur.

## Henüz tamamlanmayan kapsam

- GOP framebuffer doğrudan CPU ile çizilir. Donanımsal compositor, çift tamponlama, vsync ve GPU hızlandırması yoktur; siyah ekran/flicker sorununun tüm fiziksel donanımlarda çözüldüğü iddia edilmez.
- Font atlasında Inter antialiasing bulunur; ancak farklı çözünürlük/DPI ölçekleri ve bütün Unicode kapsamı için tamamlanmış kalite/regresyon doğrulaması yoktur.
- Gerçek Wi-Fi desteği için PCI keşfi, belirli kablosuz yonga seti sürücüsü, firmware yükleme ve ağ yığını henüz yoktur. Wi-Fi simgesi gerçek bağlantı desteği anlamına gelmez.
- Saat kaynağı CMOS RTC'dir. Ağ zamanı/NTP, saat dilimi ve RTC düzeltme/ayarlama sistemi yoktur; fiziksel RTC'nin iki dakika geri kalması bu sürümde otomatik düzeltilmez.
- RAMFS geçicidir; yeniden başlatmada dosyalar silinir. Kalıcı blok aygıtı/FAT sürücüsü henüz yoktur.
- USB HID/I2C HID ve fiziksel dizüstü touchpad/klavye doğrulaması yapılmamıştır; mevcut giriş yolu PS/2 polling'dir.
- Yeniden başlatma komutu koda eklenmiştir; ancak ayrı bir uçtan uca QEMU reboot döngüsü testi henüz yapılmamıştır. Menüden kapatma QEMU'da doğrulanmıştır.

## Güvenlik sınırı

Geliştirme ve test yalnızca GitHub Actions içindeki izole QEMU/OVMF ortamında yapılır. Gerçek cihaz firmware'i, Secure Boot anahtarları, TPM, BitLocker, Windows Boot Manager, Windows EFI System Partition veya dahili disk bölümlerine yazan işlem yapılmamıştır. Fiziksel donanımda YVANO önyükleme testi gerçekleştirilmemelidir.
