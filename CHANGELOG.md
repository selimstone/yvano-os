# Changelog

## [0.3.6] — masaüstü dosya iş akışı ve sınırlı kalıcılık

- RAMFS kapasitesi 48 girdiye çıkarıldı; dosya ve klasörler Çöp Kutusu'na taşınabilir, özgün konumlarına geri alınabilir veya kalıcı silinebilir.
- TXT editörü en fazla 256 baytlık içerikte çok satırlı düzenleme/kaydetme sunar. Terminal `write`, `trash`, `restore` ve `empty-trash` komutlarını destekler.
- Yalnızca FAT32 volume label değeri tam olarak `YVANO DATA` olan ayrılmış hacim, legacy primary IDE LBA28 PIO üzerinden kalıcı kayıt deposu olarak kabul edilir. Dosya Yöneticisi snapshot'ları slot 1'e yazılır ve açılışta doğrulanarak geri yüklenir; slot 0 açılış sayacını tutar.
- Kalıcı kayıt deposu 16 slot, her slotta iki bankalı 32 KiB dosya, generation ve CRC-32 doğrulaması kullanır. FAT32 metadata işlemlerinin güç kesintisinde tamamen atomik olduğu iddia edilmez.
- `AccountRecord` platform-core veri modeli; sınırlı kullanıcı adı, opsiyonel PBKDF2-HMAC-SHA256 parola doğrulayıcısı ve en fazla 8 KiB avatar içeriğini destekler. Tuz platform entropy kaynağından sağlanmalıdır; hesap oluşturma/login UI'sı, oturum yönetimi ve profil resmi seçimi henüz entegre değildir.
- Password digest karşılaştırması sabit uzunlukta doğrulama yapacak şekilde düzeltildi; kayıt kodu için host testleri eklendi.
- QEMU testleri masaüstü etkileşimi, iki çözünürlük, Secure Boot shim zinciri ve ayrı FAT32 veri diskinde kalıcılık senaryolarını kapsayacak şekilde genişletildi.
- Update Tooling, ZIP/manifest/payload hash kontrollerini ve sanal FAT32 USB güncelleme/geri alma senaryosunu doğrular.
- Hardware Core, UEFI ACPI yapılandırma tablosundan RSDP/RSDT/XSDT/SDT/MCFG/MADT tablolarını sınırlı uzunluk ve checksum doğrulamasıyla keşfeder. MCFG tanımlıysa PCIe ECAM, aksi durumda PCI Configuration Mechanism #1 kullanılır; 128 işlevlik envanter bilinmeyen PCI kimliklerini korur ve yalnızca tam allowlist eşleşmelerine sürücü adayı verir. ACPI AML yorumlanmaz; MADT yalnızca metadata olarak tutulur, APIC başlatılmaz.

**Sınırlar:** Gerçek Wi-Fi, pil/şarj telemetrisi, CPU kullanım yüzdesi, USB HID/USB depolama, AHCI/NVMe, genel disk yöneticisi, ilk açılış/login ekranı ve profil fotoğrafı yükleme yoktur. Kalıcı dosya snapshot'ı yalnızca açıkça ayrılmış `YVANO DATA` FAT32 hacminde ve desteklenen legacy IDE yolunda çalışır. Fiziksel laptop/USB testi yapılmamıştır.

> **Yayımlama:** GitHub Release oluşturma, yalnızca `vX.Y.Z` etiketi `main` üzerinde ve Cargo workspace sürümüyle aynı olduğunda çalışır. Release iş akışı UEFI update ZIP'i, manifest'i ve FAT32 USB'ye çıkarılabilen UEFI boot-media ZIP'ini üretir; ISO üretmez.

## [0.3.5] — imleç, dock ve çizim düzeltmeleri

- Ekran dışı arka tampon eklendi; imleç kaybolması, pencere taşıma takılması ve menü yanıp sönmesi giderildi.
- Önceki W11 Cursor Light Free imleçleri atıf dosyasıyla geri getirildi.
- Yeni uygulama ikonları, YVANO Başlat işareti, şeffaf dock ve büyütme animasyonu eklendi.

## [0.3.4] — 3.1 koyu masaüstü (geliştirme sürümü)

- Özgün YVANO OS 3.1 grafit/mavi paleti ve prosedürel dağ sırtı duvar kâğıdı uygulandı.
- Sol masaüstü uygulama kısayolları kaldırıldı; YVANO başlatıcısı ve dört uygulama için kompakt, ekran boyutuna göre ölçülen merkez dock eklendi.
- Başlat menüsü özel YVANO işareti, uygulama kartları ve klavye aramasıyla yenilendi.
- Jepri Creations W11 Cursor Light Free'den ok, el, I-beam ve boyutlandırma `.cur` varlıkları orijinal piksel/hotspot'larıyla önceden çözümlenip atıf/izin metni eklendi.
- Pencere başlık çubuğunun soluna işlevsel macOS tipi kırmızı/sarı/yeşil kapat/küçült/büyüt düğmeleri eklendi.
- Dosya Yöneticisi ve menüler mevcut RAMFS CRUD işlemlerini korur. Terminal'e gerçek, sabit kapasiteli RAMFS listeleme/gezinme/okuma/yazma/oluşturma/kopyalama/yeniden adlandırma/silme komutları eklendi.
- CPU tabanlı framebuffer, Boot Services sonrası statik font/imleç önbelleği ve dirty-region etkileşim yolu korunur.
- Ağ/ses/pil sürücüsü olmadığı için sahte sistem tepsisi göstergeleri kaldırıldı; Settings salt okunur olduğunu ve storage RAM-only olduğunu açıkça gösterir.
- QEMU PS/2 regresyonu menü/arama, filesystem, Terminal komutları, pencere düğmeleri ve dirty-region etkileşimlerini 1280×720 ile 1024×768 çözünürlüklerde sınar.
- RTC saniyesi değişip ekrandaki saat/dakika/tarih değişmediğinde masaüstü snapshot'ı artık taskbar yenilemesi tetiklemez; dock, başlat menüsü, pencere kontrolleri ve context-menu hover bölgeleri yalnızca hedef değişince geçersiz kılınır.
- Başlat menüsüne doğrulama, hover ve basılı durumları olan **Kapat** / **Yeniden Başlat** düğmeleri eklendi. UEFI ResetSystem'e `SHUTDOWN` ve `COLD` türleri gönderilir; geri dönen/başarısız reset isteği görünür biçimde raporlanır.
- QEMU QMP testleri iki çözünürlükte gerçek framebuffer görüntülerini karşılaştırarak durağan masaüstü, dock hover/çıkış, Start menüsü, pencere sürükleme sonrası ve dosya yöneticisi durumlarını denetler; QEMU reset istekleri gerçek donanım doğrulaması değildir.
- Türkçe Windows 11 derleme, QEMU kullanımı, masaüstü kontrol listesi ve donanım/depolama sınırları `docs/INSTALL-WINDOWS.md` içinde belgeli.
- UEFI/CI/USB yönergelerindeki sürüm işaretleri MVP 0.3.4'e taşındı; pull request CI tetikleyicisi `mvp/**` hedef dallarını kapsar.
- `Cargo.lock`, var olan `fontdue` manifest bağımlılığının eksik çözüm kayıtları eklenerek `--locked` doğrulamasıyla uyumlu hale getirildi.

**Sınırlar:** Bu değişiklik framebuffer masaüstü kabuğunu yeniler; login/lock screen, gerçek ayar denetimleri, USB HID, kalıcı dosya sistemi, donanım telemetrisi, compositor ve fiziksel cihaz testi eklemez. Dosya Yöneticisi sınırlı ve geçici RAMFS kullanmaya devam eder.

## [0.3.2] — platform ve host-side güncelleme altyapısı (0.3.4'e entegre)

- Workspace sürümü 0.3.4 olarak hizalandı; 0.3.2 teknik tabanı platform-core, güncelleme araçları, Secure Boot, A/B boot-control, PCI/e1000 ve ATA FAT32 işlevleriyle korunmuştur.
- Derleme çıktısına EFI/BOOT/YVANO.VERSION sürüm işaretçisi eklendi.
- New-UpdatePackage.ps1 ile UEFI bootloader/kernel ve sürüm işaretçisinden ZIP paket, SHA-256 değerleri ve sürüm manifestosu üretimi eklendi.
- Manifest sözleşmesi update/manifest.schema.json altında tanımlandı.
- Update-Usb.ps1, Windows ana makinesinden GitHub Release attestation ve SHA-256 doğrulaması sonrası mevcut FAT32 YVANO USB medyasını günceller; Secure Boot medyasında shim/MokManager korunur ve iki YVANO EFI imajı medyanın MOK anahtarıyla yeniden imzalanır.
- Test-UpdatePackage.ps1 ve update-tooling.yml ile PowerShell sözdizimi, UEFI derlemesi, ZIP içeriği ve manifest/payload hash doğrulama testleri eklendi.
- release.yml, kararlı sürüm etiketi main üzerinde doğrulandıktan sonra UEFI paketi oluşturup GitHub artifact attestation üretir ve GitHub Release yayımlar.

**Sınırlar:** Kernel içi ağ istemcisi veya Ayarlar içinden güncelleme UI'sı yoktur. USB güncellemesi host-side Windows PowerShell aracıdır. Rollback, USB'deki EFI dosya yedekleriyle sınırlıdır; güç kesintisine dayanıklı atomik rollback yoktur. Gerçek fiziksel cihaz doğrulaması yapılmamıştır.

## [0.3.1] — masaüstü çizim ve güç yönetimi iyileştirmeleri

- Görev çubuğu, dock ve menü hover durumlarında yalnızca değişen etkileşim alanlarını dirty-region olarak yeniden çizme yaklaşımı geliştirildi.
- Terminal yazımı ve Dosya Yöneticisi yeniden adlandırma sırasında güncellenen alanlar daraltıldı; gereksiz tam panel çizimleri azaltıldı.
- GOP sahnesi için sınırlı RAM backbuffer ve birleştirilmiş pencere sürükleme redraw yolu eklendi.
- Başlat menüsü Başlat düğmesinin üzerine hizalandı; arayüzde Kapat ve Yeniden Başlat kontrolleri eklendi.
- UEFI ResetSystem üzerinden shutdown ve cold-reset istekleri uygulandı; QEMU senaryoları bu istek yollarını test eder.
- Ağ sürücüsü bulunmadığı için bağlantı varmış izlenimi veren durum göstergeleri kaldırıldı veya açıkça kullanılamaz olarak sunuldu.

**Sınırlar:** Bu sürüm GPU compositor, vsync, fiziksel ekran tearing ölçümü, USB HID, kalıcı File Manager depolaması veya gerçek donanım güç testi sağlamaz. PS/2 polling ve CPU framebuffer çizimi devam eder.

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
