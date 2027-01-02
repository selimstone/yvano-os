$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

Write-Host "Building YVANO OS development branch mvp/0.3.1..." -ForegroundColor Cyan
# The font rasterizer adds transitive crates; Cargo resolves and records them before building.
cargo build --release --target x86_64-unknown-uefi -p yvano-bootloader -p yvano-kernel

$EspBoot = Join-Path $Root "build\esp\EFI\BOOT"
New-Item -ItemType Directory -Force $EspBoot | Out-Null

$Bootloader = Join-Path $Root "target\x86_64-unknown-uefi\release\yvano-bootloader.efi"
$Kernel = Join-Path $Root "target\x86_64-unknown-uefi\release\yvano-kernel.efi"

if (!(Test-Path $Bootloader)) { throw "Bootloader artifact not found: $Bootloader" }
if (!(Test-Path $Kernel)) { throw "Kernel artifact not found: $Kernel" }

Copy-Item $Bootloader (Join-Path $EspBoot "BOOTX64.EFI") -Force
Copy-Item $Kernel (Join-Path $EspBoot "YVANO.EFI") -Force

Write-Host ""
Write-Host "Build completed. UEFI media files:" -ForegroundColor Green
Get-ChildItem (Join-Path $Root "build\esp") -Recurse -File | Select-Object FullName, Length
Write-Host ""
Write-Host "QEMU virtual media directory: $($Root)\build\esp"
