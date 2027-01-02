# Changelog

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## [0.3.2] — kalıcı güncelleme temeli (geliştirme dalı; henüz yayın değil)

- Workspace sürümü 0.3.2 olarak hizalandı; UEFI SBAT metaverisi ve açılış tanılamaları sürüm numarasıyla eşleştirildi.
- Derleme çıktısına EFI/BOOT/YVANO.VERSION sürüm işaretçisi eklendi.
- New-UpdatePackage.ps1 ile UEFI bootloader/kernel ve sürüm işaretçisinden ZIP paket, SHA-256 değerleri ve sürüm manifestosu üretimi eklendi.
- Manifest sözleşmesi update/manifest.schema.json altında tanımlandı.
- Update-Usb.ps1, Windows ana makinesinden GitHub Release attestation ve SHA-256 doğrulaması sonrası mevcut FAT32 YVANO USB medyasını günceller; Secure Boot medyasında shim/MokManager korunur ve iki YVANO EFI imajı medyanın MOK anahtarıyla yeniden imzalanır.
- Test-UpdatePackage.ps1 ve update-tooling.yml ile PowerShell sözdizimi, UEFI derlemesi, ZIP içeriği ve manifest/payload hash doğrulama testleri eklendi.
- release.yml, kararlı sürüm etiketi main üzerinde doğrulandıktan sonra UEFI paketi oluşturup GitHub artifact attestation üretir ve GitHub Release yayımlar.

**Sınırlar:** Bu dal, kernel içi ağ istemcisi veya Ayarlar içinden güncelleme UI'sı sağlamaz. Kernel ağ, USB mass-storage, kalıcı dosya sistemi ve blok aygıtı sürücülerinden yoksundur. USB güncellemesi host-side Windows PowerShell aracıdır. Rollback, USB'de eski EFI dosyalarının yedeğe alınması ve işlem hatasında geri kopyalanmasıyla sınırlıdır; A/B bölümleme veya güç kesintisine dayanıklı atomik rollback yoktur. Gerçek USB/fiziksel cihaz doğrulaması yapılmadan tamamlanmış sayılmaz.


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
