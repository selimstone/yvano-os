$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
$Qemu = "C:\msys64\ucrt64\bin\qemu-system-x86_64.exe"
$FirmwareDir = "C:\msys64\ucrt64\share\qemu"
$Code = Join-Path $FirmwareDir "edk2-x86_64-code.fd"
$VarsSource = Join-Path $FirmwareDir "edk2-i386-vars.fd"
$Esp = Join-Path $Root "build\esp"
$Vars = Join-Path $Root "build\OVMF_VARS.fd"

foreach ($Path in @($Qemu, $Code, $VarsSource, (Join-Path $Esp "EFI\BOOT\BOOTX64.EFI"), (Join-Path $Esp "EFI\BOOT\YVANO.EFI"))) {
    if (!(Test-Path $Path)) { throw "Required file not found: $Path. Run .\scripts\build.ps1 first." }
}

Copy-Item $VarsSource $Vars -Force

Write-Host "Starting YVANO OS in QEMU. Close the QEMU window to stop it." -ForegroundColor Cyan
$QemuArgs = @(
    "-machine", "q35",
    "-m", "512M",
    "-drive", "if=pflash,format=raw,readonly=on,file=$Code",
    "-drive", "if=pflash,format=raw,file=$Vars",
    "-device", "qemu-xhci,id=xhci",
    "-drive", "if=none,id=usbstick,format=raw,file=fat:rw:build/esp",
    "-device", "usb-storage,bus=xhci.0,drive=usbstick,bootindex=1",
    "-serial", "stdio",
    "-no-reboot"
)
& $Qemu @QemuArgs
