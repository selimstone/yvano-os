# YVANO OS

**Rust ile geliştirilen, x86-64 UEFI hedefli bağımsız işletim sistemi prototipi.**

> **Geliştirme notu:** YVANO OS, Selim Aktaş tarafından ChatGPT desteğiyle geliştirilmektedir. ChatGPT; araştırma, mimari planlama, uygulama rehberliği, dokümantasyon ve kod incelemesine katkı sağlar. Projenin yönü ve depo sahipliği proje yürütücüsüne aittir.

## MVP 0.3.4 — 3.1 koyu masaüstü

`mvp/0.3.4`, özgün YVANO OS 3.1 grafit/mavi masaüstü görünümünü, kompakt merkez dock'u, özel başlat menüsünü, sol trafik ışığı pencere düğmelerini ve Jepri Creations W11 Cursor Light Free imleç varlıklarını kullanır. Terminal, desteklenen yerleşik komutlarla geçici RAMFS üzerinde çalışır; dosyalar yeniden başlatmada korunmaz ve genel süreç çalıştırma yoktur. Settings salt okunur durum görünümüdür. Pencere yöneticisi, File Manager CRUD, bildirim merkezi, RTC ve PS/2 girdi yolu korunur.

Başlat menüsündeki **Kapat** ve **Yeniden Başlat** onay sonrası UEFI `ResetSystem` çağrısını sırasıyla `SHUTDOWN` ve `COLD` türleriyle ister. UEFI, Boot Services sonrasında bu işlemi desteklemiyorsa masaüstü başarısız isteği bildirir; QEMU kontrolü gerçek donanımın güç davranışını kanıtlamaz. RTC saniye değişimleri artık görünmeyen ekran değişikliği sayılmaz; dock yalnızca gerçek hover hedefi değişince yeniden çizilir.

İmleç kaynağı/izinleri `kernel/assets/cursors/w11-light/ATTRIBUTION.txt` içinde belgelenmiştir. Türkçe QEMU test ve Windows rehberi için [`docs/INSTALL-WINDOWS.md`](docs/INSTALL-WINDOWS.md) dosyasına bakın.

Bu sürüm UEFI üzerinden QEMU veya USB medyadan başlatılan bir işletim sistemi prototipidir; dahili diske kalıcı kurulum aracı değildir. Ayarlar ekranı salt okunurdur, ağ/ses/pil sürücüsü yoktur ve bu göstergeler gösterilmez. Fiziksel cihaz testi ayrıca yapılmalıdır.

- [MVP 0.3.4 durum ve kapsamı](docs/MVP-0.3.4-STATUS.md)
- [Kurulum ve QEMU ile başlatma](docs/INSTALLATION.md)
- [Windows 11 kurulum, QEMU ve kullanıcı testi (Türkçe)](docs/INSTALL-WINDOWS.md)
- [Test yönergeleri](docs/TESTING.md)
- [Etkileşimli masaüstü](docs/INTERACTIVE-DESKTOP.md)
- [Mimari](docs/ARCHITECTURE.md)

## Kararlı temel — MVP 0.1.0

İlk MVP, UEFI üzerinden başlatılan küçük bir bootloader ve ayrı bir Rust `no_std` kernel imajından oluşur.

- x86-64 UEFI çıkarılabilir medya açılış yolu: `EFI/BOOT/BOOTX64.EFI`
- Bootloader, aynı EFI bölümündeki `EFI/BOOT/YVANO.EFI` kernel imajını UEFI `LoadImage` / `StartImage` servisleriyle yükler ve başlatır.
- Kernel, ekrana YVANO OS açılış mesajını yazar, `ExitBootServices` çağrısıyla UEFI Boot Services sahipliğini devralır ve COM1 seri porta doğrulama çıktısı verir.
- Kernel, scheduler bulunmadığından kararlı bir `hlt` döngüsünde bekler.

**Bu sürüm masaüstü sistemi veya kalıcı disk kurulum aracı değildir.** Kernel, MVP'de UEFI PE/COFF imajı olarak paketlenir; ELF yükleyici, bellek yöneticisi, sürücüler, dosya sistemi ve kullanıcı alanı henüz yoktur.

## MVP 0.2.0 — birleştirilmiş temel

`mvp/0.2.0` dalı GOP framebuffer üzerinde çalışan erken bir masaüstü kabuğu ve QEMU için i8042/PS/2 polling girdi yolu içerir. Masaüstünde uygulama kartları, görev çubuğu, Başlat menüsü ve Sistem Bilgisi/Ayarlar/Terminal pencereleri bulunur. Pencere yöneticisi odaklama, öne getirme, başlık çubuğundan taşıma, boyutlandırma, küçültme, görev çubuğundan geri getirme ve kapatma davranışlarını uygular. Terminal sınırlı RAM tamponuna klavye girdisi alır ve `help`, `clear`, `about`, `status` yerleşik komutlarını çalıştırır; süreç başlatma veya dosya erişimi iddia etmez.

**Doğrulama durumu:** CI; rustfmt, Clippy, UEFI derlemesi, Windows PowerShell build'i ve QEMU/OVMF kernel açılışını doğrular. Ayrı QEMU örneğinde QMP üzerinden sanal PS/2 fare/klavye olayları gönderilerek imleç hareketi, Başlat menüsü, pencere açma/taşıma/boyutlandırma/küçültme/geri getirme/kapatma, klavye metin girişi ve Terminal komut yürütmesi test edilir. Bunlar QEMU emülasyon testleridir; USB HID veya fiziksel Acer testi değildir.

Bu henüz tamamlanmış bir masaüstü işletim sistemi değildir. CPU IRQ'ları kapalıdır ve girdi polling ile okunur. PCI/xHCI/USB HID sürücüsü veya Acer dahili klavye/touchpad desteği yoktur; karakter eşlemesi geçici US düzenidir, Türkçe Q değildir. Sanal bellek, heap, CPU exception, APIC/IRQ/timer ve kalıcı dosya sistemi henüz uygulanmamıştır. Terminal metni yalnızca RAM'dedir. Dosya yöneticisi, metin editörü, kalıcı kayıt, gerçek zamanlı saat veya yeniden başlatma sonrası dosya koruma testi yoktur.
- [GOP Grafik Katmanı](docs/GRAPHICS.md)
- [Donanım sürücüsü durumu](docs/DRIVERS.md)
- [Bellek yönetimi](docs/MEMORY.md)
- [GDT, IDT ve kesmeler](docs/INTERRUPTS.md)
- [Dosya sistemi durumu](docs/FILESYSTEM.md)
- [Mimari](docs/ARCHITECTURE.md)
- [Geliştirme yol haritası](docs/ROADMAP.md)

## MVP 0.3.0 — masaüstü ve uygulama dalı

`mvp/0.3.0` dalı Inter font rasterizasyonu ve alpha-blended çizim, CMOS RTC saat/tarih alanı, bildirim paneli, Türkçe Q PS/2 klavye eşlemesi ve Dosya Yöneticisi içerir. Dosya işlemleri şu anda kalıcı disk üzerinde değil, yeniden başlatmada silinen sınırlı RAM dosya sisteminde gerçekleştirilir. Wi-Fi/ses/pil simgeleri görseldir; bu aygıt sürücüleri mevcut değildir. Dalın doğrulama durumu ve kalan sınırlar [MVP 0.3.0 durum belgesinde](docs/MVP-0.3.0-STATUS.md) yer alır.

## Secure Boot ve fiziksel cihaz testi

Standart `build.ps1` çıktısındaki YVANO bootloader ve kernel imzasız geliştirme imajlarıdır; Secure Boot açık bir bilgisayarda doğrudan başlatılmamalıdır. Secure Boot medyası için Microsoft tarafından imzalanmış Fedora shim 16.1-7 ilk aşama olarak kullanılır. Shim'in MOK Manager'ı Fedora Secure Boot CA ile imzalıdır. YVANO bootloader (`grubx64.efi`) ve kernel (`YVANO.EFI`) ise geliştirici bilgisayarında oluşturulan yerel MOK sertifikasıyla ayrı ayrı imzalanır.

CI, Secure Boot açık OVMF/QEMU ortamında shim → imzalı YVANO bootloader → imzalı kernel zincirini test eder. CI anahtarı yalnızca izole sanal makinede kullanılır; indirilebilir Secure Boot şablonuna veya depoya eklenmez. Gerçek bilgisayarda hazırlık için [USB kurulum yönergesini](docs/INSTALLATION.md) ve [Secure Boot teknik notunu](docs/SECURE-BOOT.md) izleyin.

**Güvenlik sınırları:** Secure Boot kapatılmaz; PK/KEK/db/dbx platform güven veritabanları değiştirilmez; Windows Boot Manager veya dahili EFI System Partition'a dokunulmaz. MOK Manager'da kullanıcı tarafından onaylanan kayıt yalnızca shim'in MOK listesine YVANO sertifikasını ekler; bu işlem platform PK/KEK/db/dbx anahtarlarını değiştirmez. Özel imza anahtarı bilgisayarda parola korumalı PFX olarak saklanır ve USB'ye kopyalanmaz.

QEMU doğrulaması fiziksel Acer klavye/touchpad uyumluluğunu kanıtlamaz. Mevcut girdi yolu PS/2 polling'dir; USB HID sürücüsü henüz yoktur.


Windows PowerShell'de depo kökünden:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

Ayrıntılar:
- [BUILD.md](BUILD.md) — Windows derleme ve QEMU
- [docs/TESTING.md](docs/TESTING.md) — test kapsamı
- [docs/INSTALLATION.md](docs/INSTALLATION.md) — USB üzerinden güvenli deneme
- [CHANGELOG.md](CHANGELOG.md) — sürüm notları

## Güncelleme altyapısı — MVP 0.3.2 geliştirme aşaması

mvp/0.3.2 dalı, gelecekteki sürüm dağıtımı için temel güncelleme araçlarını ekler: sürüm manifestosu ve SHA-256 metadata üretimi, GitHub Release paketleme/attestation akışı ve mevcut YVANO UEFI USB medyasını Windows üzerinden güncelleyen PowerShell aracı.

**Önemli sınır:** Bu, henüz YVANO masaüstünün içinden çalışan otomatik güncelleme ekranı değildir. Kernel'de QEMU ile doğrulanmış e1000 MMIO + DHCP/ARP/DNS ağ yolu, primary IDE ATA PIO block-device ve sınırlı FAT32 root 8.3 file read/create desteği vardır; bu fiziksel laptop Wi-Fi/NVMe/USB depolama desteği anlamına gelmez. TLS/HTTPS sertifika doğrulaması, GitHub Release/asset indirme, OS içi artifact attestation doğrulaması, Slot B payload staging ve Settings update service henüz tamamlanmadı. Şu anki kullanılabilir güncelleme yolu Windows ana makinesinden FAT32 YVANO USB medyasını host-side updater ile güncellemektir. Ayarlar penceresi bilgi amaçlı kalır; sahte bir Güncelle düğmesi sunulmaz.

- [Güncelleme mimarisi ve mevcut sınırlar](docs/UPDATE-SYSTEM.md)
- [Sürüm oluşturma ve GitHub Release rehberi](docs/UPDATE-RELEASES.md)
- [Güvenlik, attestation ve kurtarma](docs/UPDATE-SECURITY.md)
- [3.1 ile entegrasyon notları](docs/UPDATE-INTEGRATION-0.3.1.md)

Yerel paket hazırlama: önce .\scripts\build.ps1, ardından .\scripts\New-UpdatePackage.ps1 -Version 0.3.2 ve .\scripts\Test-UpdatePackage.ps1 -Version 0.3.2 komutlarını çalıştırın. Mevcut USB güncelleme adımları [USB kurulum/bakım rehberinde](docs/INSTALLATION.md) açıklanır. Yeni Release yayımlanmadan USB güncelleyici kullanılabilir bir hedef sürüm bulamaz.


## Mimari

| Katman | Mevcut uygulama |
|---|---|
| Firmware | x86-64 UEFI |
| Bootloader | Rust `no_std` UEFI uygulaması |
| Kernel | Rust `no_std` UEFI PE/COFF kernel imajı |
| Ekran | GOP framebuffer CPU çizimi; Inter UI ve DejaVu Sans Mono terminal atlası; anti-aliased şekiller ve alpha blending |
| CPU tabloları | Ring-0 GDT ve fail-safe IDT; kesmeler devre dışı |
| Bellek | UEFI conventional memory haritasından sınırlı 4 KiB fiziksel frame allocator; sanal eşleme/heap yok; masaüstü bileşenleri sabit kapasiteli RAM kullanır |
| Tanılama | COM1 seri port |
| Sanal makine | QEMU + OVMF |

## Güvenlik

YVANO MVP dahili diske, Windows bölümlerine, EFI System Partition'a veya önyükleme kayıtlarına yazmaz. USB yönergesi yalnızca FAT32 biçimli çıkarılabilir medya kullanır. USB biçimlendirme işlemi seçilen USB'deki verileri siler; dahili disk seçilmemelidir.

## Lisans

MIT. Ayrıntılar için [LICENSE](LICENSE) dosyasına bakın.
