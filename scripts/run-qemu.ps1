param(
    [ValidateSet(512, 1024)]
    [int]$MemoryMB = 512,
    [ValidateSet("1280x720", "1024x768")]
    [string]$Resolution = "1280x720"
)
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
$Qemu = "C:\msys64\ucrt64\bin\qemu-system-x86_64.exe"
$FirmwareDir = "C:\msys64\ucrt64\share\qemu"
$Code = Join-Path $FirmwareDir "edk2-x86_64-code.fd"
$VarsSource = Join-Path $FirmwareDir "edk2-i386-vars.fd"
$Esp = Join-Path $Root "build\esp"
$Vars = Join-Path $Root "build\OVMF_VARS.fd"
$ResolutionParts = $Resolution -split "x"
$Width = [int]$ResolutionParts[0]
$Height = [int]$ResolutionParts[1]
foreach ($Path in @($Qemu, $Code, $VarsSource, (Join-Path $Esp "EFI\BOOT\BOOTX64.EFI"), (Join-Path $Esp "EFI\BOOT\YVANO.EFI"))) {
    if (!(Test-Path $Path)) { throw "Required file not found: $Path. Run .\scripts\build.ps1 first." }
}
Copy-Item $VarsSource $Vars -Force
Write-Host "Starting YVANO OS MVP 0.3.1 in QEMU: $MemoryMB MB RAM, 1 vCPU, $Resolution." -ForegroundColor Cyan
Write-Host "Only the repository build\esp directory is attached; no host disk is attached." -ForegroundColor Yellow
$QemuArgs = @(
    "-machine", "q35",
    "-accel", "tcg",
    "-smp", "1",
    "-m", ($MemoryMB.ToString() + "M"),
    "-rtc", "base=localtime",
    "-vga", "none",
    "-device", "VGA,edid=on,xres=$Width,yres=$Height",
    "-drive", "if=pflash,format=raw,readonly=on,file=$Code",
    "-drive", "if=pflash,format=raw,file=$Vars",
    "-device", "qemu-xhci,id=xhci",
    "-drive", "if=none,id=usbstick,format=raw,file=fat:rw:build/esp",
    "-device", "usb-storage,bus=xhci.0,drive=usbstick,bootindex=1",
    "-serial", "stdio"
)
& $Qemu @QemuArgs
if ($LASTEXITCODE -ne 0) { throw "QEMU exited with code $LASTEXITCODE" }
