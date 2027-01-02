# YVANO OS

> **Dal kapsamı (MVP 0.1.0):** Bu dal yalnızca UEFI bootloader/kernel açılış zincirini kapsar. GOP masaüstü, PS/2 girdi, dosya sistemi, ağ, güç yönetimi ve güncelleme özellikleri bu sürümde yoktur; sonraki sürüm dallarına aittir.

**Rust ile geliştirilen, x86-64 UEFI hedefli bağımsız işletim sistemi prototipi.**

> **Geliştirme notu:** YVANO OS, Selim Aktaş tarafından ChatGPT desteğiyle geliştirilmektedir. ChatGPT; araştırma, mimari planlama, uygulama rehberliği, dokümantasyon ve kod incelemesine katkı sağlar. Projenin yönü ve depo sahipliği proje yürütücüsüne aittir.

## MVP 0.1.0

İlk MVP, UEFI üzerinden başlatılan küçük bir bootloader ve ayrı bir Rust `no_std` kernel imajından oluşur.

- x86-64 UEFI çıkarılabilir medya açılış yolu: `EFI/BOOT/BOOTX64.EFI`
- Bootloader, aynı EFI bölümündeki `EFI/BOOT/YVANO.EFI` kernel imajını UEFI `LoadImage` / `StartImage` servisleriyle yükler ve başlatır.
- Kernel, ekrana YVANO OS açılış mesajını yazar, `ExitBootServices` çağrısıyla UEFI Boot Services sahipliğini devralır ve COM1 seri porta doğrulama çıktısı verir.
- Kernel, scheduler bulunmadığından kararlı bir `hlt` döngüsünde bekler.

**Bu sürüm bir masaüstü sistemi veya kalıcı disk kurulum aracı değildir.** Kernel, MVP'de UEFI PE/COFF imajı olarak paketlenir; ELF yükleyici, bellek yöneticisi, sürücüler, dosya sistemi ve kullanıcı alanı henüz yoktur.

## Durum

MVP geliştirme dalı: `mvp/0.1.0`

- QEMU/OVMF ve fiziksel USB denemeleri ayrı ayrı doğrulanmalıdır.
- CI, Rust kontrollerini ve QEMU/OVMF seri çıktı testini çalıştırır.
- Fiziksel donanım uyumluluğu henüz garanti edilmez.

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

| Katman | MVP uygulaması |
|---|---|
| Firmware | x86-64 UEFI |
| Bootloader | Rust `no_std` UEFI uygulaması |
| Kernel | Ayrı Rust `no_std` UEFI imajı; Boot Services'i sonlandırır |
| Ekran | UEFI metin konsolu (Boot Services kapanmadan önce) |
| Tanılama | COM1 seri port |
| Sanal makine | QEMU + OVMF |

## Güvenlik

YVANO MVP dahili diske, Windows bölümlerine, EFI System Partition'a veya önyükleme kayıtlarına yazmaz. USB yönergesi yalnızca FAT32 biçimli çıkarılabilir medya kullanır. USB biçimlendirme işlemi seçilen USB'deki verileri siler; dahili disk seçilmemelidir.

## Lisans

MIT. Ayrıntılar için [LICENSE](LICENSE) dosyasına bakın.
