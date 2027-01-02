# YVANO OS MVP — Derleme

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

## MVP 0.3.1 dalını alma

```powershell
git clone https://github.com/selimstone/yvano-os.git
cd yvano-os
git checkout mvp/0.3.1
```

> MVP 0.3.1 yalnızca QEMU/OVMF üzerinde test edilir. Windows Boot Manager, BitLocker, TPM, Secure Boot/NVRAM ve fiziksel disklere dokunmayın. Görev çubuğu, terminal/dosya adı redraw ve UEFI güç kontrolleri için [MVP 0.3.1 durum belgesine](docs/MVP-0.3.1-STATUS.md) bakın.

## Gereksinimler

- Windows 11 x86-64
- Rust stable (hedefler rust-toolchain.toml üzerinden tanımlıdır)
- QEMU 11.x (MSYS2 UCRT64 paketi)
- MSYS2 UCRT64 EDK II firmware dosyaları

## Tek komutla derleme

**PowerShell** terminalinde depo kök dizinine geçin:

```powershell
cd C:\Projeler\yvano-os
.\scripts\build.ps1
```

Komut bootloader ve kernel EFI uygulamalarını release modunda derler ve şu yapıyı oluşturur:

```text
build\esp\
└── EFI\
    └── BOOT\
        ├── BOOTX64.EFI
        └── YVANO.EFI
```

- `BOOTX64.EFI`: YVANO UEFI bootloader.
- `YVANO.EFI`: Bootloader'ın yükleyip başlattığı kernel imajı.

## QEMU ile başlatma

Önce `.\scripts\build.ps1` komutunu çalıştırın. Ardından **PowerShell** terminalinde:

```powershell
.\scripts\run-qemu.ps1

# Optional: 1024 MB guest RAM
.\scripts\run-qemu.ps1 -MemoryMB 1024
```

Betik MSYS2 UCRT64 QEMU çalıştırılabilir dosyasını ve EDK II firmware dosyalarını kullanır. Varsayılan sanal makine 512 MB RAM, 1 vCPU ve 1280×720 EDID ekran hedefiyle açılır. `-MemoryMB 1024` 1024 MB RAM, `-Resolution 1024x768` ise ikinci ekran modunu seçer. QEMU TCG kullanır. Yalnızca `build\esp` FAT dizini sanal USB olarak bağlanır; Windows ana diski veya fiziksel disk bağlanmaz. UEFI değişkenleri her başlatmada proje içindeki `build\OVMF_VARS.fd` dosyasına kopyalanır; MSYS2'nin orijinal firmware dosyası değiştirilmez.

Yerel QEMU çalıştırıcısı konuk UEFI yeniden başlatmasını engellemez; menü veya terminal reboot komutu konuğu yeniden başlatır. QEMU'ya yalnızca depo içindeki sanal FAT medyası bağlanır. Fiziksel USB/firmware testi bu sürümde kapsam dışıdır.

## Manuel kontroller

```powershell
cargo fmt --all -- --check
cargo check -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi
cargo clippy -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi -- -D warnings
cargo build --locked --release -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi
```
