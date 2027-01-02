#Requires -Version 5.1
[CmdletBinding()]
param(
    [string]$PackageDirectory = "build\update-test"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$oldConfirmPreference = $ConfirmPreference
$ConfirmPreference = "None"
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$packageRoot = if ([IO.Path]::IsPathRooted($PackageDirectory)) { $PackageDirectory } else { Join-Path $repositoryRoot $PackageDirectory }
$manifestPath = Join-Path $packageRoot "manifest.json"
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
$targetVersion = [string]$manifest.version
if ($targetVersion -notmatch '^\d+\.\d+\.\d+$' -or [version]$targetVersion -le [version]'0.3.0') {
    throw "USB update integration test requires a manifest version newer than 0.3.0."
}
$packagePath = Join-Path $packageRoot ([string]$manifest.package.file)
if (-not (Test-Path -LiteralPath $packagePath -PathType Leaf)) { throw "Test fixture package not found: $packagePath" }

$testRoot = Join-Path $env:TEMP ("yvano-usb-integration-" + [Guid]::NewGuid().ToString("N"))
$usbRoot = Join-Path $testRoot "usb"
$efiDirectory = Join-Path $usbRoot "EFI\BOOT"
$slotADirectory = Join-Path $usbRoot "EFI\YVANO\A"
$slotAKernelPath = Join-Path $slotADirectory "YVANO.EFI"
$ghDirectory = Join-Path $testRoot "fake-gh"
New-Item -ItemType Directory -Path $efiDirectory -Force | Out-Null
New-Item -ItemType Directory -Path $slotADirectory -Force | Out-Null
New-Item -ItemType Directory -Path $ghDirectory -Force | Out-Null

$driveLetter = "Y"
if (Get-PSDrive -Name $driveLetter -ErrorAction SilentlyContinue) { $driveLetter = "X" }
if (Get-PSDrive -Name $driveLetter -ErrorAction SilentlyContinue) {
    throw "No free temporary drive letter (Y: or X:) is available."
}

$substPath = Join-Path $env:SystemRoot "System32\subst.exe"
& $substPath ($driveLetter + ":") $usbRoot
if ($LASTEXITCODE -ne 0) { throw "Could not map the virtual USB directory using SUBST." }
$driveMapped = $true

$oldBootloader = [byte[]](1..127)
$oldKernel = [byte[]](128..255)
$oldSlotKernel = [byte[]](1..128)
[IO.File]::WriteAllBytes((Join-Path $efiDirectory "BOOTX64.EFI"), $oldBootloader)
[IO.File]::WriteAllBytes((Join-Path $efiDirectory "YVANO.EFI"), $oldKernel)
[IO.File]::WriteAllBytes($slotAKernelPath, $oldSlotKernel)
[IO.File]::WriteAllText((Join-Path $efiDirectory "YVANO.VERSION"), ("0.3.0" + [Environment]::NewLine), [Text.Encoding]::ASCII)

function Get-Partition {
    [CmdletBinding()]
    param([string]$DriveLetter)
    [pscustomobject]@{ DiskNumber = 777 }
}
function Get-Disk {
    [CmdletBinding()]
    param([int]$Number)
    [pscustomobject]@{
        Number = $Number
        BusType = "USB"
        IsBoot = $false
        IsSystem = $false
        FriendlyName = "YVANO CI virtual USB"
        Size = 8GB
    }
}
function Get-Volume {
    [CmdletBinding()]
    param([string]$DriveLetter)
    [pscustomobject]@{
        DriveLetter = $DriveLetter
        FileSystem = "FAT32"
        SizeRemaining = 4GB
    }
}
function Read-Host {
    [CmdletBinding()]
    param([string]$Prompt)
    if ($Prompt -like "*YVANO-UPDATE*") { return "YVANO-UPDATE $driveLetter" }
    if ($Prompt -like "*YVANO-RESTORE*") { return "YVANO-RESTORE $driveLetter" }
    throw "Unexpected confirmation prompt in integration test: $Prompt"
}

$global:YvanoUsbTestState = @{ InjectMoveFailure = $false; MoveCallCount = 0 }
function Move-Item {
    [CmdletBinding()]
    param(
        [string]$LiteralPath,
        [string]$Destination,
        [switch]$Force
    )
    if ($global:YvanoUsbTestState.InjectMoveFailure) {
        $global:YvanoUsbTestState.MoveCallCount++
        if ($global:YvanoUsbTestState.MoveCallCount -eq 2) {
            throw "Injected test failure after the first EFI file was replaced."
        }
    }
    Microsoft.PowerShell.Management\Move-Item -LiteralPath $LiteralPath -Destination $Destination -Force:$Force
}

$ghCmd = @'
@echo off
pwsh -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0gh.ps1" %*
exit /b %ERRORLEVEL%
'@
[IO.File]::WriteAllText((Join-Path $ghDirectory "gh.cmd"), $ghCmd, [Text.Encoding]::ASCII)

$ghScript = @'
$ghArgs = @($args | ForEach-Object { [string]$_ })
if ($ghArgs.Count -eq 1 -and $ghArgs[0] -eq "--version") {
    Write-Output "gh version 2.52.0 (2027-01-02)"
    exit 0
}
if ($ghArgs.Count -ge 2 -and $ghArgs[0] -eq "auth" -and $ghArgs[1] -eq "status") {
    Write-Output "Logged in to github.com as yvano-ci-test"
    exit 0
}
if ($ghArgs.Count -ge 2 -and $ghArgs[0] -eq "attestation" -and $ghArgs[1] -eq "verify") {
    exit 0
}
if ($ghArgs.Count -ge 2 -and $ghArgs[0] -eq "release" -and $ghArgs[1] -eq "view") {
    Write-Output ('{"tagName":"v' + $env:YVANO_TEST_RELEASE_VERSION + '","isDraft":false,"isPrerelease":false}')
    exit 0
}
if ($ghArgs.Count -ge 2 -and $ghArgs[0] -eq "release" -and $ghArgs[1] -eq "download") {
    $patternIndex = [Array]::IndexOf($ghArgs, "--pattern")
    $directoryIndex = [Array]::IndexOf($ghArgs, "--dir")
    if ($patternIndex -lt 0 -or $directoryIndex -lt 0) { exit 2 }
    $pattern = $ghArgs[$patternIndex + 1]
    $directory = $ghArgs[$directoryIndex + 1]
    $source = Join-Path $env:YVANO_TEST_RELEASE_DIR $pattern
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
        [Console]::Error.WriteLine("Fixture asset not found: $pattern")
        exit 3
    }
    Copy-Item -LiteralPath $source -Destination $directory -Force
    exit 0
}
[Console]::Error.WriteLine("Unsupported fake gh arguments: " + ($ghArgs -join " "))
exit 4
'@
[IO.File]::WriteAllText((Join-Path $ghDirectory "gh.ps1"), $ghScript, [Text.UTF8Encoding]::new($false))

$oldPath = $env:Path
$oldFixture = $env:YVANO_TEST_RELEASE_DIR
$oldReleaseVersion = $env:YVANO_TEST_RELEASE_VERSION
try {
    $env:Path = "$ghDirectory;$oldPath"
    $env:YVANO_TEST_RELEASE_DIR = $packageRoot
    $env:YVANO_TEST_RELEASE_VERSION = $targetVersion

    $updater = Join-Path $PSScriptRoot "Update-Usb.ps1"
    $restoreTool = Join-Path $PSScriptRoot "Restore-Usb.ps1"

    # Force the second staged rename to fail. The first replacement must be
    # restored from the already verified backup before the script exits.
    $global:YvanoUsbTestState.InjectMoveFailure = $true
    $global:YvanoUsbTestState.MoveCallCount = 0
    $rollbackObserved = $false
    try {
        & $updater -DriveLetter $driveLetter -CurrentVersion "0.3.0" -TargetVersion "$targetVersion"
        throw "The injected partial-write failure did not stop the update."
    }
    catch {
        if ($_.Exception.Message -like "*önceki doğrulanmış dosyalar geri yüklendi*") {
            $rollbackObserved = $true
        }
        else { throw }
    }
    finally { $global:YvanoUsbTestState.InjectMoveFailure = $false }

    if (-not $rollbackObserved) { throw "Updater did not report successful automatic rollback." }
    $versionAfterFailure = (Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($versionAfterFailure -ne "0.3.0") { throw "Automatic rollback left a wrong version marker: $versionAfterFailure" }
    if ([Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $efiDirectory "BOOTX64.EFI"))) -ne [Convert]::ToBase64String($oldBootloader) -or
        [Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $efiDirectory "YVANO.EFI"))) -ne [Convert]::ToBase64String($oldKernel) -or
        [Convert]::ToBase64String([IO.File]::ReadAllBytes($slotAKernelPath)) -ne [Convert]::ToBase64String($oldSlotKernel)) {
        throw "Automatic rollback did not restore the original EFI files after an injected partial write."
    }

    Get-ChildItem -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Directory |
        Where-Object { $_.Name -like "from-0.3.0-to-$targetVersion-*" } |
        Remove-Item -Recurse -Force

    & $updater -DriveLetter $driveLetter -CurrentVersion "0.3.0" -TargetVersion "$targetVersion"
    $newVersion = (Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($newVersion -ne "$targetVersion") { throw "USB update did not advance the version marker: $newVersion" }

    $updatedBootloaderHash = (Get-FileHash -LiteralPath (Join-Path $efiDirectory "BOOTX64.EFI") -Algorithm SHA256).Hash.ToLowerInvariant()
    $updatedKernelHash = (Get-FileHash -LiteralPath (Join-Path $efiDirectory "YVANO.EFI") -Algorithm SHA256).Hash.ToLowerInvariant()
    $updatedSlotKernelHash = (Get-FileHash -LiteralPath $slotAKernelPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $expectedBootloaderHash = [string](@($manifest.payload | Where-Object { $_.path -eq "payload/yvano-bootloader.efi" })[0].sha256)
    $expectedKernelHash = [string](@($manifest.payload | Where-Object { $_.path -eq "payload/yvano-kernel.efi" })[0].sha256)
    if ($updatedBootloaderHash -ne $expectedBootloaderHash -or
        $updatedKernelHash -ne $expectedKernelHash -or
        $updatedSlotKernelHash -ne $expectedKernelHash) {
        throw "USB update payload hashes do not match the manifest."
    }

    $backupDirectory = Get-ChildItem -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Directory |
        Where-Object { $_.Name -like "from-0.3.0-to-$targetVersion-*" } |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if ($null -eq $backupDirectory) { throw "USB update backup directory was not created." }

    # Corrupt a disposable copy of the backup. Restore must reject it before
    # changing the currently installed $targetVersion EFI payload.
    $corruptBackupDirectory = Join-Path (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") "corrupt-restore-fixture"
    Copy-Item -LiteralPath $backupDirectory.FullName -Destination $corruptBackupDirectory -Recurse
    $corruptBootloader = Join-Path $corruptBackupDirectory "BOOTX64.EFI"
    $corruptBytes = [IO.File]::ReadAllBytes($corruptBootloader)
    $corruptBytes[0] = [byte]($corruptBytes[0] -bxor 0xFF)
    [IO.File]::WriteAllBytes($corruptBootloader, $corruptBytes)

    $corruptionRejected = $false
    try {
        & $restoreTool -DriveLetter $driveLetter -BackupDirectory "$($driveLetter):\YVANO-UPDATE-BACKUPS\corrupt-restore-fixture"
        throw "A corrupted backup was accepted by Restore-Usb.ps1."
    }
    catch {
        if ($_.Exception.Message -like "*bütünlük kontrolünden geçemedi*") {
            $corruptionRejected = $true
        }
        else { throw }
    }
    if (-not $corruptionRejected) { throw "Restore-Usb.ps1 did not reject the corrupted backup." }
    if ((Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim() -ne "$targetVersion") {
        throw "A rejected corrupted backup changed the current version marker."
    }
    if ((Get-FileHash -LiteralPath (Join-Path $efiDirectory "BOOTX64.EFI") -Algorithm SHA256).Hash.ToLowerInvariant() -ne $updatedBootloaderHash -or
        (Get-FileHash -LiteralPath (Join-Path $efiDirectory "YVANO.EFI") -Algorithm SHA256).Hash.ToLowerInvariant() -ne $updatedKernelHash -or
        (Get-FileHash -LiteralPath $slotAKernelPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $updatedSlotKernelHash) {
        throw "A rejected corrupted backup changed the current EFI payload."
    }

    Remove-Item -LiteralPath $corruptBackupDirectory -Recurse -Force

    & $restoreTool -DriveLetter $driveLetter -BackupDirectory "$($driveLetter):\YVANO-UPDATE-BACKUPS\$($backupDirectory.Name)"
    $restoredVersion = (Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($restoredVersion -ne "0.3.0") { throw "USB recovery did not restore the previous version marker: $restoredVersion" }

    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $oldBootHash = [BitConverter]::ToString($sha256.ComputeHash($oldBootloader)).Replace("-", "").ToLowerInvariant()
        $oldKernelHash = [BitConverter]::ToString($sha256.ComputeHash($oldKernel)).Replace("-", "").ToLowerInvariant()
        $expectedOldSlotHash = [BitConverter]::ToString($sha256.ComputeHash($oldSlotKernel)).Replace("-", "").ToLowerInvariant()
        }
    finally { $sha256.Dispose() }
    $restoredBootHash = (Get-FileHash -LiteralPath (Join-Path $efiDirectory "BOOTX64.EFI") -Algorithm SHA256).Hash.ToLowerInvariant()
    $restoredKernelHash = (Get-FileHash -LiteralPath (Join-Path $efiDirectory "YVANO.EFI") -Algorithm SHA256).Hash.ToLowerInvariant()
    $oldSlotKernelHash = (Get-FileHash -LiteralPath $slotAKernelPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($restoredBootHash -ne $oldBootHash -or
        $restoredKernelHash -ne $oldKernelHash -or
        $oldSlotKernelHash -ne $expectedOldSlotHash) {
        throw "USB recovery did not restore the original EFI payload bytes."
    }

    # The restore tool also stores a verified pre-restore safety snapshot.
    # It must be usable to move from the restored old version back to the new one.
    $safetyDirectory = Get-ChildItem -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Directory |
        Where-Object { $_.Name -like "before-restore-*" } |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if ($null -eq $safetyDirectory) { throw "Pre-restore safety snapshot was not created." }

    & $restoreTool -DriveLetter $driveLetter -BackupDirectory "$($driveLetter):\YVANO-UPDATE-BACKUPS\$($safetyDirectory.Name)"
    $forwardVersion = (Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($forwardVersion -ne "$targetVersion") { throw "Pre-restore safety snapshot did not restore the new version: $forwardVersion" }
    if ((Get-FileHash -LiteralPath $slotAKernelPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $updatedSlotKernelHash) {
        throw "Pre-restore safety snapshot did not restore the updated A/B Slot A kernel."
    }

    # First-release media may have no YVANO.VERSION marker. The updater must
    # accept an explicitly supplied current version and recovery must remove
    # the newly introduced marker while restoring the original binaries.
    Remove-Item -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Recurse -Force
    [IO.File]::WriteAllBytes((Join-Path $efiDirectory "BOOTX64.EFI"), $oldBootloader)
    [IO.File]::WriteAllBytes((Join-Path $efiDirectory "YVANO.EFI"), $oldKernel)
    Remove-Item -LiteralPath (Join-Path $usbRoot "EFI\YVANO") -Recurse -Force
    Remove-Item -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Force

    & $updater -DriveLetter $driveLetter -CurrentVersion "0.3.0" -TargetVersion "$targetVersion"
    if ((Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim() -ne "$targetVersion") {
        throw "A legacy USB did not receive the initial version marker."
    }
    $legacyBackup = Get-ChildItem -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Directory |
        Where-Object { $_.Name -like "from-0.3.0-to-$targetVersion-*" } |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if ($null -eq $legacyBackup) { throw "Legacy USB backup was not created." }
    $legacyManifest = Get-Content -LiteralPath (Join-Path $legacyBackup.FullName "backup-manifest.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    $legacyMarker = @($legacyManifest.files | Where-Object { $_.name -eq "YVANO.VERSION" })[0]
    if ($legacyMarker.existed -ne $false) { throw "Legacy USB backup incorrectly recorded a pre-existing version marker." }

    & $restoreTool -DriveLetter $driveLetter -BackupDirectory "$($driveLetter):\YVANO-UPDATE-BACKUPS\$($legacyBackup.Name)"
    if (Test-Path -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION")) {
        throw "Legacy USB recovery did not remove the version marker that was absent before update."
    }
    if ([Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $efiDirectory "BOOTX64.EFI"))) -ne [Convert]::ToBase64String($oldBootloader) -or
        [Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $efiDirectory "YVANO.EFI"))) -ne [Convert]::ToBase64String($oldKernel)) {
        throw "Legacy USB recovery did not restore the original EFI payload bytes."
    }

    Write-Host "USB updater + A/B slot sync + partial-write rollback + tamper rejection + reversible recovery + legacy-media recovery integration test: PASS" -ForegroundColor Green
}
finally {
    $env:Path = $oldPath
    if ($null -eq $oldFixture) { Remove-Item Env:YVANO_TEST_RELEASE_DIR -ErrorAction SilentlyContinue }
    else { $env:YVANO_TEST_RELEASE_DIR = $oldFixture }
    if ($null -eq $oldReleaseVersion) { Remove-Item Env:YVANO_TEST_RELEASE_VERSION -ErrorAction SilentlyContinue }
    else { $env:YVANO_TEST_RELEASE_VERSION = $oldReleaseVersion }
    if ($null -eq $oldReleaseVersion) { Remove-Item Env:YVANO_TEST_RELEASE_VERSION -ErrorAction SilentlyContinue }
    else { $env:YVANO_TEST_RELEASE_VERSION = $oldReleaseVersion }
    if ($driveMapped) {
        & $substPath ($driveLetter + ":") /D
    }
    Remove-Item function:\Get-Partition -ErrorAction SilentlyContinue
    Remove-Item function:\Get-Disk -ErrorAction SilentlyContinue
    Remove-Item function:\Get-Volume -ErrorAction SilentlyContinue
    Remove-Item function:\Read-Host -ErrorAction SilentlyContinue
    Remove-Item function:\Move-Item -ErrorAction SilentlyContinue
    Remove-Variable -Name YvanoUsbTestState -Scope Global -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $testRoot) {
        Remove-Item -LiteralPath $testRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
    $ConfirmPreference = $oldConfirmPreference
}
 -or [version]$targetVersion -le [version]'0.3.0') {
    throw "USB update integration test requires a manifest version newer than 0.3.0."
}
$packagePath = Join-Path $packageRoot ([string]$manifest.package.file)
if (-not (Test-Path -LiteralPath $packagePath -PathType Leaf)) { throw "Test fixture package not found: $packagePath" }

$testRoot = Join-Path $env:TEMP ("yvano-usb-integration-" + [Guid]::NewGuid().ToString("N"))
$usbRoot = Join-Path $testRoot "usb"
$efiDirectory = Join-Path $usbRoot "EFI\BOOT"
$slotADirectory = Join-Path $usbRoot "EFI\YVANO\A"
$slotAKernelPath = Join-Path $slotADirectory "YVANO.EFI"
$ghDirectory = Join-Path $testRoot "fake-gh"
New-Item -ItemType Directory -Path $efiDirectory -Force | Out-Null
New-Item -ItemType Directory -Path $slotADirectory -Force | Out-Null
New-Item -ItemType Directory -Path $ghDirectory -Force | Out-Null

$driveLetter = "Y"
if (Get-PSDrive -Name $driveLetter -ErrorAction SilentlyContinue) { $driveLetter = "X" }
if (Get-PSDrive -Name $driveLetter -ErrorAction SilentlyContinue) {
    throw "No free temporary drive letter (Y: or X:) is available."
}

$substPath = Join-Path $env:SystemRoot "System32\subst.exe"
& $substPath ($driveLetter + ":") $usbRoot
if ($LASTEXITCODE -ne 0) { throw "Could not map the virtual USB directory using SUBST." }
$driveMapped = $true

$oldBootloader = [byte[]](1..127)
$oldKernel = [byte[]](128..255)
$oldSlotKernel = [byte[]](1..128)
[IO.File]::WriteAllBytes((Join-Path $efiDirectory "BOOTX64.EFI"), $oldBootloader)
[IO.File]::WriteAllBytes((Join-Path $efiDirectory "YVANO.EFI"), $oldKernel)
[IO.File]::WriteAllBytes($slotAKernelPath, $oldSlotKernel)
[IO.File]::WriteAllText((Join-Path $efiDirectory "YVANO.VERSION"), ("0.3.0" + [Environment]::NewLine), [Text.Encoding]::ASCII)

function Get-Partition {
    [CmdletBinding()]
    param([string]$DriveLetter)
    [pscustomobject]@{ DiskNumber = 777 }
}
function Get-Disk {
    [CmdletBinding()]
    param([int]$Number)
    [pscustomobject]@{
        Number = $Number
        BusType = "USB"
        IsBoot = $false
        IsSystem = $false
        FriendlyName = "YVANO CI virtual USB"
        Size = 8GB
    }
}
function Get-Volume {
    [CmdletBinding()]
    param([string]$DriveLetter)
    [pscustomobject]@{
        DriveLetter = $DriveLetter
        FileSystem = "FAT32"
        SizeRemaining = 4GB
    }
}
function Read-Host {
    [CmdletBinding()]
    param([string]$Prompt)
    if ($Prompt -like "*YVANO-UPDATE*") { return "YVANO-UPDATE $driveLetter" }
    if ($Prompt -like "*YVANO-RESTORE*") { return "YVANO-RESTORE $driveLetter" }
    throw "Unexpected confirmation prompt in integration test: $Prompt"
}

$global:YvanoUsbTestState = @{ InjectMoveFailure = $false; MoveCallCount = 0 }
function Move-Item {
    [CmdletBinding()]
    param(
        [string]$LiteralPath,
        [string]$Destination,
        [switch]$Force
    )
    if ($global:YvanoUsbTestState.InjectMoveFailure) {
        $global:YvanoUsbTestState.MoveCallCount++
        if ($global:YvanoUsbTestState.MoveCallCount -eq 2) {
            throw "Injected test failure after the first EFI file was replaced."
        }
    }
    Microsoft.PowerShell.Management\Move-Item -LiteralPath $LiteralPath -Destination $Destination -Force:$Force
}

$ghCmd = @'
@echo off
pwsh -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0gh.ps1" %*
exit /b %ERRORLEVEL%
'@
[IO.File]::WriteAllText((Join-Path $ghDirectory "gh.cmd"), $ghCmd, [Text.Encoding]::ASCII)

$ghScript = @'
$ghArgs = @($args | ForEach-Object { [string]$_ })
if ($ghArgs.Count -eq 1 -and $ghArgs[0] -eq "--version") {
    Write-Output "gh version 2.52.0 (2027-01-02)"
    exit 0
}
if ($ghArgs.Count -ge 2 -and $ghArgs[0] -eq "auth" -and $ghArgs[1] -eq "status") {
    Write-Output "Logged in to github.com as yvano-ci-test"
    exit 0
}
if ($ghArgs.Count -ge 2 -and $ghArgs[0] -eq "attestation" -and $ghArgs[1] -eq "verify") {
    exit 0
}
if ($ghArgs.Count -ge 2 -and $ghArgs[0] -eq "release" -and $ghArgs[1] -eq "view") {
    Write-Output '{"tagName":"v$targetVersion","isDraft":false,"isPrerelease":false}'
    exit 0
}
if ($ghArgs.Count -ge 2 -and $ghArgs[0] -eq "release" -and $ghArgs[1] -eq "download") {
    $patternIndex = [Array]::IndexOf($ghArgs, "--pattern")
    $directoryIndex = [Array]::IndexOf($ghArgs, "--dir")
    if ($patternIndex -lt 0 -or $directoryIndex -lt 0) { exit 2 }
    $pattern = $ghArgs[$patternIndex + 1]
    $directory = $ghArgs[$directoryIndex + 1]
    $source = Join-Path $env:YVANO_TEST_RELEASE_DIR $pattern
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
        [Console]::Error.WriteLine("Fixture asset not found: $pattern")
        exit 3
    }
    Copy-Item -LiteralPath $source -Destination $directory -Force
    exit 0
}
[Console]::Error.WriteLine("Unsupported fake gh arguments: " + ($ghArgs -join " "))
exit 4
'@
[IO.File]::WriteAllText((Join-Path $ghDirectory "gh.ps1"), $ghScript, [Text.UTF8Encoding]::new($false))

$oldPath = $env:Path
$oldFixture = $env:YVANO_TEST_RELEASE_DIR
try {
    $env:Path = "$ghDirectory;$oldPath"
    $env:YVANO_TEST_RELEASE_DIR = $packageRoot

    $updater = Join-Path $PSScriptRoot "Update-Usb.ps1"
    $restoreTool = Join-Path $PSScriptRoot "Restore-Usb.ps1"

    # Force the second staged rename to fail. The first replacement must be
    # restored from the already verified backup before the script exits.
    $global:YvanoUsbTestState.InjectMoveFailure = $true
    $global:YvanoUsbTestState.MoveCallCount = 0
    $rollbackObserved = $false
    try {
        & $updater -DriveLetter $driveLetter -CurrentVersion "0.3.0" -TargetVersion "$targetVersion"
        throw "The injected partial-write failure did not stop the update."
    }
    catch {
        if ($_.Exception.Message -like "*önceki doğrulanmış dosyalar geri yüklendi*") {
            $rollbackObserved = $true
        }
        else { throw }
    }
    finally { $global:YvanoUsbTestState.InjectMoveFailure = $false }

    if (-not $rollbackObserved) { throw "Updater did not report successful automatic rollback." }
    $versionAfterFailure = (Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($versionAfterFailure -ne "0.3.0") { throw "Automatic rollback left a wrong version marker: $versionAfterFailure" }
    if ([Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $efiDirectory "BOOTX64.EFI"))) -ne [Convert]::ToBase64String($oldBootloader) -or
        [Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $efiDirectory "YVANO.EFI"))) -ne [Convert]::ToBase64String($oldKernel) -or
        [Convert]::ToBase64String([IO.File]::ReadAllBytes($slotAKernelPath)) -ne [Convert]::ToBase64String($oldSlotKernel)) {
        throw "Automatic rollback did not restore the original EFI files after an injected partial write."
    }

    Get-ChildItem -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Directory |
        Where-Object { $_.Name -like "from-0.3.0-to-$targetVersion-*" } |
        Remove-Item -Recurse -Force

    & $updater -DriveLetter $driveLetter -CurrentVersion "0.3.0" -TargetVersion "$targetVersion"
    $newVersion = (Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($newVersion -ne "$targetVersion") { throw "USB update did not advance the version marker: $newVersion" }

    $updatedBootloaderHash = (Get-FileHash -LiteralPath (Join-Path $efiDirectory "BOOTX64.EFI") -Algorithm SHA256).Hash.ToLowerInvariant()
    $updatedKernelHash = (Get-FileHash -LiteralPath (Join-Path $efiDirectory "YVANO.EFI") -Algorithm SHA256).Hash.ToLowerInvariant()
    $updatedSlotKernelHash = (Get-FileHash -LiteralPath $slotAKernelPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $expectedBootloaderHash = [string](@($manifest.payload | Where-Object { $_.path -eq "payload/yvano-bootloader.efi" })[0].sha256)
    $expectedKernelHash = [string](@($manifest.payload | Where-Object { $_.path -eq "payload/yvano-kernel.efi" })[0].sha256)
    if ($updatedBootloaderHash -ne $expectedBootloaderHash -or
        $updatedKernelHash -ne $expectedKernelHash -or
        $updatedSlotKernelHash -ne $expectedKernelHash) {
        throw "USB update payload hashes do not match the manifest."
    }

    $backupDirectory = Get-ChildItem -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Directory |
        Where-Object { $_.Name -like "from-0.3.0-to-$targetVersion-*" } |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if ($null -eq $backupDirectory) { throw "USB update backup directory was not created." }

    # Corrupt a disposable copy of the backup. Restore must reject it before
    # changing the currently installed $targetVersion EFI payload.
    $corruptBackupDirectory = Join-Path (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") "corrupt-restore-fixture"
    Copy-Item -LiteralPath $backupDirectory.FullName -Destination $corruptBackupDirectory -Recurse
    $corruptBootloader = Join-Path $corruptBackupDirectory "BOOTX64.EFI"
    $corruptBytes = [IO.File]::ReadAllBytes($corruptBootloader)
    $corruptBytes[0] = [byte]($corruptBytes[0] -bxor 0xFF)
    [IO.File]::WriteAllBytes($corruptBootloader, $corruptBytes)

    $corruptionRejected = $false
    try {
        & $restoreTool -DriveLetter $driveLetter -BackupDirectory "$($driveLetter):\YVANO-UPDATE-BACKUPS\corrupt-restore-fixture"
        throw "A corrupted backup was accepted by Restore-Usb.ps1."
    }
    catch {
        if ($_.Exception.Message -like "*bütünlük kontrolünden geçemedi*") {
            $corruptionRejected = $true
        }
        else { throw }
    }
    if (-not $corruptionRejected) { throw "Restore-Usb.ps1 did not reject the corrupted backup." }
    if ((Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim() -ne "$targetVersion") {
        throw "A rejected corrupted backup changed the current version marker."
    }
    if ((Get-FileHash -LiteralPath (Join-Path $efiDirectory "BOOTX64.EFI") -Algorithm SHA256).Hash.ToLowerInvariant() -ne $updatedBootloaderHash -or
        (Get-FileHash -LiteralPath (Join-Path $efiDirectory "YVANO.EFI") -Algorithm SHA256).Hash.ToLowerInvariant() -ne $updatedKernelHash -or
        (Get-FileHash -LiteralPath $slotAKernelPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $updatedSlotKernelHash) {
        throw "A rejected corrupted backup changed the current EFI payload."
    }

    Remove-Item -LiteralPath $corruptBackupDirectory -Recurse -Force

    & $restoreTool -DriveLetter $driveLetter -BackupDirectory "$($driveLetter):\YVANO-UPDATE-BACKUPS\$($backupDirectory.Name)"
    $restoredVersion = (Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($restoredVersion -ne "0.3.0") { throw "USB recovery did not restore the previous version marker: $restoredVersion" }

    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $oldBootHash = [BitConverter]::ToString($sha256.ComputeHash($oldBootloader)).Replace("-", "").ToLowerInvariant()
        $oldKernelHash = [BitConverter]::ToString($sha256.ComputeHash($oldKernel)).Replace("-", "").ToLowerInvariant()
        $expectedOldSlotHash = [BitConverter]::ToString($sha256.ComputeHash($oldSlotKernel)).Replace("-", "").ToLowerInvariant()
        }
    finally { $sha256.Dispose() }
    $restoredBootHash = (Get-FileHash -LiteralPath (Join-Path $efiDirectory "BOOTX64.EFI") -Algorithm SHA256).Hash.ToLowerInvariant()
    $restoredKernelHash = (Get-FileHash -LiteralPath (Join-Path $efiDirectory "YVANO.EFI") -Algorithm SHA256).Hash.ToLowerInvariant()
    $oldSlotKernelHash = (Get-FileHash -LiteralPath $slotAKernelPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($restoredBootHash -ne $oldBootHash -or
        $restoredKernelHash -ne $oldKernelHash -or
        $oldSlotKernelHash -ne $expectedOldSlotHash) {
        throw "USB recovery did not restore the original EFI payload bytes."
    }

    # The restore tool also stores a verified pre-restore safety snapshot.
    # It must be usable to move from the restored old version back to the new one.
    $safetyDirectory = Get-ChildItem -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Directory |
        Where-Object { $_.Name -like "before-restore-*" } |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if ($null -eq $safetyDirectory) { throw "Pre-restore safety snapshot was not created." }

    & $restoreTool -DriveLetter $driveLetter -BackupDirectory "$($driveLetter):\YVANO-UPDATE-BACKUPS\$($safetyDirectory.Name)"
    $forwardVersion = (Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($forwardVersion -ne "$targetVersion") { throw "Pre-restore safety snapshot did not restore the new version: $forwardVersion" }
    if ((Get-FileHash -LiteralPath $slotAKernelPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $updatedSlotKernelHash) {
        throw "Pre-restore safety snapshot did not restore the updated A/B Slot A kernel."
    }

    # First-release media may have no YVANO.VERSION marker. The updater must
    # accept an explicitly supplied current version and recovery must remove
    # the newly introduced marker while restoring the original binaries.
    Remove-Item -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Recurse -Force
    [IO.File]::WriteAllBytes((Join-Path $efiDirectory "BOOTX64.EFI"), $oldBootloader)
    [IO.File]::WriteAllBytes((Join-Path $efiDirectory "YVANO.EFI"), $oldKernel)
    Remove-Item -LiteralPath (Join-Path $usbRoot "EFI\YVANO") -Recurse -Force
    Remove-Item -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Force

    & $updater -DriveLetter $driveLetter -CurrentVersion "0.3.0" -TargetVersion "$targetVersion"
    if ((Get-Content -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION") -Raw -Encoding ASCII).Trim() -ne "$targetVersion") {
        throw "A legacy USB did not receive the initial version marker."
    }
    $legacyBackup = Get-ChildItem -LiteralPath (Join-Path $usbRoot "YVANO-UPDATE-BACKUPS") -Directory |
        Where-Object { $_.Name -like "from-0.3.0-to-$targetVersion-*" } |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if ($null -eq $legacyBackup) { throw "Legacy USB backup was not created." }
    $legacyManifest = Get-Content -LiteralPath (Join-Path $legacyBackup.FullName "backup-manifest.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    $legacyMarker = @($legacyManifest.files | Where-Object { $_.name -eq "YVANO.VERSION" })[0]
    if ($legacyMarker.existed -ne $false) { throw "Legacy USB backup incorrectly recorded a pre-existing version marker." }

    & $restoreTool -DriveLetter $driveLetter -BackupDirectory "$($driveLetter):\YVANO-UPDATE-BACKUPS\$($legacyBackup.Name)"
    if (Test-Path -LiteralPath (Join-Path $efiDirectory "YVANO.VERSION")) {
        throw "Legacy USB recovery did not remove the version marker that was absent before update."
    }
    if ([Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $efiDirectory "BOOTX64.EFI"))) -ne [Convert]::ToBase64String($oldBootloader) -or
        [Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $efiDirectory "YVANO.EFI"))) -ne [Convert]::ToBase64String($oldKernel)) {
        throw "Legacy USB recovery did not restore the original EFI payload bytes."
    }

    Write-Host "USB updater + A/B slot sync + partial-write rollback + tamper rejection + reversible recovery + legacy-media recovery integration test: PASS" -ForegroundColor Green
}
finally {
    $env:Path = $oldPath
    if ($null -eq $oldFixture) { Remove-Item Env:YVANO_TEST_RELEASE_DIR -ErrorAction SilentlyContinue }
    else { $env:YVANO_TEST_RELEASE_DIR = $oldFixture }
    if ($driveMapped) {
        & $substPath ($driveLetter + ":") /D
    }
    Remove-Item function:\Get-Partition -ErrorAction SilentlyContinue
    Remove-Item function:\Get-Disk -ErrorAction SilentlyContinue
    Remove-Item function:\Get-Volume -ErrorAction SilentlyContinue
    Remove-Item function:\Read-Host -ErrorAction SilentlyContinue
    Remove-Item function:\Move-Item -ErrorAction SilentlyContinue
    Remove-Variable -Name YvanoUsbTestState -Scope Global -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $testRoot) {
        Remove-Item -LiteralPath $testRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
    $ConfirmPreference = $oldConfirmPreference
}
