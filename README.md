# YVANO OS

<p align="center">
  <strong>Rust ile geliştirilen, x86-64 UEFI tabanlı bağımsız işletim sistemi prototipi.</strong>
</p>

<p align="center">
  <a href="https://github.com/selimstone/yvano-os/actions/workflows/ci.yml">
    <img alt="CI" src="https://github.com/selimstone/yvano-os/actions/workflows/ci.yml/badge.svg?branch=main">
  </a>
  <a href="https://github.com/selimstone/yvano-os/actions/workflows/update-tooling.yml">
    <img alt="Update Tooling" src="https://github.com/selimstone/yvano-os/actions/workflows/update-tooling.yml/badge.svg?branch=main">
  </a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust">
  <img alt="Platform" src="https://img.shields.io/badge/Platform-x86__64%20UEFI-blue">
  <img alt="Version" src="https://img.shields.io/badge/Version-0.3.5-6478d0">
  <img alt="License" src="https://img.shields.io/badge/License-MIT-green">
</p>

YVANO OS, klasik bir masaüstü işletim sistemi deneyiminin temel bileşenlerini Rust ve no_std yaklaşımıyla, UEFI üzerinde sıfırdan geliştirmeyi amaçlayan deneysel bir işletim sistemi projesidir.

Proje; ayrı bir UEFI bootloader ve kernel, GOP framebuffer üzerinde çalışan grafik masaüstü, PS/2 klavye/fare girdisi, pencere yönetimi, yerleşik uygulamalar ve donanım altyapısına yönelik bağımsız no_std modüller içerir.

**Bu geliştirme dalı:** `mvp/0.3.5` — `main` dalı, bu çalışma birleştirilene kadar MVP 0.3.4 olarak kalır.

> YVANO OS hâlâ geliştirme aşamasında bir prototiptir. Günlük kullanım için tamamlanmış bir işletim sistemi, dahili diske kurulum aracı veya Windows yerine geçebilecek kararlı bir ürün değildir.

---

## İçindekiler

- [Öne çıkan özellikler](#öne-çıkan-özellikler)
- [Masaüstü deneyimi](#masaüstü-deneyimi)
- [Teknik mimari](#teknik-mimari)
- [Hızlı başlangıç](#hızlı-başlangıç)
- [Test ve doğrulama](#test-ve-doğrulama)
- [Güncelleme altyapısı](#güncelleme-altyapısı)
- [Sürüm geçmişi](#sürüm-geçmişi)
- [Mevcut sınırlar](#mevcut-sınırlar)
- [Proje yapısı](#proje-yapısı)
- [Katkı ve lisans](#katkı-ve-lisans)

## Öne çıkan özellikler

| Alan | Mevcut durum |
|---|---|
| Önyükleme | x86-64 UEFI bootloader ve ayrı Rust kernel imajı |
| Grafik | UEFI GOP framebuffer üzerinde CPU tabanlı çizim |
| Masaüstü | Katmanlı duvar kâğıtları, çözünürlüğe duyarlı merkez dock ve Başlat menüsü |
| Girdi | i8042 / PS/2 polling ile klavye ve fare |
| Pencere yönetimi | Odaklama, taşıma, boyutlandırma, küçültme, büyütme/geri yükleme ve kapatma |
| Uygulamalar | Dosya Yöneticisi, Terminal, Sistem Bilgisi ve Ayarlar görünümü |
| Dosya işlemleri | Geçici RAMFS üzerinde dosya/klasör oluşturma, okuma, kopyalama, yeniden adlandırma ve silme |
| Görsel katman | Inter ve DejaVu Sans Mono glif atlasları, alpha blending ve dirty-region çizimi |
| Güç kontrolleri | Başlat menüsünden UEFI kapatma ve yeniden başlatma isteği |
| Platform altyapısı | PCI keşfi, QEMU e1000 ağ yolu, ATA PIO ve sınırlı FAT32 algoritmaları |
| Güvenli önyükleme | Microsoft imzalı shim üzerinden MOK imzalı imaj zinciri; izole OVMF/QEMU CI testi |

## Masaüstü deneyimi

MVP 0.3.5, 3.1 tasarım çizgisini korurken masaüstü çizimini küçük hasar bölgeleri üzerinden birleştirir. Arayüz; koyu tema, seçilebilir katmanlı dağ silueti duvar kâğıtları ve ekran boyutuna göre yerleşen kompakt merkez dock etrafında şekillenir.

- **Dock ve Başlat menüsü:** Uygulamalar merkez dock üzerinden açılır. Başlat menüsünde uygulama kartları ve klavyeyle çalışan arama bulunur.
- **Pencere kontrolleri:** Başlık çubuğundaki kırmızı, sarı ve yeşil kontroller sırasıyla kapatma, küçültme ve büyütme/geri yükleme işlemlerine bağlıdır.
- **Fare imleci:** Ok, el, metin ve boyutlandırma imleçleri YVANO için Rust içinde sıfırdan tanımlanmış geometrik/piksel şekilleridir. Üçüncü taraf `.cur` veya `.ani` dosyası kullanılmaz. İmlecin eski ve yeni piksel alanları damage manager ile arka plandan en üst katmana yeniden çizilir; imleç en son çizilir ve save-under piksel tamponu kullanılmaz.
- **Dosya Yöneticisi:** Home, Belgeler ve Projeler alanlarında gezinme; dosya ve klasör oluşturma, önizleme, kopyalama, yeniden adlandırma ve silme işlemleri sunulur.
- **Terminal:** help, clear, about, status, ls, pwd, cd, cat, mkdir, touch, write, cp, mv ve rm gibi yerleşik komutlar desteklenir. Komutlar sınırlı RAM dosya sistemi üzerinde çalışır; harici süreç başlatılmaz.
- **Sistem Bilgisi ve Ayarlar:** Sistem Bilgisi mevcut platform durumunu gösterir. Ayarlar ekranından dört yerleşik duvar kâğıdı seçilebilir; seçim UEFI NVRAM'de saklanır. Diğer donanım ayarları için servis henüz yoktur.
- **Bildirim ve saat:** Bildirim paneli ve CMOS RTC üzerinden okunan saat/tarih masaüstüne entegredir.
- **Güç menüsü:** Yeniden başlatma önce UEFI ResetSystem'i, çağrı geri dönerse x86 uyumlu chipset reset'i ve 8042 reset darbesini dener. Kapatma UEFI ResetSystem isteğidir. Firmware ve chipset desteği gerçek donanıma bağlıdır; bu değişiklik için QEMU görsel/yeniden başlatma doğrulaması henüz yapılmamıştır.

Masaüstünün ayrıntılı kapsamı için [Etkileşimli Masaüstü](docs/INTERACTIVE-DESKTOP.md), [Grafik ve İmleç Mimarisi](docs/GRAPHICS.md) ve [MVP 0.3.5 Durum Raporu](docs/MVP-0.3.5-STATUS.md) belgelerine bakın.

## Teknik mimari

YVANO OS, firmware'in sağladığı UEFI ortamından başlayarak kendi kernel koduna geçer. Bootloader, EFI bölümündeki kernel imajını UEFI image servisleriyle yükler; kernel framebuffer ve bellek bilgilerini devraldıktan sonra UEFI Boot Services'i bırakır.

| Katman | Teknoloji / uygulama |
|---|---|
| Hedef platform | x86-64 UEFI |
| Dil | Rust, 2024 Edition |
| Kernel | no_std, UEFI PE/COFF imajı |
| Bootloader | Ayrı Rust no_std UEFI uygulaması |
| Grafik | GOP framebuffer, CPU çizimi, dirty-region güncellemeleri |
| Font | fontdue ile önceden rasterize edilen Inter ve DejaVu Sans Mono glifleri |
| Girdi | i8042 / PS/2 polling |
| Bellek temeli | UEFI bellek haritasından sınırlı 4 KiB fiziksel frame allocator |
| Platform kitaplığı | Kernel tarafından kullanılan yvano-platform-core no_std crate'i |
| Tanılama | COM1 seri port |
| Sanallaştırma testi | QEMU + OVMF |

### Platform-core ve donanım araştırmaları

crates/platform-core, kernel ile paylaşılabilen donanımdan bağımsız temel algoritmaları içerir. Bu katmanda blok aygıtı sınır kontrolleri, GPT/MBR metadata ayrıştırma, FAT32 root 8.3 dosya işlemleri, Ethernet/IPv4/UDP/TCP yapı taşları, DHCP/ARP/DNS, SHA-256, manifest doğrulama ve A/B boot-control kayıt mantığı bulunur.

Kernel entegrasyonunda ayrıca QEMU'nun Intel 82540EM e1000 emülasyonu için MMIO ağ yolu ve legacy primary IDE LBA28 ATA PIO yolu vardır. Bunlar belirli emüle aygıtlarda doğrulanan geliştirme altyapılarıdır; modern dizüstü donanımının genel olarak desteklendiği anlamına gelmez.

## Hızlı başlangıç

### Gereksinimler

- Windows 11 x86-64
- Git
- Rust stable ve rustup
- x86_64-unknown-uefi Rust hedefi
- QEMU ve OVMF / EDK II UEFI firmware (QEMU'da çalıştırmak için)
- Windows'ta önerilen ortam: MSYS2 UCRT64

Rust hedefini ve kalite araçlarını yükleyin:

~~~powershell
rustup toolchain install stable
rustup default stable
rustup target add x86_64-unknown-uefi
rustup component add rustfmt clippy
~~~

### Depoyu klonlama

~~~powershell
git clone https://github.com/selimstone/yvano-os.git
Set-Location yvano-os
~~~

### Derleme

Depo kökünde:

~~~powershell
.\scripts\build.ps1
~~~

Başarılı derlemede UEFI medya yapısı şu dosyaları içerir:

~~~text
build/
└── esp/
    └── EFI/
        └── BOOT/
            ├── BOOTX64.EFI
            └── YVANO.EFI
~~~

- BOOTX64.EFI: YVANO UEFI bootloader.
- YVANO.EFI: Bootloader'ın yüklediği kernel imajı.

### QEMU ile çalıştırma

Derleme tamamlandıktan sonra:

~~~powershell
.\scripts\run-qemu.ps1
~~~

İsteğe bağlı olarak sanal belleği 1024 MiB yapabilirsiniz:

~~~powershell
.\scripts\run-qemu.ps1 -MemoryMB 1024
~~~

Varsayılan yapılandırma 512 MiB RAM, 1 sanal CPU ve 1280×720 ekran hedefi kullanır. Betik yalnızca depo içindeki build\esp klasörünü sanal medya olarak bağlar; Windows ana diski QEMU'ya eklenmez.

Daha ayrıntılı Windows, QEMU ve sorun giderme adımları için [Windows 11 Kurulum ve Test Rehberi](docs/INSTALL-WINDOWS.md) ile [Derleme Rehberi](BUILD.md) belgelerini izleyin.

## Test ve doğrulama

GitHub Actions, kod kalitesi ve UEFI çalıştırılabilirlerinin yanında QEMU/OVMF tabanlı entegrasyon senaryoları çalıştırır.

Yerel Rust kontrolleri:

~~~powershell
cargo fmt --all -- --check
cargo test --locked -p yvano-platform-core
cargo clippy --locked --workspace --target x86_64-unknown-uefi -- -D warnings
cargo check --locked --workspace --target x86_64-unknown-uefi
cargo build --locked --release --workspace --target x86_64-unknown-uefi
~~~

CI kapsamındaki başlıca doğrulamalar:

- Platform-core için host üzerinde birim testleri.
- UEFI bootloader ve kernel derlemesi, Clippy ve format kontrolü.
- Normal OVMF açılışı, 1024 MiB bellek yapılandırması ve Secure Boot açık izole OVMF zinciri.
- QEMU QMP ile sanal PS/2 fare/klavye olayları; dock hover ve çıkış, menüler, pencere etkileşimleri, dosya işlemleri ve Terminal senaryoları.
- 1280×720 ve 1024×768 framebuffer senaryolarında imleç/dock ve masaüstü yeniden çizim regresyon kontrolleri.
- Windows PowerShell build ve güncelleme aracı doğrulama testleri.

**Önemli:** QEMU testleri emüle aygıt ve framebuffer davranışını doğrular. Gerçek bir dizüstü bilgisayarda USB HID, touchpad, Wi-Fi, NVMe, fiziksel USB önyüklemesi veya donanım kapatma/yeniden başlatma uyumluluğunu kanıtlamaz. Güncel test kapsamı ve komutlar [TESTING.md](docs/TESTING.md) içinde tutulur.

## Güncelleme altyapısı

MVP 0.3.2 geliştirme hattı, UEFI imajlarından sürüm paketi üretme ve mevcut YVANO USB medyasını Windows üzerinden güncelleme altyapısını ekler:

- Cargo workspace sürümünden UEFI medya için YVANO.VERSION işaretçisi üretimi.
- ZIP paket, sürüm manifestosu ve SHA-256 metadata oluşturma.
- GitHub Release için paketleme ve artifact attestation workflow'u.
- Windows host üzerinde çalışan Update-Usb.ps1 ve Restore-Usb.ps1 araçları.
- Secure Boot medyasında shim/MokManager dosyalarını koruma ve YVANO EFI imajlarını yerel MOK anahtarıyla yeniden imzalama.

Bu altyapı **masaüstü içinden otomatik güncelleme değildir**. Kernel içinde TLS/HTTPS ve GitHub Release indirme istemcisi, işletim sistemi içinde attestation doğrulaması, Slot B payload staging ve Settings güncelleme arayüzü tamamlanmış değildir. USB güncelleme aracı Windows ana makinesinde çalışır. Ayrıntılar: [Güncelleme Sistemi](docs/UPDATE-SYSTEM.md), [Release Rehberi](docs/UPDATE-RELEASES.md) ve [Güncelleme Güvenliği](docs/UPDATE-SECURITY.md).

## Sürüm geçmişi

| Sürüm | Önemli gelişim |
|---|---|
| **0.1.0** | İlk UEFI bootloader/kernel zinciri, UEFI Boot Services devri ve COM1 tanılaması. |
| **0.2.0** | GOP framebuffer çizimi, PS/2 polling girdisi ve erken etkileşimli masaüstü/pencere yöneticisi. |
| **0.3.0** | Inter font atlası, RTC, bildirim paneli, Türkçe Q eşlemesi ve RAMFS Dosya Yöneticisi. |
| **0.3.1** | Dirty-region/backbuffer çizim iyileştirmeleri, masaüstü hover ve pencere redraw düzenlemeleri, UEFI güç menüsü. |
| **0.3.2** | Platform-core ağ/depolama algoritmaları, QEMU e1000 ve ATA PIO temeli, A/B boot-control ve Windows host-side USB update araçları. |
| **0.3.4** | 3.1 koyu masaüstü tasarımı, merkez dock, yenilenmiş Başlat menüsü ve pencere kontrolleri. |
| **0.3.5** | YVANO'ya özel damage-aware imleç çizimi, UEFI NVRAM'de saklanan dört yerleşik duvar kâğıdı ve UEFI reset çağrısı geri döndüğünde x86 yeniden başlatma fallback'i. |

Bu tablo sürüm dallarındaki gelişimi özetler; her sürümün kapsamı ve sınırlamaları ilgili durum/test belgelerinde ayrıntılıdır.

## Mevcut sınırlar

YVANO OS prototipinin bugün desteklemediği veya tamamlamadığı başlıca alanlar:

- **Kalıcı masaüstü dosya sistemi:** Dosya Yöneticisi ve Terminal'in günlük işlemleri en fazla 32 girişli RAMFS üzerinde çalışır. Veriler yeniden başlatmada kaybolur. Platform-core FAT32 desteği yalnızca sınırlı root 8.3 dosya işlemlerini kapsar; masaüstü File Manager'a bağlanmış kalıcı depolama değildir.
- **Modern depolama:** AHCI, NVMe ve USB Mass Storage sürücüleri yoktur. ATA PIO yolu yalnızca legacy primary IDE LBA28 kapsamındadır.
- **USB ve dahili laptop girdisi:** USB HID ve I²C HID sürücüleri yoktur. Masaüstü girdisi PS/2 polling yolunu kullanır.
- **Ağ:** e1000 yolu QEMU Intel 82540EM emülasyonu için doğrulanmıştır. Fiziksel Wi-Fi/NIC sürücüleri, TLS/HTTPS ve genel amaçlı internet istemcisi yoktur.
- **Grafik hızlandırma:** Masaüstü GOP framebuffer'a CPU ile çizer. GPU sürücüsü, donanımsal compositor, vsync/page flipping veya genel amaçlı GPU hızlandırması yoktur.
- **Bellek ve işlem yönetimi:** Tam sanal bellek/page table yöneticisi, genel heap, scheduler ve kullanıcı alanı süreç modeli tamamlanmamıştır.
- **Ayarlar ve kullanıcı oturumu:** Duvar kâğıdı seçimi dışındaki Settings seçenekleri ve donanım ayarları henüz uygulanmamıştır. Kullanıcı hesabı ve oturum açma/kilitleme altyapısı yoktur.
- **Fiziksel cihaz doğrulaması:** QEMU/OVMF başarılı testleri gerçek donanım uyumluluğu yerine geçmez.

## Proje yapısı

~~~text
yvano-os/
├── bootloader/          # UEFI bootloader
├── kernel/              # no_std kernel ve masaüstü
│   ├── assets/          # Font varlıkları
│   └── src/             # Grafik, girdi, pencere ve sistem kodu
├── crates/
│   ├── boot-info/       # Boot bilgisi sözleşmeleri
│   └── platform-core/   # Donanımdan bağımsız platform algoritmaları
├── scripts/             # Build, QEMU, update ve test araçları
├── update/              # Update manifest şeması
├── docs/                # Mimari, test, kurulum ve durum belgeleri
└── .github/workflows/   # CI, update tooling ve release iş akışları
~~~

## Katkı ve lisans

Hata bildirimi veya katkı göndermeden önce ilgili sürüm kapsamını ve [test yönergelerini](docs/TESTING.md) inceleyin. Donanım desteği, güvenlik veya veri yazımı içeren değişikliklerde QEMU testinin gerçek donanım doğrulaması olmadığını açıkça belirtin.

Proje [MIT Lisansı](LICENSE) ile dağıtılır. Üçüncü taraf font varlıklarının kendi lisans/atıf koşulları ilgili asset klasörlerinde bulunur; imleç çizimleri proje içinde özgün olarak tanımlanmıştır.
