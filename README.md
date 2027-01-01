# YVANO OS

**Rust ile geliştirilen, x86-64 UEFI hedefli bağımsız işletim sistemi prototipi.**

> **Geliştirme notu:** YVANO OS, Selim Aktaş tarafından ChatGPT desteğiyle geliştirilmektedir. ChatGPT; araştırma, mimari planlama, uygulama rehberliği, dokümantasyon ve kod incelemesine katkı sağlar. Projenin yönü ve depo sahipliği proje yürütücüsüne aittir.

## Kararlı temel — MVP 0.1.0

İlk MVP, UEFI üzerinden başlatılan küçük bir bootloader ve ayrı bir Rust `no_std` kernel imajından oluşur.

- x86-64 UEFI çıkarılabilir medya açılış yolu: `EFI/BOOT/BOOTX64.EFI`
- Bootloader, aynı EFI bölümündeki `EFI/BOOT/YVANO.EFI` kernel imajını UEFI `LoadImage` / `StartImage` servisleriyle yükler ve başlatır.
- Kernel, ekrana YVANO OS açılış mesajını yazar, `ExitBootServices` çağrısıyla UEFI Boot Services sahipliğini devralır ve COM1 seri porta doğrulama çıktısı verir.
- Kernel, scheduler bulunmadığından kararlı bir `hlt` döngüsünde bekler.

**Bu sürüm masaüstü sistemi veya kalıcı disk kurulum aracı değildir.** Kernel, MVP'de UEFI PE/COFF imajı olarak paketlenir; ELF yükleyici, bellek yöneticisi, sürücüler, dosya sistemi ve kullanıcı alanı henüz yoktur.

## 0.2.0 geliştirme dalı

`mvp/0.2.0` dalı GOP framebuffer üzerinde erken bir masaüstü prototipi ve QEMU için i8042/PS/2 polling girdi yolu içerir. Çizim katmanı masaüstü arka planını, görev çubuğunu, Başlat menüsünü, Sistem Bilgisi/Ayarlar/Terminal pencerelerini çizebilir. Pencere yöneticisi pencereleri öne alabilir, başlık çubuğundan taşıyabilir ve kapatabilir. Terminal geçici RAM tamponuna metin alır.

**Doğrulama durumu:** CI; rustfmt, Clippy, UEFI derlemesi, Windows PowerShell build'i ve QEMU/OVMF kernel açılışını doğrulamıştır. QEMU logunda PS/2 klavye/fare aygıtlarından başlatma ACK'i alınmıştır. Ancak bu CI çalışması fare hareketi, tıklama, sürükleme veya metin yazma testini otomatik olarak yapmamıştır; bu etkileşimlerin yerel QEMU'da elle doğrulanması gerekir.

Bu prototip henüz tamamlanmış bir masaüstü işletim sistemi değildir. CPU IRQ'ları kapalıdır; girdi kesmelerle değil polling ile okunur. PS/2 yolu QEMU uyumluluğu içindir; USB xHCI/HID ve Acer dahili klavye/touchpad desteği yoktur. Türkçe Q yerleşimi yerine geçici US karakter eşlemesi bulunur. Sanal bellek, heap, timer, çift tamponlama, pencere boyutlandırma/minimize, saat ve kalıcı dosya sistemi de henüz tamamlanmamıştır. Dosya yöneticisi ve metin editörü bu nedenle sunulmaz.

- [GOP Grafik Katmanı](docs/GRAPHICS.md)
- [Donanım sürücüsü durumu](docs/DRIVERS.md)
- [Bellek yönetimi](docs/MEMORY.md)
- [GDT, IDT ve kesmeler](docs/INTERRUPTS.md)
- [Dosya sistemi durumu](docs/FILESYSTEM.md)
- [Mimari](docs/ARCHITECTURE.md)
- [Geliştirme yol haritası](docs/ROADMAP.md)

## Derleme ve çalıştırma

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

## Mimari

| Katman | Mevcut uygulama |
|---|---|
| Firmware | x86-64 UEFI |
| Bootloader | Rust `no_std` UEFI uygulaması |
| Kernel | Rust `no_std` UEFI PE/COFF kernel imajı |
| Ekran | GOP framebuffer doğrudan yazımı (0.2.0 geliştirme dalı); UEFI metin konsolu açılış tanılaması |
| CPU tabloları | Ring-0 GDT ve fail-safe IDT; kesmeler devre dışı |
| Bellek | UEFI conventional memory haritasından sınırlı 4 KiB fiziksel frame allocator; sanal eşleme yok |
| Tanılama | COM1 seri port |
| Sanal makine | QEMU + OVMF |

## Güvenlik

YVANO MVP dahili diske, Windows bölümlerine, EFI System Partition'a veya önyükleme kayıtlarına yazmaz. USB yönergesi yalnızca FAT32 biçimli çıkarılabilir medya kullanır. USB biçimlendirme işlemi seçilen USB'deki verileri siler; dahili disk seçilmemelidir.

## Lisans

MIT. Ayrıntılar için [LICENSE](LICENSE) dosyasına bakın.
