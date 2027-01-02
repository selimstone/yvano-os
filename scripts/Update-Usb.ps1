#Requires -RunAsAdministrator
#Requires -Version 5.1
[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = "High")]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z]$')]
    [string]$DriveLetter,
    [Parameter(Mandatory = $false)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$CurrentVersion,
    [Parameter(Mandatory = $false)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$TargetVersion
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$Repository = "selimstone/yvano-os"
$SignerWorkflow = ".github/workflows/release.yml"
$DriveLetter = $DriveLetter.ToUpperInvariant()
$DriveRoot = "$($DriveLetter):\"
$EfiBootDirectory = Join-Path $DriveRoot "EFI\BOOT"
$Stage = Join-Path $env:TEMP ("yvano-update-" + [Guid]::NewGuid().ToString("N"))

function Get-Sha256 {
    param([Parameter(Mandatory = $true)][string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
function Invoke-Gh {
    param([Parameter(Mandatory = $true)][string[]]$Arguments)
    $output = & gh @Arguments 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "GitHub CLI başarısız: gh $($Arguments -join ' ') $($output -join [Environment]::NewLine)"
    }
    return ($output -join [Environment]::NewLine)
}
function Assert-Attestation {
    param([Parameter(Mandatory = $true)][string]$Path)
    Write-Host "GitHub build provenance doğrulanıyor: $(Split-Path -Leaf $Path)"
    & gh attestation verify $Path --repo $Repository --signer-workflow $SignerWorkflow
    if ($LASTEXITCODE -ne 0) { throw "Artifact attestation doğrulanamadı. USB'ye yazılmadı." }
}
function Assert-AuthenticodeSigner {
    param([string]$Path, [string]$Thumbprint)
    $signature = Get-AuthenticodeSignature -FilePath $Path
    if ($null -eq $signature.SignerCertificate) { throw "EFI imzası bulunamadı: $Path" }
    if ($signature.SignerCertificate.Thumbprint -ne $Thumbprint) { throw "EFI imza sertifikası MOK ile eşleşmiyor: $Path" }
    if ([string]$signature.Status -in @("NotSigned", "HashMismatch")) { throw "EFI imza doğrulaması başarısız: $Path ($($signature.Status))" }
}

try {
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw "GitHub CLI bulunamadı. https://cli.github.com üzerinden kur." }
    $ghVersionLine = & gh --version 2>&1 | Select-Object -First 1
    if ([string]$ghVersionLine -match 'gh version (?<version>\d+\.\d+\.\d+)') {
        $ghVersion = [version]$Matches.version
    }
    else { throw "GitHub CLI sürümü okunamadı." }
    if ($ghVersion -lt [version]"2.49.0") { throw "Artifact attestation için GitHub CLI 2.49.0 veya üzeri gerekiyor." }
    $null = Invoke-Gh -Arguments @("auth", "status")

    if (-not (Test-Path -LiteralPath $DriveRoot -PathType Container)) { throw "$DriveRoot bulunamadı." }
    $partition = Get-Partition -DriveLetter $DriveLetter -ErrorAction Stop
    $disk = Get-Disk -Number $partition.DiskNumber -ErrorAction Stop
    if ([string]$disk.BusType -ne "USB") { throw "$($DriveLetter): aygıtı USB değil. İşlem durduruldu." }
    if ($disk.IsBoot -or $disk.IsSystem) { throw "Sistem/önyükleme diski tespit edildi. İşlem durduruldu." }
    $volume = Get-Volume -DriveLetter $DriveLetter -ErrorAction Stop
    if ([string]$volume.FileSystem -ne "FAT32") { throw "Yalnızca FAT32 EFI medyası desteklenir." }
    if (-not (Test-Path -LiteralPath $EfiBootDirectory -PathType Container)) { throw "EFI\BOOT klasörü bulunamadı; YVANO medyası değil." }

    $shimPath = Join-Path $EfiBootDirectory "BOOTX64.EFI"
    $grubPath = Join-Path $EfiBootDirectory "grubx64.efi"
    $kernelPath = Join-Path $EfiBootDirectory "YVANO.EFI"
    $mokManagerPath = Join-Path $EfiBootDirectory "mmx64.efi"
    $mokCertificatePath = Join-Path $EfiBootDirectory "YVANO-MOK.cer"
    $versionPath = Join-Path $EfiBootDirectory "YVANO.VERSION"
    if (-not (Test-Path -LiteralPath $kernelPath -PathType Leaf)) { throw "YVANO.EFI bulunamadı." }

    $hasShimLayout = (Test-Path -LiteralPath $shimPath -PathType Leaf) -and
        (Test-Path -LiteralPath $grubPath -PathType Leaf) -and
        (Test-Path -LiteralPath $mokManagerPath -PathType Leaf) -and
        (Test-Path -LiteralPath $mokCertificatePath -PathType Leaf)

    if ($hasShimLayout) {
        $secureBootMedia = $true
        $bootloaderDestination = $grubPath
        $bootloaderName = "grubx64.efi"
        $shimSignature = Get-AuthenticodeSignature -FilePath $shimPath
        if ($null -eq $shimSignature.SignerCertificate -or [string]$shimSignature.SignerCertificate.Issuer -notmatch "Microsoft Corporation UEFI CA 2011|Microsoft UEFI CA 2023") {
            throw "Shim beklenen Microsoft UEFI CA imzasına sahip değil."
        }
        $mokManagerSignature = Get-AuthenticodeSignature -FilePath $mokManagerPath
        if ($null -eq $mokManagerSignature.SignerCertificate -or [string]$mokManagerSignature.SignerCertificate.Issuer -notmatch "Fedora Secure Boot CA") {
            throw "MokManager beklenen Fedora Secure Boot CA imzasına sahip değil."
        }
        $usbMok = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($mokCertificatePath)
        $signingCertificate = Get-ChildItem -Path "Cert:\CurrentUser\My" | Where-Object {
            $_.Thumbprint -eq $usbMok.Thumbprint -and $_.HasPrivateKey -and
            $_.NotAfter -gt (Get-Date) -and $_.NotBefore -le (Get-Date)
        } | Select-Object -First 1
        if ($null -eq $signingCertificate) { throw "USB MOK sertifikasının özel anahtarı bu Windows kullanıcısında bulunamadı veya süresi dolmuş." }
        Assert-AuthenticodeSigner -Path $grubPath -Thumbprint $usbMok.Thumbprint
        Assert-AuthenticodeSigner -Path $kernelPath -Thumbprint $usbMok.Thumbprint
    }
    elseif ((Test-Path -LiteralPath $shimPath -PathType Leaf) -and
        -not (Test-Path -LiteralPath $grubPath) -and -not (Test-Path -LiteralPath $mokManagerPath)) {
        $secureBootMedia = $false
        $bootloaderDestination = $shimPath
        $bootloaderName = "BOOTX64.EFI"
        $signingCertificate = $null
    }
    else { throw "USB düzeni desteklenmiyor veya eksik." }

    if (Test-Path -LiteralPath $versionPath -PathType Leaf) {
        $detectedVersion = (Get-Content -LiteralPath $versionPath -Raw -Encoding ASCII).Trim()
        if ($detectedVersion -notmatch '^\d+\.\d+\.\d+$') { throw "YVANO.VERSION geçersiz." }
        if ($CurrentVersion -and $CurrentVersion -ne $detectedVersion) { throw "Girilen sürüm $CurrentVersion, USB sürümü $detectedVersion ile eşleşmiyor." }
        $CurrentVersion = $detectedVersion
    }
    elseif (-not $CurrentVersion) { throw "Eski USB için mevcut sürümü belirt: -CurrentVersion 0.3.0" }

    Write-Host "USB: Disk $($disk.Number), $($disk.FriendlyName), $([math]::Round($disk.Size / 1GB, 2)) GB"
    Write-Host "Mevcut sürüm: $CurrentVersion"
    Write-Host "Medya: $(if ($secureBootMedia) { 'Secure Boot / MOK' } else { 'Standart UEFI' })"

    $releaseArgs = @("release", "view", "--repo", $Repository, "--json", "tagName,isDraft,isPrerelease")
    if ($TargetVersion) { $releaseArgs = @("release", "view", "v$TargetVersion", "--repo", $Repository, "--json", "tagName,isDraft,isPrerelease") }
    $release = (Invoke-Gh -Arguments $releaseArgs) | ConvertFrom-Json
    if ($release.isDraft -or $release.isPrerelease) { throw "Taslak veya ön sürüm kabul edilmiyor." }
    $tag = [string]$release.tagName
    if ($tag -match '^v(?<version>\d+\.\d+\.\d+)$') {
        $releaseVersion = $Matches.version
    }
    else { throw "Release etiketi kararlı vMAJOR.MINOR.PATCH biçiminde değil." }
    if ($TargetVersion -and $TargetVersion -ne $releaseVersion) { throw "İstenen sürüm ile Release sürümü eşleşmiyor." }
    if ([version]$releaseVersion -le [version]$CurrentVersion) { throw "USB zaten bu sürümde veya daha yeni; downgrade/tekrar yükleme engellendi." }

    New-Item -ItemType Directory -Path $Stage -Force | Out-Null
    $null = Invoke-Gh -Arguments @("release", "download", $tag, "--repo", $Repository, "--pattern", "manifest.json", "--dir", $Stage)
    $manifestPath = Join-Path $Stage "manifest.json"
    if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) { throw "Release manifest.json indirilmedi." }
    Assert-Attestation -Path $manifestPath
    $manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json

    if ($manifest.schema_version -ne 1 -or $manifest.product -ne "YVANO OS" -or
        $manifest.repository -ne $Repository -or $manifest.release_tag -ne $tag -or
        $manifest.version -ne $releaseVersion -or $manifest.architecture -ne "x86_64" -or
        $manifest.firmware -ne "UEFI" -or $manifest.channel -ne "stable" -or
        $manifest.security.attestation_required -ne $true -or
        $manifest.security.attestation_workflow -ne $SignerWorkflow -or
        $manifest.security.secure_boot_signing -ne "target-usb-mok-private-key-required") {
        throw "Manifest ürün, sürüm, platform veya güvenlik politikasıyla eşleşmiyor."
    }
    $minimumVersion = [string]$manifest.minimum_supported_version
    if ($minimumVersion -notmatch '^\d+\.\d+\.\d+$' -or [version]$CurrentVersion -lt [version]$minimumVersion) {
        throw "Bu güncelleme $minimumVersion öncesi sürümlerden desteklenmiyor."
    }
    if ([version]$minimumVersion -gt [version]$releaseVersion) { throw "Manifest minimum sürümü hedef sürümden büyük." }

    $packageName = "yvano-os-$tag-uefi-update.zip"
    $packageUrl = "https://github.com/$Repository/releases/download/$tag/$packageName"
    if ($manifest.package.file -ne $packageName -or $manifest.package.download_url -ne $packageUrl) { throw "Manifest paket adı/URL hatalı." }
    if ([int64]$manifest.package.size_bytes -le 0 -or [string]$manifest.package.sha256 -notmatch '^[a-f0-9]{64}$') {
        throw "Manifest paket boyutu veya SHA-256 değeri geçersiz."
    }

    $expectedPayload = @("payload/yvano-bootloader.efi", "payload/yvano-kernel.efi", "payload/YVANO.VERSION")
    if (@($manifest.payload).Count -ne 3) { throw "Manifest payload listesi eksik/fazla." }
    foreach ($entry in $manifest.payload) {
        if ($entry.path -notin $expectedPayload -or [int64]$entry.size_bytes -le 0 -or [string]$entry.sha256 -notmatch '^[a-f0-9]{64}$') {
            throw "Manifest payload girdisi geçersiz."
        }
    }
    foreach ($path in $expectedPayload) {
        if (@($manifest.payload | Where-Object { $_.path -eq $path }).Count -ne 1) { throw "Manifest $path dosyasını tam bir kez içermeli." }
    }

    $null = Invoke-Gh -Arguments @("release", "download", $tag, "--repo", $Repository, "--pattern", $packageName, "--dir", $Stage)
    $packagePath = Join-Path $Stage $packageName
    if (-not (Test-Path -LiteralPath $packagePath -PathType Leaf)) { throw "Update ZIP indirilemedi." }
    if ((Get-Item -LiteralPath $packagePath).Length -ne [int64]$manifest.package.size_bytes) { throw "ZIP boyutu manifest ile eşleşmiyor." }
    if ((Get-Sha256 -Path $packagePath) -ne [string]$manifest.package.sha256) { throw "ZIP SHA-256 doğrulaması başarısız." }
    Assert-Attestation -Path $packagePath

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($packagePath)
    try {
        $archiveFiles = @($archive.Entries | Where-Object { -not $_.FullName.EndsWith("/") } | ForEach-Object { $_.FullName })
        if ($archiveFiles.Count -ne 3) { throw "ZIP beklenmeyen sayıda dosya içeriyor." }
        foreach ($archiveFile in $archiveFiles) {
            if ($archiveFile -notin $expectedPayload -or $archiveFile.Contains("\") -or $archiveFile.Contains("..")) {
                throw "ZIP güvenli olmayan/beklenmeyen bir yol içeriyor: $archiveFile"
            }
        }
    }
    finally { $archive.Dispose() }

    $extractDirectory = Join-Path $Stage "extracted"
    Expand-Archive -LiteralPath $packagePath -DestinationPath $extractDirectory -Force
    foreach ($entry in $manifest.payload) {
        $localPath = Join-Path $extractDirectory ($entry.path -replace '/', [IO.Path]::DirectorySeparatorChar)
        if (-not (Test-Path -LiteralPath $localPath -PathType Leaf)) { throw "Paket içeriği eksik: $($entry.path)" }
        if ((Get-Item -LiteralPath $localPath).Length -ne [int64]$entry.size_bytes -or
            (Get-Sha256 -Path $localPath) -ne [string]$entry.sha256) { throw "Paket dosyası doğrulanamadı: $($entry.path)" }
    }

    if ($secureBootMedia) {
        $newFiles = @((Join-Path $extractDirectory "payload\yvano-bootloader.efi"), (Join-Path $extractDirectory "payload\yvano-kernel.efi"))
        foreach ($file in $newFiles) {
            $null = Set-AuthenticodeSignature -FilePath $file -Certificate $signingCertificate -HashAlgorithm SHA256
            Assert-AuthenticodeSigner -Path $file -Thumbprint $signingCertificate.Thumbprint
        }
    }

    $targets = @(
        [ordered]@{ source = (Join-Path $extractDirectory "payload\yvano-bootloader.efi"); destination = $bootloaderDestination; backup_name = $bootloaderName; existed = $true },
        [ordered]@{ source = (Join-Path $extractDirectory "payload\yvano-kernel.efi"); destination = $kernelPath; backup_name = "YVANO.EFI"; existed = $true },
        [ordered]@{ source = (Join-Path $extractDirectory "payload\YVANO.VERSION"); destination = $versionPath; backup_name = "YVANO.VERSION"; existed = (Test-Path -LiteralPath $versionPath -PathType Leaf) }
    )
    # The ZIP is downloaded to the Windows host, not to the USB. Estimate
    # actual USB writes from the uncompressed payload and existing backups.
    $estimatedWriteBytes = [int64](8MB)
    foreach ($target in $targets) {
        $payloadName = switch ($target.backup_name) {
            "BOOTX64.EFI" { "payload/yvano-bootloader.efi"; break }
            "grubx64.efi" { "payload/yvano-bootloader.efi"; break }
            "YVANO.EFI" { "payload/yvano-kernel.efi"; break }
            "YVANO.VERSION" { "payload/YVANO.VERSION"; break }
        }
        $payloadEntry = @($manifest.payload | Where-Object { $_.path -eq $payloadName }) | Select-Object -First 1
        if ($null -eq $payloadEntry) { throw "USB alan hesabı için payload metadata'sı eksik: $payloadName" }
        $estimatedWriteBytes += [int64]$payloadEntry.size_bytes
        if (Test-Path -LiteralPath $target.destination -PathType Leaf) {
            $estimatedWriteBytes += [int64](Get-Item -LiteralPath $target.destination).Length
        }
    }
    if ([int64]$volume.SizeRemaining -lt $estimatedWriteBytes) {
        throw "USB üzerinde güncelleme staging ve geri dönüş yedeği için yeterli alan yok. Gerekli yaklaşık alan: $estimatedWriteBytes bytes."
    }

    Write-Host "Güncelleme: $CurrentVersion -> $releaseVersion"
    Write-Host "Paket: $([math]::Round($manifest.package.size_bytes / 1MB, 2)) MB"
    Write-Host "USB: $($DriveLetter):, $($disk.FriendlyName)"
    Write-Host "Secure Boot medya: $secureBootMedia"
    Write-Host "Korunacak: shim, MokManager, MOK sertifikası ve diğer dosyalar"

    if ($WhatIfPreference) { Write-Host "WhatIf: doğrulama tamamlandı; USB'ye yazılmadı."; return }
    $confirmation = Read-Host "Devam etmek için YVANO-UPDATE $DriveLetter yaz"
    if ($confirmation -cne "YVANO-UPDATE $DriveLetter") { throw "Onay eşleşmedi. USB değiştirilmedi." }
    if (-not $PSCmdlet.ShouldProcess("$($DriveLetter): $($disk.FriendlyName)", "YVANO OS $releaseVersion güncellemesini uygula")) { return }

    $timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
    $backupDirectory = Join-Path $DriveRoot "YVANO-UPDATE-BACKUPS\from-$CurrentVersion-to-$releaseVersion-$timestamp"
    $usbStageDirectory = Join-Path $EfiBootDirectory (".yvano-update-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $backupDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path $usbStageDirectory -Force | Out-Null
    $backupEntries = @()
    $writeStarted = $false
    try {
        foreach ($target in $targets) {
            $existsBeforeUpdate = Test-Path -LiteralPath $target.destination -PathType Leaf
            if ($existsBeforeUpdate -ne [bool]$target.existed) {
                throw "USB dosya durumu güncelleme öncesi değişti: $($target.backup_name)"
            }

            if ($existsBeforeUpdate) {
                $backupFile = Join-Path $backupDirectory $target.backup_name
                Copy-Item -LiteralPath $target.destination -Destination $backupFile -Force
                $backupItem = Get-Item -LiteralPath $backupFile
                $sourceItem = Get-Item -LiteralPath $target.destination
                $backupHash = Get-Sha256 -Path $backupFile
                if ($backupItem.Length -ne $sourceItem.Length -or $backupHash -ne (Get-Sha256 -Path $target.destination)) {
                    throw "Geri dönüş yedeği doğrulanamadı: $($target.backup_name)"
                }
                $backupEntries += [ordered]@{
                    name       = $target.backup_name
                    existed    = $true
                    size_bytes = [int64]$backupItem.Length
                    sha256     = $backupHash
                }
            }
            else {
                $backupEntries += [ordered]@{
                    name       = $target.backup_name
                    existed    = $false
                    size_bytes = 0
                    sha256     = ""
                }
            }

            $stagedFile = Join-Path $usbStageDirectory $target.backup_name
            Copy-Item -LiteralPath $target.source -Destination $stagedFile -Force
            if ((Get-Item -LiteralPath $stagedFile).Length -ne (Get-Item -LiteralPath $target.source).Length -or
                (Get-Sha256 -Path $stagedFile) -ne (Get-Sha256 -Path $target.source)) {
                throw "USB staging kopyası doğrulanamadı: $($target.backup_name)"
            }
        }

        $backupManifest = [ordered]@{
            schema_version = 1
            product = "YVANO OS"
            repository = $Repository
            from_version = $CurrentVersion
            to_version = $releaseVersion
            created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            secure_boot = [bool]$secureBootMedia
            files = @($backupEntries)
        }
        $backupManifestPath = Join-Path $backupDirectory "backup-manifest.json"
        [IO.File]::WriteAllText(
            $backupManifestPath,
            (($backupManifest | ConvertTo-Json -Depth 8) + [Environment]::NewLine),
            [Text.UTF8Encoding]::new($false)
        )
        $checkedBackupManifest = Get-Content -LiteralPath $backupManifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($checkedBackupManifest.schema_version -ne 1 -or
            $checkedBackupManifest.repository -ne $Repository -or
            @($checkedBackupManifest.files).Count -ne 3) {
            throw "Geri dönüş manifesti doğrulanamadı."
        }

        # All new bytes are staged and checked on the destination volume first.
        # The version marker is deliberately the last file in $targets.
        $writeStarted = $true
        foreach ($target in $targets) {
            $stagedFile = Join-Path $usbStageDirectory $target.backup_name
            if (-not (Test-Path -LiteralPath $stagedFile -PathType Leaf)) {
                throw "USB stage dosyası eksik: $($target.backup_name)"
            }
            Move-Item -LiteralPath $stagedFile -Destination $target.destination -Force
        }
        if ((Get-Content -LiteralPath $versionPath -Raw -Encoding ASCII).Trim() -ne $releaseVersion) { throw "Yeni sürüm işaretçisi doğrulanamadı." }
        if ($secureBootMedia) {
            Assert-AuthenticodeSigner -Path $bootloaderDestination -Thumbprint $signingCertificate.Thumbprint
            Assert-AuthenticodeSigner -Path $kernelPath -Thumbprint $signingCertificate.Thumbprint
        }
        else {
            $bootHash = [string](@($manifest.payload | Where-Object { $_.path -eq "payload/yvano-bootloader.efi" })[0].sha256)
            $kernelHash = [string](@($manifest.payload | Where-Object { $_.path -eq "payload/yvano-kernel.efi" })[0].sha256)
            if ((Get-Sha256 -Path $bootloaderDestination) -ne $bootHash -or (Get-Sha256 -Path $kernelPath) -ne $kernelHash) {
                throw "USB'deki güncellenmiş EFI dosyalarının SHA-256 değeri eşleşmiyor."
            }
        }
        Write-Host "USB güncellemesi tamamlandı: $CurrentVersion -> $releaseVersion" -ForegroundColor Green
        Write-Host "Geri dönüş yedeği: $backupDirectory"
        Write-Host "Geri yükleme: .\scripts\Restore-Usb.ps1 -DriveLetter $DriveLetter -BackupDirectory `"$backupDirectory`""
        Write-Warning "A/B atomik rollback ve güç kesintisine karşı bootloader seviyesinde kurtarma henüz yok. Yedek manuel kurtarma içindir."
    }
    catch {
        if (-not $writeStarted) {
            throw "Güncelleme USB'ye yazma aşamasına ulaşmadan durduruldu; mevcut EFI dosyaları değiştirilmedi. Hata: $($_.Exception.Message)"
        }

        Write-Warning "Güncelleme başarısız. Önceden doğrulanan yedekler geri yükleniyor."
        $restoreErrors = @()
        foreach ($target in $targets) {
            $backupFile = Join-Path $backupDirectory $target.backup_name
            $entry = @($backupEntries | Where-Object { $_.name -eq $target.backup_name }) | Select-Object -First 1
            try {
                if ($null -eq $entry) { throw "Yedek metadata'sı bulunamadı: $($target.backup_name)" }
                if ($entry.existed) {
                    if (-not (Test-Path -LiteralPath $backupFile -PathType Leaf) -or
                        (Get-Item -LiteralPath $backupFile).Length -ne [int64]$entry.size_bytes -or
                        (Get-Sha256 -Path $backupFile) -ne [string]$entry.sha256) {
                        throw "Yedek bütünlük kontrolü başarısız; dosya geri yazılmadı: $($target.backup_name)"
                    }
                    Copy-Item -LiteralPath $backupFile -Destination $target.destination -Force
                    if ((Get-Item -LiteralPath $target.destination).Length -ne [int64]$entry.size_bytes -or
                        (Get-Sha256 -Path $target.destination) -ne [string]$entry.sha256) {
                        throw "Geri yüklenen dosya doğrulanamadı: $($target.backup_name)"
                    }
                }
                elseif (Test-Path -LiteralPath $target.destination) {
                    Remove-Item -LiteralPath $target.destination -Force
                }
            }
            catch { $restoreErrors += $_.Exception.Message }
        }
        if ($restoreErrors.Count -gt 0) { throw "Geri yükleme tamamlanamadı. Yedek: $backupDirectory. $($restoreErrors -join '; ')" }
        throw "Güncelleme başarısız; önceki doğrulanmış dosyalar geri yüklendi. Yedek: $backupDirectory. Hata: $($_.Exception.Message)"
    }
    finally {
        if (Test-Path -LiteralPath $usbStageDirectory) { Remove-Item -LiteralPath $usbStageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
finally {
    if (Test-Path -LiteralPath $Stage) { Remove-Item -LiteralPath $Stage -Recurse -Force -ErrorAction SilentlyContinue }
}
) {
        $releaseVersion = $Matches.version
    }
    else { throw "Release etiketi kararlı vMAJOR.MINOR.PATCH biçiminde değil." }
    if ($TargetVersion -and $TargetVersion -ne $releaseVersion) { throw "İstenen sürüm ile Release sürümü eşleşmiyor." }
    if ([version]$releaseVersion -le [version]$CurrentVersion) { throw "USB zaten bu sürümde veya daha yeni; downgrade/tekrar yükleme engellendi." }

    New-Item -ItemType Directory -Path $Stage -Force | Out-Null
    $null = Invoke-Gh -Arguments @("release", "download", $tag, "--repo", $Repository, "--pattern", "manifest.json", "--dir", $Stage)
    $manifestPath = Join-Path $Stage "manifest.json"
    if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) { throw "Release manifest.json indirilmedi." }
    Assert-Attestation -Path $manifestPath
    $manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json

    if ($manifest.schema_version -ne 1 -or $manifest.product -ne "YVANO OS" -or
        $manifest.repository -ne $Repository -or $manifest.release_tag -ne $tag -or
        $manifest.version -ne $releaseVersion -or $manifest.architecture -ne "x86_64" -or
        $manifest.firmware -ne "UEFI" -or $manifest.channel -ne "stable" -or
        $manifest.security.attestation_required -ne $true -or
        $manifest.security.attestation_workflow -ne $SignerWorkflow -or
        $manifest.security.secure_boot_signing -ne "target-usb-mok-private-key-required") {
        throw "Manifest ürün, sürüm, platform veya güvenlik politikasıyla eşleşmiyor."
    }
    $minimumVersion = [string]$manifest.minimum_supported_version
    if ($minimumVersion -notmatch '^\d+\.\d+\.\d+$' -or [version]$CurrentVersion -lt [version]$minimumVersion) {
        throw "Bu güncelleme $minimumVersion öncesi sürümlerden desteklenmiyor."
    }
    if ([version]$minimumVersion -gt [version]$releaseVersion) { throw "Manifest minimum sürümü hedef sürümden büyük." }

    $packageName = "yvano-os-$tag-uefi-update.zip"
    $packageUrl = "https://github.com/$Repository/releases/download/$tag/$packageName"
    if ($manifest.package.file -ne $packageName -or $manifest.package.download_url -ne $packageUrl) { throw "Manifest paket adı/URL hatalı." }
    if ([int64]$manifest.package.size_bytes -le 0 -or [string]$manifest.package.sha256 -notmatch '^[a-f0-9]{64}$') {
        throw "Manifest paket boyutu veya SHA-256 değeri geçersiz."
    }

    $expectedPayload = @("payload/yvano-bootloader.efi", "payload/yvano-kernel.efi", "payload/YVANO.VERSION")
    if (@($manifest.payload).Count -ne 3) { throw "Manifest payload listesi eksik/fazla." }
    foreach ($entry in $manifest.payload) {
        if ($entry.path -notin $expectedPayload -or [int64]$entry.size_bytes -le 0 -or [string]$entry.sha256 -notmatch '^[a-f0-9]{64}$') {
            throw "Manifest payload girdisi geçersiz."
        }
    }
    foreach ($path in $expectedPayload) {
        if (@($manifest.payload | Where-Object { $_.path -eq $path }).Count -ne 1) { throw "Manifest $path dosyasını tam bir kez içermeli." }
    }

    $null = Invoke-Gh -Arguments @("release", "download", $tag, "--repo", $Repository, "--pattern", $packageName, "--dir", $Stage)
    $packagePath = Join-Path $Stage $packageName
    if (-not (Test-Path -LiteralPath $packagePath -PathType Leaf)) { throw "Update ZIP indirilemedi." }
    if ((Get-Item -LiteralPath $packagePath).Length -ne [int64]$manifest.package.size_bytes) { throw "ZIP boyutu manifest ile eşleşmiyor." }
    if ((Get-Sha256 -Path $packagePath) -ne [string]$manifest.package.sha256) { throw "ZIP SHA-256 doğrulaması başarısız." }
    Assert-Attestation -Path $packagePath

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($packagePath)
    try {
        $archiveFiles = @($archive.Entries | Where-Object { -not $_.FullName.EndsWith("/") } | ForEach-Object { $_.FullName })
        if ($archiveFiles.Count -ne 3) { throw "ZIP beklenmeyen sayıda dosya içeriyor." }
        foreach ($archiveFile in $archiveFiles) {
            if ($archiveFile -notin $expectedPayload -or $archiveFile.Contains("\") -or $archiveFile.Contains("..")) {
                throw "ZIP güvenli olmayan/beklenmeyen bir yol içeriyor: $archiveFile"
            }
        }
    }
    finally { $archive.Dispose() }

    $extractDirectory = Join-Path $Stage "extracted"
    Expand-Archive -LiteralPath $packagePath -DestinationPath $extractDirectory -Force
    foreach ($entry in $manifest.payload) {
        $localPath = Join-Path $extractDirectory ($entry.path -replace '/', [IO.Path]::DirectorySeparatorChar)
        if (-not (Test-Path -LiteralPath $localPath -PathType Leaf)) { throw "Paket içeriği eksik: $($entry.path)" }
        if ((Get-Item -LiteralPath $localPath).Length -ne [int64]$entry.size_bytes -or
            (Get-Sha256 -Path $localPath) -ne [string]$entry.sha256) { throw "Paket dosyası doğrulanamadı: $($entry.path)" }
    }

    if ($secureBootMedia) {
        $newFiles = @((Join-Path $extractDirectory "payload\yvano-bootloader.efi"), (Join-Path $extractDirectory "payload\yvano-kernel.efi"))
        foreach ($file in $newFiles) {
            $null = Set-AuthenticodeSignature -FilePath $file -Certificate $signingCertificate -HashAlgorithm SHA256
            Assert-AuthenticodeSigner -Path $file -Thumbprint $signingCertificate.Thumbprint
        }
    }

    $targets = @(
        [ordered]@{ source = (Join-Path $extractDirectory "payload\yvano-bootloader.efi"); destination = $bootloaderDestination; backup_name = $bootloaderName; existed = $true },
        [ordered]@{ source = (Join-Path $extractDirectory "payload\yvano-kernel.efi"); destination = $kernelPath; backup_name = "YVANO.EFI"; existed = $true },
        [ordered]@{ source = (Join-Path $extractDirectory "payload\YVANO.VERSION"); destination = $versionPath; backup_name = "YVANO.VERSION"; existed = (Test-Path -LiteralPath $versionPath -PathType Leaf) }
    )
    $estimatedWriteBytes = [int64]$manifest.package.size_bytes * 2 + 16MB
    if ([int64]$volume.SizeRemaining -lt $estimatedWriteBytes) { throw "USB üzerinde indirme ve yedek için yeterli alan yok." }

    Write-Host "Güncelleme: $CurrentVersion -> $releaseVersion"
    Write-Host "Paket: $([math]::Round($manifest.package.size_bytes / 1MB, 2)) MB"
    Write-Host "USB: $($DriveLetter):, $($disk.FriendlyName)"
    Write-Host "Secure Boot medya: $secureBootMedia"
    Write-Host "Korunacak: shim, MokManager, MOK sertifikası ve diğer dosyalar"

    if ($WhatIfPreference) { Write-Host "WhatIf: doğrulama tamamlandı; USB'ye yazılmadı."; return }
    $confirmation = Read-Host "Devam etmek için YVANO-UPDATE $DriveLetter yaz"
    if ($confirmation -cne "YVANO-UPDATE $DriveLetter") { throw "Onay eşleşmedi. USB değiştirilmedi." }
    if (-not $PSCmdlet.ShouldProcess("$($DriveLetter): $($disk.FriendlyName)", "YVANO OS $releaseVersion güncellemesini uygula")) { return }

    $timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
    $backupDirectory = Join-Path $DriveRoot "YVANO-UPDATE-BACKUPS\from-$CurrentVersion-to-$releaseVersion-$timestamp"
    $usbStageDirectory = Join-Path $EfiBootDirectory (".yvano-update-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $backupDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path $usbStageDirectory -Force | Out-Null
    $backupEntries = @()
    $writeStarted = $false
    try {
        foreach ($target in $targets) {
            $existsBeforeUpdate = Test-Path -LiteralPath $target.destination -PathType Leaf
            if ($existsBeforeUpdate -ne [bool]$target.existed) {
                throw "USB dosya durumu güncelleme öncesi değişti: $($target.backup_name)"
            }

            if ($existsBeforeUpdate) {
                $backupFile = Join-Path $backupDirectory $target.backup_name
                Copy-Item -LiteralPath $target.destination -Destination $backupFile -Force
                $backupItem = Get-Item -LiteralPath $backupFile
                $sourceItem = Get-Item -LiteralPath $target.destination
                $backupHash = Get-Sha256 -Path $backupFile
                if ($backupItem.Length -ne $sourceItem.Length -or $backupHash -ne (Get-Sha256 -Path $target.destination)) {
                    throw "Geri dönüş yedeği doğrulanamadı: $($target.backup_name)"
                }
                $backupEntries += [ordered]@{
                    name       = $target.backup_name
                    existed    = $true
                    size_bytes = [int64]$backupItem.Length
                    sha256     = $backupHash
                }
            }
            else {
                $backupEntries += [ordered]@{
                    name       = $target.backup_name
                    existed    = $false
                    size_bytes = 0
                    sha256     = ""
                }
            }

            $stagedFile = Join-Path $usbStageDirectory $target.backup_name
            Copy-Item -LiteralPath $target.source -Destination $stagedFile -Force
            if ((Get-Item -LiteralPath $stagedFile).Length -ne (Get-Item -LiteralPath $target.source).Length -or
                (Get-Sha256 -Path $stagedFile) -ne (Get-Sha256 -Path $target.source)) {
                throw "USB staging kopyası doğrulanamadı: $($target.backup_name)"
            }
        }

        $backupManifest = [ordered]@{
            schema_version = 1
            product = "YVANO OS"
            repository = $Repository
            from_version = $CurrentVersion
            to_version = $releaseVersion
            created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            secure_boot = [bool]$secureBootMedia
            files = @($backupEntries)
        }
        $backupManifestPath = Join-Path $backupDirectory "backup-manifest.json"
        [IO.File]::WriteAllText(
            $backupManifestPath,
            (($backupManifest | ConvertTo-Json -Depth 8) + [Environment]::NewLine),
            [Text.UTF8Encoding]::new($false)
        )
        $checkedBackupManifest = Get-Content -LiteralPath $backupManifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($checkedBackupManifest.schema_version -ne 1 -or
            $checkedBackupManifest.repository -ne $Repository -or
            @($checkedBackupManifest.files).Count -ne 3) {
            throw "Geri dönüş manifesti doğrulanamadı."
        }

        # All new bytes are staged and checked on the destination volume first.
        # The version marker is deliberately the last file in $targets.
        $writeStarted = $true
        foreach ($target in $targets) {
            $stagedFile = Join-Path $usbStageDirectory $target.backup_name
            if (-not (Test-Path -LiteralPath $stagedFile -PathType Leaf)) {
                throw "USB stage dosyası eksik: $($target.backup_name)"
            }
            Move-Item -LiteralPath $stagedFile -Destination $target.destination -Force
        }
        if ((Get-Content -LiteralPath $versionPath -Raw -Encoding ASCII).Trim() -ne $releaseVersion) { throw "Yeni sürüm işaretçisi doğrulanamadı." }
        if ($secureBootMedia) {
            Assert-AuthenticodeSigner -Path $bootloaderDestination -Thumbprint $signingCertificate.Thumbprint
            Assert-AuthenticodeSigner -Path $kernelPath -Thumbprint $signingCertificate.Thumbprint
        }
        else {
            $bootHash = [string](@($manifest.payload | Where-Object { $_.path -eq "payload/yvano-bootloader.efi" })[0].sha256)
            $kernelHash = [string](@($manifest.payload | Where-Object { $_.path -eq "payload/yvano-kernel.efi" })[0].sha256)
            if ((Get-Sha256 -Path $bootloaderDestination) -ne $bootHash -or (Get-Sha256 -Path $kernelPath) -ne $kernelHash) {
                throw "USB'deki güncellenmiş EFI dosyalarının SHA-256 değeri eşleşmiyor."
            }
        }
        Write-Host "USB güncellemesi tamamlandı: $CurrentVersion -> $releaseVersion" -ForegroundColor Green
        Write-Host "Geri dönüş yedeği: $backupDirectory"
        Write-Host "Geri yükleme: .\scripts\Restore-Usb.ps1 -DriveLetter $DriveLetter -BackupDirectory `"$backupDirectory`""
        Write-Warning "A/B atomik rollback ve güç kesintisine karşı bootloader seviyesinde kurtarma henüz yok. Yedek manuel kurtarma içindir."
    }
    catch {
        if (-not $writeStarted) {
            throw "Güncelleme USB'ye yazma aşamasına ulaşmadan durduruldu; mevcut EFI dosyaları değiştirilmedi. Hata: $($_.Exception.Message)"
        }

        Write-Warning "Güncelleme başarısız. Önceden doğrulanan yedekler geri yükleniyor."
        $restoreErrors = @()
        foreach ($target in $targets) {
            $backupFile = Join-Path $backupDirectory $target.backup_name
            $entry = @($backupEntries | Where-Object { $_.name -eq $target.backup_name }) | Select-Object -First 1
            try {
                if ($null -eq $entry) { throw "Yedek metadata'sı bulunamadı: $($target.backup_name)" }
                if ($entry.existed) {
                    if (-not (Test-Path -LiteralPath $backupFile -PathType Leaf) -or
                        (Get-Item -LiteralPath $backupFile).Length -ne [int64]$entry.size_bytes -or
                        (Get-Sha256 -Path $backupFile) -ne [string]$entry.sha256) {
                        throw "Yedek bütünlük kontrolü başarısız; dosya geri yazılmadı: $($target.backup_name)"
                    }
                    Copy-Item -LiteralPath $backupFile -Destination $target.destination -Force
                    if ((Get-Item -LiteralPath $target.destination).Length -ne [int64]$entry.size_bytes -or
                        (Get-Sha256 -Path $target.destination) -ne [string]$entry.sha256) {
                        throw "Geri yüklenen dosya doğrulanamadı: $($target.backup_name)"
                    }
                }
                elseif (Test-Path -LiteralPath $target.destination) {
                    Remove-Item -LiteralPath $target.destination -Force
                }
            }
            catch { $restoreErrors += $_.Exception.Message }
        }
        if ($restoreErrors.Count -gt 0) { throw "Geri yükleme tamamlanamadı. Yedek: $backupDirectory. $($restoreErrors -join '; ')" }
        throw "Güncelleme başarısız; önceki doğrulanmış dosyalar geri yüklendi. Yedek: $backupDirectory. Hata: $($_.Exception.Message)"
    }
    finally {
        if (Test-Path -LiteralPath $usbStageDirectory) { Remove-Item -LiteralPath $usbStageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
finally {
    if (Test-Path -LiteralPath $Stage) { Remove-Item -LiteralPath $Stage -Recurse -Force -ErrorAction SilentlyContinue }
}
