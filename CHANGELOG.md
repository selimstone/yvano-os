# Changelog

> **Dal kapsamı (MVP 0.2.0):** Bu dal, 0.1.0 UEFI tabanı üzerine GOP framebuffer masaüstü prototipini, PS/2 polling girişini, Başlat menüsünü ve pencere yöneticisini ekler. Inter/RTC/RAMFS File Manager, 0.3.x güncelleme altyapısı, USB HID ve kalıcı depolama bu dalda yoktur.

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
