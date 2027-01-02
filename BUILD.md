# YVANO OS MVP — Derleme

> **Dal kapsamı (MVP 0.1.0):** Bu dal yalnızca UEFI bootloader/kernel açılış zincirini kapsar. GOP masaüstü, PS/2 girdi, dosya sistemi, ağ, güç yönetimi ve güncelleme özellikleri bu sürümde yoktur; sonraki sürüm dallarına aittir.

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
```

Betik MSYS2 UCRT64 QEMU çalıştırılabilir dosyasını ve EDK II firmware dosyalarını kullanır. UEFI değişkenleri her başlatmada proje içindeki `build\OVMF_VARS.fd` dosyasına kopyalanır; MSYS2'nin orijinal firmware dosyası değiştirilmez.

## Manuel kontroller

```powershell
cargo fmt --all -- --check
cargo check -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi
cargo clippy -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi -- -D warnings
cargo build --release -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi
```
