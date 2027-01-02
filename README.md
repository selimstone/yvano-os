# YVANO OS

![YVANO OS - Custom Dock and Application Icons](icons.png)

<p align="center">
  <strong>Rust ile sıfırdan geliştirilen, x86-64 UEFI tabanlı deneysel masaüstü işletim sistemi.</strong>
</p>

<p align="center">
  <a href="https://github.com/selimstone/yvano-os/actions/workflows/ci.yml">
    <img alt="MVP 0.3.6 CI" src="https://github.com/selimstone/yvano-os/actions/workflows/ci.yml/badge.svg?branch=mvp%2F0.3.6">
  </a>
  <a href="https://github.com/selimstone/yvano-os/actions/workflows/update-tooling.yml">
    <img alt="Update Tooling" src="https://github.com/selimstone/yvano-os/actions/workflows/update-tooling.yml/badge.svg?branch=mvp%2F0.3.6">
  </a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust">
  <img alt="Target" src="https://img.shields.io/badge/Target-x86__64--unknown--uefi-blue">
  <img alt="Kernel" src="https://img.shields.io/badge/Kernel-no__std-6478d0">
  <img alt="Version" src="https://img.shields.io/badge/MVP-0.3.6-6478d0">
  <img alt="License" src="https://img.shields.io/badge/License-MIT-green">
</p>

YVANO OS; bootloader, kernel, grafik katmanı, girdi yolu ve temel masaüstü deneyimini Rust ile bir araya getiren bağımsız bir işletim sistemi araştırma projesidir. UEFI üzerinden başlar, GOP framebuffer üzerinde kendi masaüstünü çizer ve temel kullanıcı etkileşimlerini firmware servislerinden bağımsız çalışan bir kernel içinde işler.

Bu README, projenin **MVP 0.3.6 geliştirme dalını** belgelemektedir.

> **Proje durumu:** YVANO OS deneysel bir MVP prototipidir; günlük kullanım için tamamlanmış bir işletim sistemi değildir. Dosya Yöneticisi verileri, yalnızca ayrıca hazırlanmış FAT32 etiketi `YVANO DATA` olan ve desteklenen legacy primary IDE LBA28 aygıtında sınırlı bir snapshot deposuna yazılabilir. Bu, genel disk/volume desteği değildir. USB HID, AHCI/NVMe/USB depolama, gerçek Wi-Fi, pil telemetrisi ve GPU hızlandırması henüz yoktur. Hesap kaydı veri modeli platform-core içinde bulunsa da ilk açılış, oturum açma ve profil yükleme arayüzüne bağlı değildir. Bu dal, main'e birleştirilmiş veya resmî Release yayımlanmış kabul edilmemelidir.

---

## İçindekiler

- [MVP 0.3.6](#mvp-035)
- [Öne çıkan özellikler](#öne-çıkan-özellikler)
- [Masaüstü deneyimi](#masaüstü-deneyimi)
- [Grafik ve imleç mimarisi](#grafik-ve-imleç-mimarisi)
- [Duvar kâğıdı ve güç işlemleri](#duvar-kâğıdı-ve-güç-işlemleri)
- [Teknik mimari](#teknik-mimari)
- [Hızlı başlangıç](#hızlı-başlangıç)
- [Test ve doğrulama](#test-ve-doğrulama)
- [Bilinen sınırlar](#bilinen-sınırlar)
- [Proje yapısı](#proje-yapısı)
- [Sürüm geçmişi](#sürüm-geçmişi)
- [Katkı ve lisans](#katkı-ve-lisans)

## MVP 0.3.6

MVP 0.3.6; masaüstü çizim ve etkileşimlerini, RAMFS dosya iş akışını, ayrılmış `YVANO DATA` hacmi için sınırlı kalıcı snapshot desteğini ve platform-core hesap kaydı temelini geliştirir.

### Bu dalda öne çıkan değişiklikler

| Alan | MVP 0.3.6 kapsamı |
|---|---|
| İmleç çizimi | `kernel/assets/cursors/w11-light` içindeki W11 Cursor Light Free `.cur` varlıkları (Jepri Creations, atıf dosyasına bakın) |
| Yeniden çizim | Eski ve yeni imleç konumları ile değişen UI bölgelerini damage-region sistemi üzerinden yenileme |
| Katman sırası | Sahne arka tamponda hazırlanır, imleç en üste eklenip tek kopyada ekrana aktarılır |
| Dock ve Başlat menüsü | Pointer hareketinde gereksiz geniş alan yenilemelerini azaltan hedef odaklı invalidation yolları |
| Duvar kâğıdı | Dört yerleşik tema ve seçim bilgisini UEFI NVRAM değişkeninde saklama |
| Yeniden başlatma | UEFI COLD ResetSystem isteği geri dönerse x86 chipset reset ve 8042 reset darbesini yedek yol olarak deneme |
| QEMU girdisi | Emüle PS/2 klavye/fare olaylarıyla masaüstü etkileşim ve framebuffer regresyon senaryoları |

Bu değişiklikler, masaüstü çiziminin ve etkileşimlerin kapsamını genişletir; tek başına gerçek donanım uyumluluğu veya her firmware üzerinde güç işlemlerinin başarı garantisi anlamına gelmez.

## MVP 0.3.6 — Dosya iş akışı ve sınırlı kalıcılık

MVP 0.3.6, masaüstü dosya kullanımını genişletir ve belirli bir veri hacmi bulunduğunda dosya yöneticisi snapshot'larını yeniden başlatmalar arasında koruyabilir:

- Dosya ve klasörler doğrudan silinmek yerine **Çöp Kutusu** alanına taşınabilir; özgün klasörlerine geri alınabilir veya kalıcı silinebilir.
- Yerleşik TXT editörü en fazla 256 baytlık RAMFS içeriğini çok satırlı düzenler ve kaydeder.
- Terminalde `write <dosya> <metin...>`, `trash`, `restore` ve `empty-trash` komutları bulunur.
- RAMFS kapasitesi 48 girdidir; adlar 32 UTF-8 bayt, dosya içeriği 256 bayt ile sınırlıdır.
- Kernel, yalnızca FAT32 volume label değeri tam olarak `YVANO DATA` olan ayrılmış bir hacmi kabul eder. Desteklenen legacy primary IDE LBA28 PIO yolunda dosya sistemi snapshot'ları özel kalıcı kayıt deposuna yazılır ve açılışta doğrulanarak geri yüklenir. Hacim yoksa veya etiketi eşleşmiyorsa RAMFS oturumluk kalır; disk otomatik biçimlendirilmez.
- Kalıcı kayıt deposu 16 slot ve iki bankalı 32 KiB dosyalar kullanır. Bu yapı önceki doğrulanmış kaydı korumayı hedefler; FAT32 güç kesintisine karşı tam atomik değildir.
- Platform-core içinde sınırlandırılmış `AccountRecord` veri modeli vardır: parola olmadan veya PBKDF2-HMAC-SHA256 doğrulayıcısıyla kayıt ve 8 KiB'a kadar avatar verisi tutabilir. Tuz değeri dışarıdan entropy kaynağıyla verilmelidir. İlk açılış hesap ekranı, login/session akışı ve profil resmi seçimi henüz bu API'ye bağlı değildir.
- Dosya Yöneticisi, TXT, klasör, Çöp Kutusu, Terminal ve donanım durumları için ikon varlıkları eklendi; Wi-Fi/pil ikonları gerçek donanım işlevi olduğunu göstermez.

**Henüz tamamlanmayanlar:** Gerçek Wi-Fi sürücüsü, ACPI/EC pil-şarj telemetrisi, CPU kullanım yüzdesi, USB HID/USB depolama, AHCI/NVMe, genel amaçlı volume manager, ilk açılış/login UI'sı ve profil fotoğrafı yükleme akışı. QEMU e1000 yalnızca emüle Ethernet yoludur; Wi-Fi değildir. Fiziksel laptop testi yapılmamıştır.

## Öne çıkan özellikler

| Bileşen | Açıklama |
|---|---|
| UEFI açılışı | Ayrı Rust UEFI bootloader ve kernel imajı |
| Kernel | x86-64 hedefli, no_std Rust kernel |
| Grafik | UEFI GOP framebuffer üzerinde CPU tabanlı çizim |
| Masaüstü | Koyu tema, katmanlı duvar kâğıdı, merkez dock ve Başlat menüsü |
| Pencere yöneticisi | Odaklama, z-sırası, taşıma, boyutlandırma, küçültme, büyütme/geri yükleme ve kapatma |
| Girdi | i8042 / PS/2 polling üzerinden klavye ve fare |
| İmleç | Önceki `.cur` imleç seti; arka tampon üzerinden titremesiz çizim |
| Kişiselleştirme | Dört duvar kâğıdı seçeneği; seçim UEFI NVRAM'de saklanır |
| Yerleşik uygulamalar | Dosya Yöneticisi, Terminal, Sistem Bilgisi ve Ayarlar |
| Dosya sistemi | 48 girdili RAMFS; uygun `YVANO DATA` hacminde opsiyonel kalıcı snapshot |
| Tipografi | Inter ve DejaVu Sans Mono gliflerinin boot öncesinde rasterize edilmesi |
| Platform altyapısı | PCI keşfi, QEMU e1000 ağ yolu, ATA PIO ve sınırlı FAT32 algoritmaları |
| Önyükleme güvenliği | CI içinde shim, MOK ve imzalı EFI imajlarıyla izole Secure Boot senaryosu |

## Masaüstü deneyimi

YVANO masaüstü, koyu grafit ve mavi tonlarına dayalı bir arayüz kullanır. Uygulama başlatıcısı ve temel uygulamalar ekranın alt-orta bölümündeki dock üzerinden erişilebilir. Başlat menüsü uygulama kartları ve klavyeyle kullanılabilen bir arama alanı sunar.

### Dock ve Başlat menüsü

- Dock üzerinde Başlat düğmesi ve yerleşik uygulama kısayolları bulunur.
- Başlat menüsü Files, System Info, Settings ve Terminal uygulamalarını listeler.
- Arama alanı klavye girdisini, geri silmeyi ve eşleşen uygulamanın Enter ile açılmasını destekler.
- Güç işlemleri için onay adımı gösterilir.

### Pencere yönetimi

- Pencereler odaklanabilir ve z-sırasına göre çizilir.
- Başlık çubuğu üzerinden pencere taşıma ve boyutlandırma desteklenir.
- Kapatma, küçültme, büyütme ve eski boyuta döndürme kontrolleri bulunur.
- Pencere taşınırken açığa çıkan alanların yeniden çizimi damage-region mekanizmasına katılır.

### Yerleşik uygulamalar

**Dosya Yöneticisi**
- Home, Belgeler ve Projeler gibi RAMFS alanları arasında gezinir.
- Dosya/klasör oluşturma, önizleme, kopyalama, yeniden adlandırma, Çöp Kutusu ve geri yükleme akışlarını sunar.
- Uygun `YVANO DATA` veri hacmi bağlıysa RAMFS snapshot'ı yeniden başlatmalar arasında korunur; aksi durumda içerik geçicidir.

**Terminal**
- Yerleşik komutlar: help, clear, about, status, ls, pwd, cd, cat, mkdir, touch, write, cp, mv ve rm.
- Komutlar sınırlı RAMFS üzerinde çalışır; genel amaçlı süreç başlatma veya harici program çalıştırma yoktur.

**Sistem Bilgisi**
- Kernel'in bildirdiği framebuffer, girdi ve platform durumunu gösterir.

**Ayarlar**
- Dört yerleşik duvar kâğıdından birini seçmeye izin verir.
- Seçim UEFI NVRAM'e kaydedilir; kayıt hatası arayüzde ve seri tanı çıktısında bildirilir.
- Diğer donanım ayarları için genel bir ayar servisi henüz yoktur.

## Grafik ve imleç mimarisi

Grafik katmanı, UEFI Graphics Output Protocol tarafından sağlanan framebuffer adresi ve mod bilgisiyle çalışır. GOP bilgileri Boot Services kapanmadan önce alınır; sonrasında kernel doğrudan framebuffer belleğine CPU yazımları yapar.

MVP 0.3.6'te çizim ve pointer yenilemesi şu prensiplerle düzenlenmiştir:

1. **Damage region:** Değişen alanlar dikdörtgen bölgeler olarak işaretlenir. İmlecin eski ve yeni sınırları da bu sürece katılır.
2. **Katmanlı yeniden oluşturma:** Hasarlı alan, arka plan ve ilgili masaüstü/pencere katmanları üzerinden yeniden çizilir.
3. **İmlecin son katmanda çizilmesi:** UI yenilemesi tamamlandıktan sonra imleç yeniden çizilir; bu, imlecin dock veya menü çiziminin altında kalmasını önlemeyi amaçlar.
4. **Hedef odaklı invalidation:** Start menüsü ve dock üzerindeki pointer hareketlerinde, yalnızca değişen hedeflerin alanları yenilenebildiğinde tam yüzey çiziminden kaçınılır.

İmleç şekilleri harici .cur veya .ani dosyalarına bağlı değildir; kaynak kodda geometrik/piksel biçiminde tanımlanır. Temel görsel dil koyu dış hat, açık gövde ve cyan vurgu renginden oluşur. Kaynakta ok, el, metin, boyutlandırma ve ek pointer durumları için şekil tanımları bulunur; tüm durumların masaüstünün her noktasında etkin olması garanti edilmez.

### Font sistemi

- **Inter:** Arayüz metinleri için 12 ve 18 piksel boyutlarında önceden rasterize edilen glifler.
- **DejaVu Sans Mono:** Terminal için 16 piksel monospace glif atlası.
- ASCII karakterleri ve Türkçe alfabenin temel özel harfleri sabit boyutlu cache içinde tutulur.
- Font parse ve rasterization işlemleri UEFI Boot Services kapanmadan önce yapılır; çalışma zamanında glifler sabit önbellekten okunur.

Bu yapı tam Unicode kapsamı veya serbest font yükleme sistemi değildir.

## Duvar kâğıdı ve güç işlemleri

### Duvar kâğıdı seçenekleri

Ayarlar ekranında dört yerleşik seçenek bulunur:

- Grafit Mavi
- Kuzey Işıkları
- Gün Batımı
- Çam Ormanı

Duvar kâğıtları prosedürel gradyan ve katmanlı dağ sırtlarıyla çizilir. Seçim, özel bir UEFI NVRAM değişkenine bir kimlik değeri olarak kaydedilir. Kernel açılış sırasında bu değişkeni okumayı dener; değişken yoksa varsayılan seçenek kullanılır. Bozuk veya okunamayan değişken durumları hata olarak ele alınır.

QEMU'da seçim bilgisinin oturumlar arasında korunabilmesi için **scripts/run-qemu.ps1**, **build/OVMF_VARS.fd** dosyası mevcutsa onu yeniden kullanır. Firmware değişkenlerini sıfırlamak gerektiğinde QEMU kapalıyken bu dosya silinip betik yeniden çalıştırılabilir.

### Kapatma ve yeniden başlatma

- Kapatma isteği UEFI ResetSystem'in SHUTDOWN türüyle gönderilir.
- Yeniden başlatma isteği UEFI ResetSystem'in COLD türüyle gönderilir.
- COLD reset çağrısı geri dönerse x86 CF9 chipset reset ve son çare olarak 8042 reset darbesi denenir.

Firmware veya chipset'in güç kontrol davranışı platforma bağlıdır. QEMU testinin reset isteği yoluna ulaşması, fiziksel bilgisayarda yeniden başlatmanın doğrulandığı anlamına gelmez. Gerçek donanım ve firmware üzerinde ayrıca test edilmelidir.

## Hardware Core ve firmware keşfi

- UEFI yapılandırma tablosundan ACPI RSDP ile RSDT/XSDT kök tabloları okunur; tablo uzunlukları ve checksum değerleri sınırlandırılmış parser'larla doğrulanır.
- MCFG bölgeleri üzerinden PCIe ECAM tercih edilir; segment 0 için uygun MCFG yoksa x86 PCI Configuration Mechanism #1 yedek olarak kullanılır.
- MADT işlemci/APIC topolojisi metadata olarak ayrıştırılır. Bu sürüm AML çalıştırmaz, APIC/interrupt routing başlatmaz ve ACPI güç yönetimi sağlamaz.
- 128 girdili PCI envanteri bilinmeyen aygıtları kaybetmeden saklar. Sürücü adayı seçimi tam vendor/device/class allowlist'iyle yapılır; keşif katmanı BAR veya command register yazmaz.
- ECAM erişimi şu an firmware'in fiziksel MMIO adresinin kernel tarafından doğrudan erişilebilir/identity-mapped olmasını varsayar. Genel sanal bellek yöneticisi ve IOMMU/DMA izolasyonu henüz bulunmaz.

## Teknik mimari

| Katman | Teknoloji / uygulama |
|---|---|
| Mimari | x86-64 |
| Firmware arayüzü | UEFI |
| Derleme hedefi | x86_64-unknown-uefi |
| Dil | Rust, 2024 Edition |
| Kernel | no_std |
| Bootloader | Ayrı Rust UEFI uygulaması |
| Grafik | GOP framebuffer, CPU çizimi, damage-region yenilemesi |
| Font | fontdue ile önceden rasterize edilen Inter ve DejaVu Sans Mono |
| Girdi | i8042 / PS/2 polling |
| Bellek temeli | UEFI bellek haritasından sınırlı 4 KiB fiziksel frame allocator |
| Tanılama | COM1 seri port |
| Sanallaştırma | QEMU + OVMF |
| Platform kitaplığı | yvano-platform-core no_std crate'i |

### Platform-core

**crates/platform-core**, kernel ve diğer bileşenlerin kullanabildiği donanımdan bağımsız algoritmaları içerir. Mevcut kapsamda blok aygıtı sınır kontrolleri, GPT/MBR metadata ayrıştırma, FAT32 root 8.3 dosya işlemleri, Ethernet/IPv4/UDP/TCP yapı taşları, DHCP/ARP/DNS, SHA-256, manifest doğrulama ve A/B boot-control kayıt mantığı bulunur.

Kernel tarafında ayrıca QEMU'nun Intel 82540EM e1000 emülasyonu için MMIO ağ yolu ve legacy primary IDE LBA28 ATA PIO yolu vardır. Bunlar belirli emüle aygıtlar üzerinde geliştirilen altyapılardır; genel modern donanım desteği anlamına gelmez.

## Hızlı başlangıç

### Gereksinimler

- Windows 11 x86-64
- Git
- Rust stable ve rustup
- x86_64-unknown-uefi Rust hedefi
- rustfmt ve Clippy bileşenleri
- QEMU ve OVMF / EDK II UEFI firmware
- Windows QEMU betiğinin varsayılan yolları için MSYS2 UCRT64 kurulumu

Rust hedefini ve kalite araçlarını yükleyin:

~~~powershell
rustup toolchain install stable
rustup default stable
rustup target add x86_64-unknown-uefi
rustup component add rustfmt clippy
~~~

### MVP 0.3.6 dalını klonlama

~~~powershell
git clone --branch mvp/0.3.6 --single-branch https://github.com/selimstone/yvano-os.git
Set-Location yvano-os
~~~

### Derleme

Depo kökünde:

~~~powershell
.\scripts\build.ps1
~~~

Başarılı derlemede UEFI medya dizini aşağıdaki yapıyı üretir:

~~~text
build/
└── esp/
    └── EFI/
        └── BOOT/
            ├── BOOTX64.EFI
            └── YVANO.EFI
~~~

- **BOOTX64.EFI:** YVANO UEFI bootloader.
- **YVANO.EFI:** Bootloader tarafından yüklenen kernel imajı.

### QEMU ile çalıştırma

~~~powershell
.\scripts\run-qemu.ps1
~~~

İsteğe bağlı olarak sanal belleği 1024 MiB yapabilirsiniz:

~~~powershell
.\scripts\run-qemu.ps1 -MemoryMB 1024
~~~

Betik varsayılan olarak 512 MiB RAM, bir sanal CPU ve 1280×720 ekran hedefi kullanır. Depo içindeki **build/esp** dizini sanal medya olarak bağlanır; Windows ana diski QEMU'ya eklenmez. Test amacıyla ayrı, geçici bir 64 MiB IDE diski oluşturulur.

QEMU başlatıcısı firmware değişken dosyasını ilk çalıştırmada oluşturur, sonraki çalıştırmalarda mevcut dosyayı korur. Bu sayede UEFI NVRAM değerleri QEMU oturumları arasında saklanabilir.

Daha ayrıntılı kurulum ve sorun giderme bilgileri için [Windows kurulum rehberine](docs/INSTALL-WINDOWS.md) ve [derleme rehberine](BUILD.md) bakın.

## Test ve doğrulama

Temel yerel kontroller:

~~~powershell
cargo fmt --all -- --check
cargo test --locked -p yvano-platform-core
cargo clippy --locked --workspace --target x86_64-unknown-uefi -- -D warnings
cargo check --locked --workspace --target x86_64-unknown-uefi
cargo build --locked --release --workspace --target x86_64-unknown-uefi
~~~

GitHub Actions CI iş akışı, dal push ve pull request'lerinde aşağıdaki alanları kapsar:

- Rust format kontrolü, platform-core host testleri, Clippy ve UEFI release derlemesi.
- QEMU + OVMF altında normal UEFI açılışı ve 1024 MiB bellek yapılandırması.
- İzole OVMF değişken deposunda Microsoft imzalı shim, MOK kaydı ve MOK imzalı YVANO EFI imajlarıyla Secure Boot açılış senaryosu.
- QEMU QMP üzerinden emüle PS/2 fare/klavye olaylarıyla dock, Başlat menüsü, arama, pencere kontrolleri, pencere taşıma/boyutlandırma, Dosya Yöneticisi ve Terminal etkileşimleri.
- 1280×720 ve 1024×768 framebuffer çözünürlüklerinde imleç görünürlüğü, durağan kare karşılaştırmaları ve etkileşim sonrası görüntü kararlılığı kontrolleri.
- QEMU ekran görüntülerinin CI artifact olarak saklanması.
- Windows PowerShell build betiğinin CI üzerinde çalıştırılması.

CI tanımları test senaryolarının kapsamını gösterir; her yeni commit'in başarılı olduğunu tek başına kanıtlamaz. Güncel başarı/başarısızlık durumu için [GitHub Actions](https://github.com/selimstone/yvano-os/actions) sonuçlarına bakın.

**Doğrulama sınırı:** QEMU/OVMF testleri emüle firmware, framebuffer ve PS/2 aygıt davranışını kapsar. Gerçek dizüstü bilgisayarda USB HID, touchpad, Wi-Fi, NVMe, fiziksel USB önyüklemesi, monitör davranışı veya donanım güç yönetimini kanıtlamaz. Yeniden başlatma ve NVRAM kalıcılığı gerçek donanım üzerinde ayrıca doğrulanmalıdır.

Ayrıntılı kapsam: [Test Rehberi](docs/TESTING.md), [Grafik Katmanı](docs/GRAPHICS.md), [Etkileşimli Masaüstü](docs/INTERACTIVE-DESKTOP.md) ve [MVP 0.3.6 Durum Raporu](docs/MVP-0.3.6-STATUS.md).

## Bilinen sınırlar

YVANO OS henüz genel amaçlı bir masaüstü işletim sistemi değildir. Başlıca sınırlamalar:

- **Kalıcı kullanıcı dosya sistemi yok:** Dosya Yöneticisi ve Terminal en fazla 32 giriş, 32 UTF-8 baytlık adlar ve dosya başına 256 bayt içerik sınırlarına sahip geçici RAMFS kullanır. Veriler yeniden başlatmada kaybolur.
- **FAT32 masaüstüne bağlı değil:** Platform-core içindeki FAT32 algoritmaları sınırlı root 8.3 işlemleridir; Dosya Yöneticisi için kalıcı disk desteği değildir.
- **Modern depolama sürücüleri yok:** AHCI, NVMe ve USB Mass Storage sürücüleri henüz bulunmaz. ATA PIO yolu legacy primary IDE LBA28 ile sınırlıdır.
- **USB ve dahili laptop girdisi yok:** Masaüstü i8042/PS/2 polling kullanır. USB HID ve I²C HID sürücüleri bulunmaz.
- **Genel ağ desteği yok:** QEMU e1000 yolu emüle Intel 82540EM aygıtı için hazırlanmıştır. Fiziksel Wi-Fi/NIC sürücüleri, TLS/HTTPS ve genel internet istemcisi yoktur.
- **GPU hızlandırması yok:** Grafik çıktısı GOP framebuffer'a CPU yazımıyla üretilir. GPU sürücüsü, donanımsal compositor, vsync/page flipping veya genel GPU hızlandırması yoktur.
- **Tam sanal bellek ve süreç modeli yok:** Genel amaçlı page-table yöneticisi, scheduler ve kullanıcı alanı süreç modeli tamamlanmamıştır.
- **Sınırlı font kapsamı:** Font atlasları ASCII ve Türkçe karakterlerin seçili kümesini kapsar; tam Unicode desteği yoktur.
- **Ayarlar sınırlı:** Duvar kâğıdı seçimi dışındaki donanım ayarları, kullanıcı hesabı ve oturum kilitleme uygulanmamıştır.
- **Donanım doğrulaması sınırlı:** QEMU/OVMF testleri fiziksel cihaz uyumluluğu yerine geçmez.

## Proje yapısı

~~~text
yvano-os/
├── bootloader/          # UEFI bootloader
├── kernel/              # no_std kernel ve masaüstü
│   ├── assets/fonts/    # Inter ve DejaVu Sans Mono varlıkları
│   └── src/             # Grafik, girdi, pencere ve sistem kodu
├── crates/
│   ├── boot-info/       # Boot bilgisi sözleşmeleri
│   └── platform-core/   # Donanımdan bağımsız platform algoritmaları
├── scripts/             # Build, QEMU, güncelleme ve test araçları
├── update/              # Güncelleme manifest şeması
├── docs/                # Mimari, test, kurulum ve durum belgeleri
└── .github/workflows/   # CI, update tooling ve release iş akışları
~~~

## Sürüm geçmişi

| Sürüm | Önemli gelişim |
|---|---|
| **0.1.0** | İlk UEFI bootloader/kernel zinciri, UEFI Boot Services devri ve COM1 tanılaması |
| **0.2.0** | GOP framebuffer çizimi, PS/2 polling girdisi ve erken masaüstü/pencere yöneticisi |
| **0.3.0** | Inter font atlası, RTC, bildirim paneli, Türkçe Q eşlemesi ve RAMFS Dosya Yöneticisi |
| **0.3.1** | Dirty-region çizim iyileştirmeleri, hover/pencere redraw düzenlemeleri ve UEFI güç menüsü |
| **0.3.2** | Platform-core ağ/depolama algoritmaları, QEMU e1000 ve ATA PIO temeli, A/B boot-control ve Windows USB update araçları |
| **0.3.4** | 3.1 koyu masaüstü tasarımı, merkez dock, yenilenmiş Başlat menüsü ve pencere kontrolleri |
| **0.3.6** | Özgün imleç çizimleri, damage-aware pointer/UI yenilemesi, UEFI NVRAM'de saklanan dört duvar kâğıdı ve x86 cold-reset fallback'i |

Bu tablo geliştirme dallarındaki önemli kilometre taşlarını özetler. MVP 0.3.6, **mvp/0.3.6** dalında geliştirilir; **main** dalına birleştirilmiş veya bağımsız bir GitHub Release olarak yayımlanmış olduğu anlamına gelmez.

## Katkı ve lisans

Hata bildirirken mümkünse şu bilgileri ekleyin: kullanılan QEMU/OVMF sürümü veya fiziksel cihaz modeli, framebuffer çözünürlüğü, seri port çıktısı ve hatayı yeniden oluşturma adımları. QEMU'da doğrulanan bir davranışı fiziksel donanımda doğrulanmış gibi raporlamayın.

Kod [MIT Lisansı](LICENSE) altında sunulur. Üçüncü taraf font ve imleç varlıkları MIT kapsamında değildir; koşulları ilgili asset klasöründedir (imleçler: `kernel/assets/cursors/w11-light/ATTRIBUTION.txt`). YVANO ikonları projeye özgüdür (`scripts/generate-icons.py`).

---

<p align="center">
  <strong>YVANO OS</strong><br>
  <sub>Built with Rust · x86-64 · UEFI</sub>
</p>
