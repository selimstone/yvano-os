# YVANO OS MVP — Derleme

> **Kapsam:** Bu belge mvp/0.3.5 dalındaki MVP 0.3.5 ile birlikte gelen geliştirme/işletim yönergeleri için güncel tutulur.

## Güncel main dalını alma

```powershell
git clone --branch main --single-branch https://github.com/selimstone/yvano-os.git
cd yvano-os
```

> mvp/0.3.5 dalındaki MVP 0.3.5; 3.1 grafit/mavi framebuffer masaüstü, merkez dock, Başlat/arama menüsü, YVANO için özgün opak piksel imleçleri ve save-under çizim katmanı, pencere kontrolleri ve dock/imleç redraw regresyon düzeltmelerini içerir. Masaüstü Dosya Yöneticisi ve Terminal geçici RAMFS kullanır. Platform-core tarafında yalnızca sınırlı FAT32 root 8.3 read/create altyapısı vardır; bu, masaüstüne bağlı kalıcı dosya sistemi değildir. USB HID ve fiziksel donanım doğrulaması yoktur. Ayrıntı: [MVP 0.3.5 durum belgesi](docs/MVP-0.3.5-STATUS.md).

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

Betik MSYS2 UCRT64 QEMU çalıştırılabilir dosyasını ve EDK II firmware dosyalarını kullanır. Varsayılan sanal makine 512 MB RAM, 1 vCPU ve 1280×720 EDID ekran hedefiyle açılır; `-MemoryMB 1024` seçeneği 1024 MB testine izin verir. QEMU TCG kullanır. Yalnızca `build\esp` FAT dizini sanal USB olarak bağlanır; Windows ana diski veya fiziksel disk bağlanmaz. UEFI değişkenleri her başlatmada proje içindeki `build\OVMF_VARS.fd` dosyasına kopyalanır; MSYS2'nin orijinal firmware dosyası değiştirilmez.

## Manuel kontroller

```powershell
cargo fmt --all -- --check
cargo check --locked -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi
cargo clippy --locked -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi -- -D warnings
cargo build --locked --release -p yvano-bootloader -p yvano-kernel --target x86_64-unknown-uefi
```


## MVP 0.3.2 — güncelleme paketi hazırlama

Güncelleme araçları mevcut Windows PowerShell + UEFI derleme akışının üzerine kuruludur. scripts/build.ps1, Cargo.toml içindeki workspace sürümünü okur ve derlenen EFI medyasına EFI/BOOT/YVANO.VERSION işaretçisini ekler.

Komutlar: .\scripts\build.ps1
.\scripts\New-UpdatePackage.ps1 -Version 0.3.5 -MinimumSupportedVersion 0.3.0
.\scripts\Test-UpdatePackage.ps1 -Version 0.3.5

Paket arşivi dist\yvano-os-v0.3.5-uefi-update.zip, sürüm manifestosu dist\manifest.json altında oluşturulur. Paket yalnızca YVANO UEFI bootloader ve kernel imajlarını ve sürüm işaretçisini içerir; Microsoft shim, Fedora MokManager veya özel anahtar içermez. Release üretimindeki imzalı provenance ve dağıtım akışı için [UPDATE-RELEASES.md](docs/UPDATE-RELEASES.md) belgesine bakın.

**Bu komutlar bir işletim sistemi kurulum/güncellemesi yapmaz.** USB'ye yazma işlemi ayrı scripts/Update-Usb.ps1 aracıyla yapılır ve yalnızca manifest, GitHub attestation, paket hash'leri, USB tipi/dosya sistemi ve Secure Boot MOK koşulları doğrulandıktan sonra kullanıcı onayı ister.
