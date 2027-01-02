# Changelog

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

## [0.3.1] — masaüstü çizim ve güvenli sanal test iyileştirmeleri (geliştirme aşaması)

- Görev çubuğu hover geçişlerinde yalnızca değişen kontrol alanları dirty-region olarak yeniden çizilir.
- 1920×1200'e kadar RAM backbuffer ve birleştirilmiş dirty-region sunumu eklendi; donanımsal page flipping/vsync iddia edilmez.
- Terminal karakter girişinde yalnızca giriş satırı, komut çalıştırıldığında ilgili konsol alanı yeniden çizilir.
- Dosya Yöneticisi yeniden adlandırma sırasında yalnızca ad giriş alanı; moda geçişte yalnızca araç çubuğu yeniden çizilir.
- Üstteki opak pencere sürüklenirken eski/yeni pencere ve imleç alanı tek clipped scene pass içinde birleştirilir.
- Başlat menüsü Başlat düğmesinin üstüne hizalanır; özgün geometrik Y simgesi ve UEFI güç menüsü eklendi.
- Terminalde `poweroff`, `sudo poweroff`, `shutdown`, `reboot`, `restart` komutları UEFI Runtime güç/yeniden başlatma isteklerine bağlandı.
- Gerçek Wi-Fi desteği bulunmadığı için sistem tepsisi ağ durumu açıkça `YOK` olarak gösterilir.
- QEMU/OVMF etkileşim testleri hızlı dosya adı girişi, terminal reboot, görev çubuğu hover ve ikinci 1024×768 ekran moduyla genişletildi.
- Fiziksel USB/BIOS test yönergeleri kaldırılarak MVP 0.3.1 için QEMU/OVMF-only güvenlik sınırı getirildi.

**Sınırlar:** GPU compositor, double buffering/vsync, gerçek Wi-Fi/ağ yığını, NTP/saat dilimi, tam DPI/Unicode doğrulaması, USB HID, kalıcı disk/FAT32 ve fiziksel donanım doğrulaması henüz tamamlanmamıştır. Bu sürüm yayın veya fiziksel kurulum için hazır kabul edilmemelidir.

## [0.3.0] — masaüstü ve uygulama dalı (henüz yayın değil)

- Inter Variable TTF, `fontdue` ile Boot Services öncesinde rasterize edilip ASCII/Türkçe glyph atlasına alınır; framebuffer çiziminde coverage alpha blending kullanılır.
- Alt panel; YVANO başlatıcı ve arama alanı, merkezi uygulama simgeleri/ızgara ve sağ sistem tepsisi-saat-bildirim düzenine geçirildi.
- CMOS RTC tarih/saat okuması, QEMU yerel saat ayarı ve sabit kapasiteli bildirim servisi eklendi.
- Türkçe Q PS/2 karakter eşlemesi ve UTF-8 dosya adı girişi eklendi.
- Dosya Yöneticisi ve dosya satırlarında Aç/Kopyala/Yeniden adlandır/Sil sağ tık menüsü eklendi.
- Geçici RAMFS üzerinde klasör/dosya oluşturma, listeleme, klasöre girme, dosya önizleme, kopyalama, silme ve yeniden adlandırma eklendi.
- Pencere başlık çubuğu ve pencere kontrolleri; taşıma, boyutlandırma, minimize, maximize/restore ve close davranışları iyileştirildi.
- QEMU QMP testi; bildirim paneli, File Manager işlemleri, Türkçe Q karakter girişi ve pencere davranışlarını kapsayacak şekilde genişletildi.
- Gerçek QEMU framebuffer ekran görüntüleri ve UEFI medya artifact'ları CI'da saklanır.

**Sınırlar:** RAMFS geçicidir (32 giriş, 32 bayt isim, 256 bayt dosya içeriği); kalıcı blok aygıtı/FAT32, USB HID, fiziksel laptop testleri, gerçek Wi-Fi/ses/pil sürücüleri, GPU acceleration/compositor ve tam timer/APIC/scheduler mevcut değildir. Inter atlası ASCII ve Türkçe harf aralığıyla sınırlıdır.

## [0.2.0] — geliştirme aşaması (henüz yayın değil)

- Ring-0 GDT ve fail-safe IDT kurulur; maskable interrupts kapalı kalır ve tüm IDT vektörleri güvenli halt stub'ına yönlenir.
- UEFI GOP framebuffer adresi, boyutu, çözünürlüğü, stride ve piksel sırası Boot Services kapanmadan önce yakalanır.
- GOP protokolü ExitBootServices öncesinde bırakılır; sonrasında UEFI protokol çağrısı yapılmaz.
- Sınır kontrollü piksel ve dikdörtgen çizimi eklendi.
- Temel 5x7 bitmap metin çizimi eklendi.
- GOP framebuffer üzerinde erken masaüstü prototipi, görev çubuğu, Başlat menüsü, Sistem Bilgisi, Ayarlar ve Terminal pencereleri eklendi.
- i8042 PS/2 polling yolu ve sabit kapasiteli tek-üreticili olay kuyruğu eklendi; bu USB HID veya gerçek IRQ desteği değildir.
- Masaüstü uygulama kartları, pencere içerikleri ve görev çubuğu metinleri büyütülerek okunabilirlik artırıldı.
- Ana ekrana grafik/girdi/depolama desteğinin gerçek durumunu gösteren oturum özeti paneli eklendi; CPU/RAM sensörü veya disk sürücüsü varmış gibi gösterilmez.
- Masaüstü görsel hiyerarşisi ve görev çubuğu uygulama göstergeleri yeniden düzenlendi.
- Pencere yöneticisi odaklama/öne getirme, taşıma, boyutlandırma, küçültme, görev çubuğundan geri getirme ve kapatma davranışlarını uygular.
- Terminal, RAM tamponuna klavye girdisi alır ve yalnızca gerçek kernel built-in komutları olan `help`, `clear`, `about`, `status` komutlarını işler.
- QEMU QMP entegrasyon testi sanal PS/2 aygıtları üzerinden fare/klavye olaylarını gönderip masaüstü durum geçişlerini seri log marker'ları ile doğrular.
- Terminal metni geçici RAM tamponundadır; kalıcı dosya erişimi yoktur.
- Sanal bellek, heap, IRQ/timer, USB HID, Türkçe Q, çift tampon ve kalıcı FAT32 henüz uygulanmamıştır; fiziksel Acer testi de yapılmamıştır.

## [0.1.0] — ilk UEFI MVP

- Rust UEFI bootloader, aynı EFI bölümündeki `\\EFI\\BOOT\\YVANO.EFI` kernel imajını bulup UEFI `LoadImage` / `StartImage` servisleriyle başlatır.
- Ayrı Rust `no_std` kernel EFI imajı eklendi.
- Kernel, açılış mesajını UEFI konsoluna yazar, UEFI Boot Services'i sonlandırır ve COM1 seri porta doğrulama mesajı gönderir.
- Kernel, MVP kapsamında scheduler bulunmadığı için `hlt` döngüsünde kalır.
- Windows PowerShell build ve QEMU başlatma betikleri eklendi.
- USB üzerinden, dahili diske dokunmadan deneme yönergesi eklendi.

0.1.0, masaüstü işletim sistemi veya kalıcı disk kurulum aracı değildir.
