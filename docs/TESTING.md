# YVANO OS — Test

> **Kapsam:** Bu belge `mvp/0.3.6` dalındaki MVP 0.3.6 uygulamasını ve QEMU/CI doğrulama sınırlarını anlatır.

## Hardware Core ve PCI Discovery doğrulaması

Platform-core host testleri; ham PCI kimliklerinin korunmasını, bilinmeyen base-class kodlarının Other(code) olarak saklanmasını, sabit kapasite sınırını ve yalnızca tam PCI kimliği + sınıf eşleşmesine sahip e1000 aygıtının sürücü adayı olmasını doğrular. Eşleştirme donanıta erişmez ve sürücüyü başlatmaz.

QEMU 1024 MB açılış testi, Hardware Core PCI taramasının tamamlandığını, test makinesindeki 8086:100e e1000 işlevinin tam eşleşmeyle aday olarak seçildiğini ve e1000 sürücüsünün başlatıldığını seri günlük işaretleriyle doğrular. Eşleşmeyen aygıtlar envanterde tutulur; bunlar için sürücü başlatma denenmez.

PCI Configuration Mechanism #1 şu an x86 PC uyumlu I/O port erişimi üzerinden erken açılışta, tek iş parçacıklı keşif olarak kullanılır. Bu aşama PCI Express ECAM/MCFG, ACPI tabloları, USB aygıt alt ağacı veya fiziksel laptop donanımı uyumluluğu sağlamaz. Sürücü adayı, sürücünün çalıştığı anlamına gelmez.

## MVP 0.3.6 kalite kontrolleri

Bu dalın host tarafında platform-core birim testleri bulunur. Kernel UEFI hedefinde çalıştığından masaüstü etkileşimi ayrıca QEMU QMP ile doğrulanır.

Depo kökünden:

```sh
cargo fmt --all -- --check
cargo test --locked -p yvano-platform-core
cargo clippy --locked --workspace --target x86_64-unknown-uefi -- -D warnings
cargo check --locked --workspace --target x86_64-unknown-uefi
cargo build --locked --release --workspace --target x86_64-unknown-uefi
```

Windows QEMU açılışı için [Kurulum](INSTALLATION.md) yönergelerini izleyin. GitHub Actions'taki QMP entegrasyon testi gerçek guest keyboard/mouse event'leriyle başlat menüsü, pencere kontrolleri, RAMFS işlemleri ve arama sonuç/boş durum davranışını sınar. Kernel binary'si `test = false` olarak tanımlı; bu nedenle Rust unit-test harness'i yerine CI derleme, Clippy ve QEMU entegrasyon testi kullanılır.

## MVP 0.3.0 QEMU / OVMF doğrulaması

Windows PowerShell'de depo kökünden:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

Varsayılan sanal makine 512 MB RAM, 1 vCPU ve 1280×720 ekran kullanır. 1024 MB kontrolü için:

```powershell
.\scripts\run-qemu.ps1 -MemoryMB 1024
```

QEMU RTC'si `base=localtime` ile başlatılır; böylece konuk CMOS saatinin Windows ana makinesinin yerel saatine göre gösterilmesi hedeflenir. Sanal makineye yalnızca deponun `build\esp` klasörü sanal USB medya olarak bağlanır. Fiziksel disk, Windows EFI bölümü veya Boot Manager bağlanmaz.

## Doğrulanan özellikler

CI, Rust biçimlendirme, Clippy, UEFI release derlemesi, Cargo.lock denetimi ve Windows PowerShell derlemesini çalıştırır. QEMU + OVMF testleri 512 MB ve 1024 MB bellekle açılışı ve 1280×720 framebuffer'ı kontrol eder.

QMP üzerinden emüle PS/2 fare/klavye olayları gönderilen etkileşim testi şunları kapsar:

- Masaüstü/başlat menüsü, bildirim paneli ve dosya yöneticisini açma.
- Inter Variable ve DejaVu Sans Mono font atlaslarının başlatılması ve RTC'nin okunması için seri tanılama işaretleri.
- Dosya ve klasör oluşturma; dosya ve klasör kopyalama; yeniden adlandırma; Çöp Kutusu'na taşıma; TXT dosyasını açma, çok satır ekleyip kaydetme; Çöp Kutusu'ndan geri yükleme ve sağ tık menüsü.
- Masaüstü sağ tık menüsünü açma; dışarı tıklayarak ve Escape ile kapatma; yeni yerleşimli dock uygulama hedefleri.
- Türkçe Q klavye eşlemesinden en az bir Türkçe karakterin dosya adı girişine ulaşması.
- Pencere taşıma, boyutlandırma, büyütme, geri yükleme, küçültme, görev çubuğundan geri getirme ve kapatma.

Ekran görüntüleri GitHub Actions artifact'ı olarak yüklenir. Bunlar QEMU konuk framebuffer'ından alınan gerçek ekran görüntüleridir; maket değildir.

## Pencere yeniden çizim ve framebuffer kararlılık regresyon testleri

QEMU QMP etkileşim testi, masaüstünün dirty-region çizim yolunu da doğrular:

- Yavaş, çok adımlı pencere sürükleme ve hızlı sağ-sol sürükleme.
- Hızlı sürüklemede hedef pencere bölgesinin önce çizilmesi ve eski konumda açığa çıkan alanların yeniden birleştirilmesi.
- Görev çubuğundan açık pencereler arasında geçiş; aynı öndeki pencerenin sekmesine tekrar basıldığında no-op davranışı.
- Pencere küçültme, görev çubuğundan geri getirme, kapatma ve birden fazla pencere açıkken bu işlemler.
- QEMU seri tanılamasında dirty-region çizim ve sürükleme hızlı yolunun işaretleri.
- Fare hareketi boyunca her ara karede özgün cyan/beyaz imleç piksel imzasının varlığı; durağan cursor/masaüstü, dock hover, tekrarlı dock giriş-çıkışı, açık Start menüsü, File Manager ve pencere sürükleme bırakma sonrasında aralıklı gerçek framebuffer yakalamaları.
- Start menüsünde aynı uygulama kartı üzerinde tekrarlanan pointer hareketinin tüm sahneyi çizmeden save-under fast path kullandığının seri log işaretiyle doğrulanması.
- Eş framebuffer çiftlerinin RGB pikselleri karşılaştırılır; görünür RTC metin alanı saat değişebildiğinden karşılaştırmadan çıkarılır. Farklı başka pikseller test hatasıdır.
- Start menüsü power kontrollerinin görünmesi, her iki onay ekranının açılması/iptali, ardından 1280×720'de UEFI `SHUTDOWN` ve 1024×768'de `COLD` ResetSystem talebinin seri kayıt marker'ları.

Framebuffer testleri clip sınırlarının dışına yazılmadığını, QEMU açılış testleri ise 512 MB ve 1024 MB yapılandırmalarını doğrular. UEFI ResetSystem Boot Services sonrasında geri dönerse kernel bu durumu hata olarak loglar ve Start menüsünde gösterir. QEMU seri marker'ı isteğin UEFI API'sine ulaştığını doğrular; gerçek hardware shutdown/restart, monitörde tarama kaynaklı tearing/flicker ölçümü veya fiziksel dizüstü donanımı doğrulaması değildir.

## MVP 0.3.6 ek QMP kapsamı

CI QMP senaryosu dosya önizlemesinden düzenleme kipine geçişi, Enter ile satır eklemeyi, kaydetmeyi, Çöp Kutusu klasörüne gezinmeyi, geri yüklemeyi ve terminalde çok kelimeli `write` ile `trash` / `restore` / `empty-trash` komutlarını dener. Bu testler RAMFS ve QEMU emülasyon davranışını doğrular; fiziksel Wi-Fi, pil, CPU telemetrisi, kullanıcı hesabı veya profil fotoğrafı akışını doğrulamaz.

## Sürüm sınırları

- Masaüstü Dosya Yöneticisi 48 giriş, isim başına 32 UTF-8 baytı ve dosya başına 256 bayt içerik ile sınırlı geçici RAMFS kullanır; masaüstü dosyaları yeniden başlatmada kaybolur. Ayrı olarak platform-core içinde FAT32 512-byte sector ve root 8.3 file read/create host testleri vardır; bu, kalıcı File Manager entegrasyonu veya reboot persistence testi değildir. QEMU ATA PIO testi yalnızca ayrı 64 MB IDE diskinden sector 0 okur.
- Wi-Fi, ses ve pil simgeleri görsel göstergelerdir; aygıt sürücüsü veya gerçek donanım durumu değildir.
- Masaüstü 0.3.4 tasarımı sahte ağ/ses/pil ikonları göstermez; bunlar sürücüsüz bilgilerdir.
- Girdi yolu PS/2 polling'dir. USB HID, I2C HID ve fiziksel dizüstü klavyesi/touchpad doğrulaması yoktur.
- RTC CMOS üzerinden okunur. Ağ saat eşitlemesi, saat dilimi arayüzü ve scheduler yoktur.
- Inter atlası ASCII ve Türkçe karakterleri kapsar; diğer Unicode karakterler bitmap fallback kullanabilir.
- Grafikler GOP framebuffer'a CPU yazımıdır; GPU hızlandırması veya compositor yoktur.

QEMU testleri fiziksel Acer donanım desteğini, USB HID uyumluluğunu veya kalıcı depolamayı kanıtlamaz. Yerel Windows QEMU testi ayrıca çalıştırılmalı; fiziksel donanım testi ayrıca yapılmalıdır.
Türkçe Windows 11 QEMU yönergesi için [INSTALL-WINDOWS.md](INSTALL-WINDOWS.md) dosyasına bakın.

## MVP 0.3.2 update-tooling doğrulaması

.github/workflows/update-tooling.yml, mvp/** push, main hedefli pull request ve manuel çalıştırmada Windows runner kullanır. Workflow UEFI bootloader/kernel'i derler, PowerShell syntax tree ve manifest/payload/SHA-256 doğrulamalarını çalıştırır ve test artifact'larını yükler. Bu CI testi USB'ye yazmaz, gerçek Secure Boot MOK anahtarı kullanmaz ve fiziksel USB üzerinde güncelleme/boot kanıtı değildir.


## Kalıcı veri günlüğü test kapsamı

Platform-core testleri etiketlenmemiş FAT32 hacmini reddeder, iki banka arasında yeni nesil kaydı seçer, ayrı kayıt yuvalarını birbirinden yalıtır ve depoyu aynı block-device üzerinde yeniden bağlayarak veriyi tekrar okur. QEMU CI testi ayrı ve silinebilir 64 MiB test diski oluşturur, FAT32 biçiminde `YVANO DATA` etiketiyle hazırlar, ilk açılışta kayıt oluşturur ve aynı diski koruyarak ikinci kez başlatıp açılış sayacının 2 olduğunu doğrular. Fiziksel laptop diski bu teste bağlanmaz.

Gerçek donanım kapsamı halen legacy primary IDE LBA28 PIO ile sınırlıdır. NVMe/AHCI kullanan modern dizüstü dahili depolamasında bu sürücü otomatik çalışmaz.
