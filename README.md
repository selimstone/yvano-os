# YVANO OS

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

**Rust ile geliştirilen, x86-64 UEFI hedefli bağımsız işletim sistemi prototipi.**

> **Geliştirme notu:** YVANO OS, Selim Aktaş tarafından ChatGPT desteğiyle geliştirilmektedir. ChatGPT; araştırma, mimari planlama, uygulama rehberliği, dokümantasyon ve kod incelemesine katkı sağlar. Projenin yönü ve depo sahipliği proje yürütücüsüne aittir.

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

## MVP 0.3.1 — masaüstü çizim ve güç yönetimi iyileştirmeleri

`mvp/0.3.1`, görev çubuğunda hover kaynaklı dirty-region çizimini sınırlar; terminal yazımında yalnızca giriş satırını, dosya yeniden adlandırılırken yalnızca ad alanını yeniden çizer. Üstteki opak pencerenin sürüklenmesinde eski/yeni pencere ve imleç alanını tek clipped scene pass ile birleştirir. 1920×1200'e kadar RAM backbuffer üzerinde sahne birleştirme ve dirty-region GOP sunumu kullanır. Başlat menüsü Başlat düğmesinin üstüne hizalanır ve geometrik Y simgesi kullanır. Başlat menüsü ile terminalden UEFI kapatma/yeniden başlatma istekleri desteklenir.

Wi-Fi simgesi bağlantı varmış izlenimi vermemesi için kullanılamaz durumunu gösterir. Gerçek Wi-Fi sürücüsü/ağ yığını, NTP ve saat dilimi, donanımsal GPU compositor/page flipping/vsync, tam DPI doğrulaması, USB HID, kalıcı disk/FAT32 ve fiziksel laptop doğrulaması henüz tamamlanmamıştır. Ayrıntılar [MVP 0.3.1 durum belgesinde](docs/MVP-0.3.1-STATUS.md) açıklanır.

## Güvenli geliştirme ve test

MVP 0.3.1 için desteklenen test yolu QEMU/OVMF sanal makinesidir. Fiziksel Windows bilgisayarda USB'den açılış veya kurulum yapılmamalıdır. BIOS/UEFI ayarları, Secure Boot, TPM, BitLocker, MOK/NVRAM, Windows Boot Manager, Windows EFI System Partition ve dahili disk bölümleri değiştirilmez.

Windows PowerShell'de depo kökünden:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

QEMU'ya yalnızca depo içindeki `build\esp\` sanal medyası bağlanır; ana makinenin fiziksel diskleri eklenmez. Yerel sanal makine komut satırından yeniden başlatma isteğini kabul eder.

- [BUILD.md](BUILD.md) — Windows derleme ve QEMU
- [docs/TESTING.md](docs/TESTING.md) — QEMU regresyon test kapsamı
- [docs/INSTALLATION.md](docs/INSTALLATION.md) — yalnızca güvenli sanal test yönergesi
- [docs/SECURE-BOOT.md](docs/SECURE-BOOT.md) — izole OVMF doğrulaması hakkında teknik not
- [CHANGELOG.md](CHANGELOG.md) — sürüm notları

## Mimari

| Katman | Mevcut uygulama |
|---|---|
| Firmware | x86-64 UEFI |
| Bootloader | Rust `no_std` UEFI uygulaması |
| Kernel | Rust `no_std` UEFI PE/COFF kernel imajı |
| Ekran | GOP framebuffer CPU çizimi; Inter TTF glyph atlası ve alpha blending; UEFI metin konsolu açılış tanılaması |
| CPU tabloları | Ring-0 GDT ve fail-safe IDT; kesmeler devre dışı |
| Bellek | UEFI conventional memory haritasından sınırlı 4 KiB fiziksel frame allocator; sanal eşleme/heap yok; masaüstü bileşenleri sabit kapasiteli RAM kullanır |
| Tanılama | COM1 seri port |
| Sanal makine | QEMU + OVMF |

## Güvenlik

YVANO MVP dahili diske, Windows bölümlerine, EFI System Partition'a veya önyükleme kayıtlarına yazmaz. USB yönergesi yalnızca FAT32 biçimli çıkarılabilir medya kullanır. USB biçimlendirme işlemi seçilen USB'deki verileri siler; dahili disk seçilmemelidir.

## Lisans

MIT. Ayrıntılar için [LICENSE](LICENSE) dosyasına bakın.
