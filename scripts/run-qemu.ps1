param(
    [ValidateSet(512, 1024)]
    [int]$MemoryMB = 512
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
foreach ($Path in @($Qemu, $Code, $VarsSource, (Join-Path $Esp "EFI\BOOT\BOOTX64.EFI"), (Join-Path $Esp "EFI\BOOT\YVANO.EFI"))) {
    if (!(Test-Path $Path)) { throw "Required file not found: $Path. Run .\scripts\build.ps1 first." }
}
if (!(Test-Path $Vars)) {
    Copy-Item $VarsSource $Vars
}
$TestDisk = Join-Path $Root "build\test-disk.img"
$DiskStream = [IO.File]::Create($TestDisk)
try {
    $DiskStream.SetLength(64MB)
}
finally {
    $DiskStream.Dispose()
}
Write-Host "Starting YVANO OS in QEMU: $MemoryMB MB RAM, 1 vCPU, 1280x720 target." -ForegroundColor Cyan
Write-Host "Attached media: repository build\esp plus a disposable 64 MB IDE test disk. No host disk is attached." -ForegroundColor Yellow
$QemuArgs = @(
    "-machine", "pc",
    "-accel", "tcg",
    "-smp", "1",
    "-m", ($MemoryMB.ToString() + "M"),
    "-rtc", "base=localtime",
    "-vga", "none",
    "-device", "VGA,edid=on,xres=1280,yres=720",
    "-drive", "if=pflash,format=raw,readonly=on,file=$Code",
    "-drive", "if=pflash,format=raw,file=$Vars",
    "-device", "qemu-xhci,id=xhci",
    "-drive", "if=none,id=usbstick,format=raw,file=fat:rw:build/esp",
    "-device", "usb-storage,bus=xhci.0,drive=usbstick,bootindex=1",
    "-netdev", "user,id=net0",
    "-device", "e1000,netdev=net0",
    "-drive", "file=build/test-disk.img,format=raw,if=ide,index=0",
    "-serial", "stdio",
    "-no-reboot"
)
& $Qemu @QemuArgs
if ($LASTEXITCODE -ne 0) { throw "QEMU exited with code $LASTEXITCODE" }
