# YVANO OS MVP 0.3.1 — geliştirme durumu

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

## Uygulanan değişiklikler

- Görev çubuğu hover geçişlerinde yalnızca eski ve yeni etkileşim kontrolünün hasar alanları yeniden çizilir; boş panel alanlarında bütün alt çubuk yenilenmez.
- Terminale karakter yazılırken yalnızca giriş satırı, komut yürütülünce konsolun çıktı/giriş bölgesi yeniden çizilir.
- Dosya Yöneticisi'nde yeniden adlandırma moduna girme/çıkma yalnızca araç çubuğunu, isim yazımı ise yalnızca ad giriş kutusunu yeniden çizer.
- GOP görüntüsü için 1920×1200'e kadar sınırlı RAM backbuffer kullanılır; birikmiş dirty-region alanları sahne çizimi bittikten sonra GOP'a aktarılır.
- Üstteki opak pencere sürüklenirken eski/yeni pencere ve imleç alanları birleştirilip tek clipped scene pass ile yeniden birleştirilir.
- Başlat menüsü ortadan kaldırılıp Başlat düğmesinin üstüne, sol kenarı düğmeyle hizalanacak şekilde taşındı. Çizim ve hit-test aynı geometriyi kullanır.
- Başlat simgesi geometrik Y işaretiyle yenilendi.
- Başlat menüsüne Kapat ve Yeniden Başlat kontrolleri eklendi; terminalde poweroff/shutdown/kapat ve reboot/restart komutları UEFI Runtime ResetSystem çağrısına bağlandı. Firmware çağrısı geri dönerse hata bildirimi gösterilir.
- Wi-Fi sürücüsü ve ağ yığını olmadığı için görev çubuğu ağ göstergesi artık açıkça `YOK` durumunu gösterir.
- UEFI SBAT ve arayüz sürüm bilgileri MVP 0.3.1 olarak güncellendi.
- QEMU giriş testine görev çubuğu hover geçişleri, hızlı terminal yazımı, hızlı dosya adı yeniden adlandırma girişi, birleşik pencere redraw işareti, Başlat menüsünden warm reboot, terminal `reboot` komutu ve sanal güç kapatma senaryoları eklendi.

## Son doğrulama durumu

- Önceki kod durumu için CI PR run [#53227956230](https://github.com/selimstone/yvano-os/actions/runs/53227956230), commit `89811cabc4d9aa1062b7c62414b401ab76ac072e` üzerinde tamamen başarılıdır. `cargo fmt`, Clippy, UEFI derlemesi, lockfile kontrolü, Secure Boot açık izole OVMF açılışı, normal OVMF açılışı, 1024 MB OVMF açılışı, QEMU masaüstü etkileşimi, Windows PowerShell build ve Authenticode kontrolleri PASS.
- Aynı CI koşusunda QEMU masaüstü etkileşim testi 1280×720 çözünürlükte geçti. Pencere taşıma ve yeniden çizim, hover geçişleri, hızlı terminal yazımı, dosya yöneticisi işlemleri ve uygulama geçişleri doğrulandı.
- QEMU logları `QEMU UEFI Runtime Reboot from Start menu: PASS` ve `QEMU UEFI Runtime Shutdown from Start menu: PASS` işaretlerini verdi. Reboot testi QMP RESET olayını ve masaüstünün yeniden başlatma sonrası ikinci kez hazırlanmasını bekler.
- Ekran görüntüleri CI artifact olarak saklandı: [QEMU desktop screenshots](https://github.com/selimstone/yvano-os/actions/runs/53227956230/artifacts).
- QEMU testleri 1280×720 sanal GOP ekranında işlevsel etkileşimi doğrular; gerçek donanımın GPU/tarama davranışını kanıtlamaz. Piksel başına frame-time/flicker ölçümü henüz yoktur.
- 2 Ocak 2027 tarihli dal başı CI çalışması [#53237051028](https://github.com/selimstone/yvano-os/actions/runs/53237051028) **başarısızdır**: Windows PowerShell build işi geçti; Rust/QEMU işi masaüstü etkileşim testinde `Taskbar removed launcher slot no-op: PASS` seri işaretçisini beklerken zaman aşımına uğradı. Kernel logu bu işaretçiyi üretmediği için bu sonuç test-harness ile kernel log sözleşmesinin uyumsuz olduğunu gösterir; dalın CI durumu yine de yeşil değildir.
## Henüz tamamlanmayan kapsam

- Sahne çizimi CPU ile RAM backbuffer üzerinde yapılır ve dirty-region alanları GOP'a sunulur. Donanımsal compositor, page flipping, vsync ve GPU hızlandırması yoktur; fiziksel ekran flicker/tearing sorununun tüm cihazlarda çözüldüğü iddia edilmez. 1920×1200 üzerindeki modlarda doğrudan GOP çizimine geri düşülür.
- Font atlasında Inter antialiasing bulunur; ancak farklı çözünürlük/DPI ölçekleri ve bütün Unicode kapsamı için tamamlanmış kalite/regresyon doğrulaması yoktur.
- Gerçek Wi-Fi desteği için PCI keşfi, belirli kablosuz yonga seti sürücüsü, firmware yükleme ve ağ yığını henüz yoktur. Wi-Fi simgesi gerçek bağlantı desteği anlamına gelmez.
- Saat kaynağı CMOS RTC'dir. Ağ zamanı/NTP, saat dilimi ve RTC düzeltme/ayarlama sistemi yoktur; fiziksel RTC'nin iki dakika geri kalması bu sürümde otomatik düzeltilmez.
- RAMFS geçicidir; yeniden başlatmada dosyalar silinir. Kalıcı blok aygıtı/FAT sürücüsü henüz yoktur.
- USB HID/I2C HID ve fiziksel dizüstü touchpad/klavye doğrulaması yapılmamıştır; mevcut giriş yolu PS/2 polling'dir.
- Yeniden başlatma ve kapatma yolları QEMU/OVMF üzerinde uçtan uca doğrulanmıştır; bu test gerçek donanım ACPI/firmware davranışını garanti etmez.

## Güvenlik sınırı

Geliştirme ve test yalnızca GitHub Actions içindeki izole QEMU/OVMF ortamında yapılır. Gerçek cihaz firmware'i, Secure Boot anahtarları, TPM, BitLocker, Windows Boot Manager, Windows EFI System Partition veya dahili disk bölümlerine yazan işlem yapılmamıştır. Fiziksel donanımda YVANO önyükleme testi gerçekleştirilmemelidir.
