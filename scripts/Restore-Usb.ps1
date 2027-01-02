#Requires -RunAsAdministrator
#Requires -Version 5.1
[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = "Medium")]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[A-Za-z]$')]
    [string]$DriveLetter,
    [Parameter(Mandatory = $true)]
    [string]$BackupDirectory
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$Repository = "selimstone/yvano-os"
$DriveLetter = $DriveLetter.ToUpperInvariant()
$DriveRoot = "$($DriveLetter):\"
$EfiBootDirectory = Join-Path $DriveRoot "EFI\BOOT"
$BackupRoot = Join-Path $DriveRoot "YVANO-UPDATE-BACKUPS"
$stageDirectory = $null

function Get-Sha256 {
    param([Parameter(Mandatory = $true)][string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

try {
    $partition = Get-Partition -DriveLetter $DriveLetter -ErrorAction Stop
    $disk = Get-Disk -Number $partition.DiskNumber -ErrorAction Stop
    if ([string]$disk.BusType -ne "USB") { throw ($DriveLetter + ": aygıtı USB değil. Geri yükleme durduruldu.") }
    if ($disk.IsBoot -or $disk.IsSystem) { throw "Sistem/önyükleme diski tespit edildi. Geri yükleme durduruldu." }
    $volume = Get-Volume -DriveLetter $DriveLetter -ErrorAction Stop
    if ([string]$volume.FileSystem -ne "FAT32") { throw "Yalnızca FAT32 YVANO EFI medyası desteklenir." }
    if (-not (Test-Path -LiteralPath $EfiBootDirectory -PathType Container)) { throw "EFI\BOOT klasörü bulunamadı." }
    if (-not (Test-Path -LiteralPath $BackupRoot -PathType Container)) { throw "YVANO-UPDATE-BACKUPS klasörü bulunamadı." }

    $backupFullPath = [IO.Path]::GetFullPath((Resolve-Path -LiteralPath $BackupDirectory -ErrorAction Stop).Path)
    $backupRootPrefix = [IO.Path]::GetFullPath($BackupRoot).TrimEnd('\') + '\'
    if (-not $backupFullPath.StartsWith($backupRootPrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Yedek klasörü seçilen USB içindeki YVANO-UPDATE-BACKUPS altında olmalıdır."
    }

    $manifestPath = Join-Path $backupFullPath "backup-manifest.json"
    if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) { throw "backup-manifest.json bulunamadı." }
    $manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $fromVersion = [string]$manifest.from_version
    $toVersion = [string]$manifest.to_version
    if ($manifest.schema_version -ne 1 -or
        $manifest.product -ne "YVANO OS" -or
        $manifest.repository -ne $Repository -or
        $fromVersion -notmatch '^\d+\.\d+\.\d+

    $secureBoot = [bool]$manifest.secure_boot
    $currentVersionPath = Join-Path $EfiBootDirectory "YVANO.VERSION"
    if (-not (Test-Path -LiteralPath $currentVersionPath -PathType Leaf)) {
        throw "Güncel YVANO.VERSION işaretçisi bulunamadı; yedek hedef sürümle eşleştirilemiyor."
    }
    $activeVersion = (Get-Content -LiteralPath $currentVersionPath -Raw -Encoding ASCII).Trim()
    if ($activeVersion -ne [string]$manifest.to_version) {
        throw "Yedek $($manifest.from_version) sürümüne ait, hedefin mevcut sürümünün $($manifest.to_version) olması bekleniyordu; USB şu anda $activeVersion."
    }

    $bootloaderName = if ($secureBoot) { "grubx64.efi" } else { "BOOTX64.EFI" }
    $expectedNames = @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")
    $fileMap = @{}
    foreach ($entry in $manifest.files) {
        $name = [string]$entry.name
        if ($name -notin $expectedNames -or $fileMap.ContainsKey($name)) { throw "Beklenmeyen veya yinelenen yedek dosyası: $name" }
        if ($entry.existed -isnot [bool]) { throw "Yedek dosya durumu geçersiz: $name" }
        if ($entry.existed) {
            if ([int64]$entry.size_bytes -le 0 -or [string]$entry.sha256 -notmatch '^[a-f0-9]{64}$') { throw "Yedek boyutu/hash alanı geçersiz: $name" }
            $backupFile = Join-Path $backupFullPath $name
            if (-not (Test-Path -LiteralPath $backupFile -PathType Leaf)) { throw "Yedek dosyası eksik: $name" }
            if ((Get-Item -LiteralPath $backupFile).Length -ne [int64]$entry.size_bytes -or (Get-Sha256 -Path $backupFile) -ne [string]$entry.sha256) {
                throw "Yedek dosyası bütünlük kontrolünden geçemedi: $name"
            }
        }
        else {
            if ([int64]$entry.size_bytes -ne 0 -or [string]$entry.sha256 -ne "") { throw "Olmayan dosya için metadata geçersiz: $name" }
        }
        $fileMap[$name] = $entry
    }
    foreach ($name in $expectedNames) {
        if (-not $fileMap.ContainsKey($name)) { throw "Yedek manifestinde $name girdisi eksik." }
    }
    if (-not $fileMap["YVANO.VERSION"].existed) {
        throw "Geri yükleme manifestinde önceki sürüm işaretçisi eksik; otomatik sürüm doğrulaması yapılamaz."
    }
    $backupVersion = (Get-Content -LiteralPath (Join-Path $backupFullPath "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($backupVersion -ne [string]$manifest.from_version) {
        throw "Yedek içindeki YVANO.VERSION değeri backup manifestindeki from_version ile eşleşmiyor."
    }

    if ($secureBoot) {
        $mokPath = Join-Path $EfiBootDirectory "YVANO-MOK.cer"
        if (-not (Test-Path -LiteralPath $mokPath -PathType Leaf)) { throw "Secure Boot USB'sinde YVANO-MOK.cer bulunamadı." }
        $mok = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($mokPath)
        foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
            if (-not $fileMap[$name].existed) { throw "Secure Boot EFI yedeği eksik: $name" }
            $signature = Get-AuthenticodeSignature -FilePath (Join-Path $backupFullPath $name)
            if ($null -eq $signature.SignerCertificate -or
                $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                throw "Yedek Secure Boot imzası MOK sertifikasıyla eşleşmiyor: $name"
            }
        }
    }

    $requiredRestoreBytes = [int64](8MB)
    foreach ($name in $expectedNames) {
        if ($fileMap[$name].existed) {
            $requiredRestoreBytes += [int64]$fileMap[$name].size_bytes
        }
        $currentPath = Join-Path $EfiBootDirectory $name
        if (Test-Path -LiteralPath $currentPath -PathType Leaf) {
            $requiredRestoreBytes += [int64](Get-Item -LiteralPath $currentPath).Length
        }
    }
    if ([int64]$volume.SizeRemaining -lt $requiredRestoreBytes) {
        throw "USB üzerinde geri yükleme staging ve güvenlik yedeği için yeterli alan yok. Gerekli yaklaşık alan: $requiredRestoreBytes bytes."
    }

    Write-Host "USB: Disk $($disk.Number), $($disk.FriendlyName)"
    Write-Host "Geri alınacak sürüm: $($manifest.to_version) -> $($manifest.from_version)"
    Write-Host "Yedek: $backupFullPath"
    Write-Host "Dosyaların ve SHA-256 özetlerinin doğrulaması: PASS"
    if ($WhatIfPreference) { Write-Host "WhatIf: geri yükleme planı doğrulandı; USB'ye yazılmadı."; return }

    $confirmation = Read-Host "Devam etmek için YVANO-RESTORE $DriveLetter yaz"
    if ($confirmation -cne "YVANO-RESTORE $DriveLetter") { throw "Onay eşleşmedi. USB değiştirilmedi." }
    if (-not $PSCmdlet.ShouldProcess(($DriveLetter + ": " + $disk.FriendlyName), "YVANO OS yedeğini geri yükle")) { return }

    $timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
    $safetyDirectory = Join-Path $BackupRoot "before-restore-$timestamp"
    $stageDirectory = Join-Path $EfiBootDirectory (".yvano-restore-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $safetyDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path $stageDirectory -Force | Out-Null
    $safetyEntries = @()
    try {
        foreach ($name in $expectedNames) {
            $destination = Join-Path $EfiBootDirectory $name
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $safetyFile = Join-Path $safetyDirectory $name
                Copy-Item -LiteralPath $destination -Destination $safetyFile -Force
                if ((Get-Item -LiteralPath $safetyFile).Length -ne (Get-Item -LiteralPath $destination).Length -or
                    (Get-Sha256 -Path $safetyFile) -ne (Get-Sha256 -Path $destination)) {
                    throw "Geri yükleme öncesi güvenlik kopyası doğrulanamadı: $name"
                }
                $safetyEntries += [ordered]@{
                    name = $name
                    existed = $true
                    size_bytes = [int64](Get-Item -LiteralPath $safetyFile).Length
                    sha256 = Get-Sha256 -Path $safetyFile
                }
            }
            else {
                $safetyEntries += [ordered]@{ name = $name; existed = $false; size_bytes = 0; sha256 = "" }
            }

            if ($fileMap[$name].existed) {
                $staged = Join-Path $stageDirectory $name
                Copy-Item -LiteralPath (Join-Path $backupFullPath $name) -Destination $staged -Force
                if ((Get-Item -LiteralPath $staged).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $staged) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yükleme staging doğrulaması başarısız: $name"
                }
            }
        }

        $safetyManifest = [ordered]@{
            schema_version = 1
            product = "YVANO OS"
            repository = $Repository
            from_version = [string]$manifest.to_version
            to_version = [string]$manifest.from_version
            secure_boot = [bool]$secureBoot
            created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            files = @($safetyEntries)
        }
        [IO.File]::WriteAllText(
            (Join-Path $safetyDirectory "backup-manifest.json"),
            (($safetyManifest | ConvertTo-Json -Depth 8) + [Environment]::NewLine),
            [Text.UTF8Encoding]::new($false)
        )

        # Restore the version marker last so it describes the final file set.
        foreach ($name in @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")) {
            $destination = Join-Path $EfiBootDirectory $name
            if ($fileMap[$name].existed) {
                Move-Item -LiteralPath (Join-Path $stageDirectory $name) -Destination $destination -Force
                if ((Get-Item -LiteralPath $destination).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $destination) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yüklenen dosya doğrulanamadı: $name"
                }
            }
            elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                Remove-Item -LiteralPath $destination -Force
            }
        }

        if ($secureBoot) {
            foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
                $signature = Get-AuthenticodeSignature -FilePath (Join-Path $EfiBootDirectory $name)
                if ($null -eq $signature.SignerCertificate -or
                    $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                    [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                    throw "Geri yüklenen Secure Boot imzası doğrulanamadı: $name"
                }
            }
        }
        Write-Host "Geri yükleme tamamlandı: $($manifest.to_version) -> $($manifest.from_version)" -ForegroundColor Green
        Write-Host "Geri yükleme öncesi güvenlik kopyası: $safetyDirectory"
    }
    catch {
        Write-Warning "Geri yükleme başarısız; işlem öncesi kopyadan kurtarma deneniyor."
        $rollbackErrors = @()
        foreach ($entry in $safetyEntries) {
            $name = [string]$entry.name
            try {
                $safetyFile = Join-Path $safetyDirectory $name
                $destination = Join-Path $EfiBootDirectory $name
                if ($entry.existed) {
                    if (-not (Test-Path -LiteralPath $safetyFile -PathType Leaf) -or (Get-Sha256 -Path $safetyFile) -ne [string]$entry.sha256) {
                        throw "Güvenlik kopyası geçersiz: $name"
                    }
                    Copy-Item -LiteralPath $safetyFile -Destination $destination -Force
                }
                elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                    Remove-Item -LiteralPath $destination -Force
                }
            }
            catch { $rollbackErrors += $_.Exception.Message }
        }
        if ($rollbackErrors.Count -gt 0) { throw "Geri yükleme ve güvenlik kopyasına dönüş başarısız: $($rollbackErrors -join '; ')" }
        throw "Geri yükleme başarısız; işlem öncesi USB durumu geri yüklendi. Hata: $($_.Exception.Message)"
    }
    finally {
        if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
finally {
    if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
}
 -or
        $manifest.secure_boot -isnot [bool] -or
        @($manifest.files).Count -ne 3) {
        throw "Yedek manifesti ürün, sürüm veya şema doğrulamasından geçemedi."
    }

    $secureBoot = [bool]$manifest.secure_boot
    $bootloaderName = if ($secureBoot) { "grubx64.efi" } else { "BOOTX64.EFI" }
    $expectedNames = @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")
    $fileMap = @{}
    foreach ($entry in $manifest.files) {
        $name = [string]$entry.name
        if ($name -notin $expectedNames -or $fileMap.ContainsKey($name)) { throw "Beklenmeyen veya yinelenen yedek dosyası: $name" }
        if ($entry.existed -isnot [bool]) { throw "Yedek dosya durumu geçersiz: $name" }
        if ($entry.existed) {
            if ([int64]$entry.size_bytes -le 0 -or [string]$entry.sha256 -notmatch '^[a-f0-9]{64}$') { throw "Yedek boyutu/hash alanı geçersiz: $name" }
            $backupFile = Join-Path $backupFullPath $name
            if (-not (Test-Path -LiteralPath $backupFile -PathType Leaf)) { throw "Yedek dosyası eksik: $name" }
            if ((Get-Item -LiteralPath $backupFile).Length -ne [int64]$entry.size_bytes -or (Get-Sha256 -Path $backupFile) -ne [string]$entry.sha256) {
                throw "Yedek dosyası bütünlük kontrolünden geçemedi: $name"
            }
        }
        else {
            if ([int64]$entry.size_bytes -ne 0 -or [string]$entry.sha256 -ne "") { throw "Olmayan dosya için metadata geçersiz: $name" }
        }
        $fileMap[$name] = $entry
    }
    foreach ($name in $expectedNames) {
        if (-not $fileMap.ContainsKey($name)) { throw "Yedek manifestinde $name girdisi eksik." }
    }

    if ($secureBoot) {
        $mokPath = Join-Path $EfiBootDirectory "YVANO-MOK.cer"
        if (-not (Test-Path -LiteralPath $mokPath -PathType Leaf)) { throw "Secure Boot USB'sinde YVANO-MOK.cer bulunamadı." }
        $mok = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($mokPath)
        foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
            if (-not $fileMap[$name].existed) { throw "Secure Boot EFI yedeği eksik: $name" }
            $signature = Get-AuthenticodeSignature -FilePath (Join-Path $backupFullPath $name)
            if ($null -eq $signature.SignerCertificate -or
                $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                throw "Yedek Secure Boot imzası MOK sertifikasıyla eşleşmiyor: $name"
            }
        }
    }

    $requiredRestoreBytes = [int64](8MB)
    foreach ($name in $expectedNames) {
        if ($fileMap[$name].existed) {
            $requiredRestoreBytes += [int64]$fileMap[$name].size_bytes
        }
        $currentPath = Join-Path $EfiBootDirectory $name
        if (Test-Path -LiteralPath $currentPath -PathType Leaf) {
            $requiredRestoreBytes += [int64](Get-Item -LiteralPath $currentPath).Length
        }
    }
    if ([int64]$volume.SizeRemaining -lt $requiredRestoreBytes) {
        throw "USB üzerinde geri yükleme staging ve güvenlik yedeği için yeterli alan yok. Gerekli yaklaşık alan: $requiredRestoreBytes bytes."
    }

    Write-Host "USB: Disk $($disk.Number), $($disk.FriendlyName)"
    Write-Host "Geri alınacak sürüm: $($manifest.to_version) -> $($manifest.from_version)"
    Write-Host "Yedek: $backupFullPath"
    Write-Host "Dosyaların ve SHA-256 özetlerinin doğrulaması: PASS"
    if ($WhatIfPreference) { Write-Host "WhatIf: geri yükleme planı doğrulandı; USB'ye yazılmadı."; return }

    $confirmation = Read-Host "Devam etmek için YVANO-RESTORE $DriveLetter yaz"
    if ($confirmation -cne "YVANO-RESTORE $DriveLetter") { throw "Onay eşleşmedi. USB değiştirilmedi." }
    if (-not $PSCmdlet.ShouldProcess(($DriveLetter + ": " + $disk.FriendlyName), "YVANO OS yedeğini geri yükle")) { return }

    $timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
    $safetyDirectory = Join-Path $BackupRoot "before-restore-$timestamp"
    $stageDirectory = Join-Path $EfiBootDirectory (".yvano-restore-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $safetyDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path $stageDirectory -Force | Out-Null
    $safetyEntries = @()
    try {
        foreach ($name in $expectedNames) {
            $destination = Join-Path $EfiBootDirectory $name
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $safetyFile = Join-Path $safetyDirectory $name
                Copy-Item -LiteralPath $destination -Destination $safetyFile -Force
                if ((Get-Item -LiteralPath $safetyFile).Length -ne (Get-Item -LiteralPath $destination).Length -or
                    (Get-Sha256 -Path $safetyFile) -ne (Get-Sha256 -Path $destination)) {
                    throw "Geri yükleme öncesi güvenlik kopyası doğrulanamadı: $name"
                }
                $safetyEntries += [ordered]@{
                    name = $name
                    existed = $true
                    size_bytes = [int64](Get-Item -LiteralPath $safetyFile).Length
                    sha256 = Get-Sha256 -Path $safetyFile
                }
            }
            else {
                $safetyEntries += [ordered]@{ name = $name; existed = $false; size_bytes = 0; sha256 = "" }
            }

            if ($fileMap[$name].existed) {
                $staged = Join-Path $stageDirectory $name
                Copy-Item -LiteralPath (Join-Path $backupFullPath $name) -Destination $staged -Force
                if ((Get-Item -LiteralPath $staged).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $staged) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yükleme staging doğrulaması başarısız: $name"
                }
            }
        }

        $safetyManifest = [ordered]@{
            schema_version = 1
            product = "YVANO OS"
            repository = $Repository
            from_version = [string]$manifest.to_version
            to_version = [string]$manifest.to_version
            secure_boot = [bool]$secureBoot
            created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            files = @($safetyEntries)
        }
        [IO.File]::WriteAllText(
            (Join-Path $safetyDirectory "backup-manifest.json"),
            (($safetyManifest | ConvertTo-Json -Depth 8) + [Environment]::NewLine),
            [Text.UTF8Encoding]::new($false)
        )

        # Restore the version marker last so it describes the final file set.
        foreach ($name in @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")) {
            $destination = Join-Path $EfiBootDirectory $name
            if ($fileMap[$name].existed) {
                Move-Item -LiteralPath (Join-Path $stageDirectory $name) -Destination $destination -Force
                if ((Get-Item -LiteralPath $destination).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $destination) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yüklenen dosya doğrulanamadı: $name"
                }
            }
            elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                Remove-Item -LiteralPath $destination -Force
            }
        }

        if ($secureBoot) {
            foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
                $signature = Get-AuthenticodeSignature -FilePath (Join-Path $EfiBootDirectory $name)
                if ($null -eq $signature.SignerCertificate -or
                    $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                    [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                    throw "Geri yüklenen Secure Boot imzası doğrulanamadı: $name"
                }
            }
        }
        Write-Host "Geri yükleme tamamlandı: $($manifest.to_version) -> $($manifest.from_version)" -ForegroundColor Green
        Write-Host "Geri yükleme öncesi güvenlik kopyası: $safetyDirectory"
    }
    catch {
        Write-Warning "Geri yükleme başarısız; işlem öncesi kopyadan kurtarma deneniyor."
        $rollbackErrors = @()
        foreach ($entry in $safetyEntries) {
            $name = [string]$entry.name
            try {
                $safetyFile = Join-Path $safetyDirectory $name
                $destination = Join-Path $EfiBootDirectory $name
                if ($entry.existed) {
                    if (-not (Test-Path -LiteralPath $safetyFile -PathType Leaf) -or (Get-Sha256 -Path $safetyFile) -ne [string]$entry.sha256) {
                        throw "Güvenlik kopyası geçersiz: $name"
                    }
                    Copy-Item -LiteralPath $safetyFile -Destination $destination -Force
                }
                elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                    Remove-Item -LiteralPath $destination -Force
                }
            }
            catch { $rollbackErrors += $_.Exception.Message }
        }
        if ($rollbackErrors.Count -gt 0) { throw "Geri yükleme ve güvenlik kopyasına dönüş başarısız: $($rollbackErrors -join '; ')" }
        throw "Geri yükleme başarısız; işlem öncesi USB durumu geri yüklendi. Hata: $($_.Exception.Message)"
    }
    finally {
        if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
finally {
    if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
}
 -or
        $toVersion -notmatch '^\d+\.\d+\.\d+

    $secureBoot = [bool]$manifest.secure_boot
    $currentVersionPath = Join-Path $EfiBootDirectory "YVANO.VERSION"
    if (-not (Test-Path -LiteralPath $currentVersionPath -PathType Leaf)) {
        throw "Güncel YVANO.VERSION işaretçisi bulunamadı; yedek hedef sürümle eşleştirilemiyor."
    }
    $activeVersion = (Get-Content -LiteralPath $currentVersionPath -Raw -Encoding ASCII).Trim()
    if ($activeVersion -ne [string]$manifest.to_version) {
        throw "Yedek $($manifest.from_version) sürümüne ait, hedefin mevcut sürümünün $($manifest.to_version) olması bekleniyordu; USB şu anda $activeVersion."
    }

    $bootloaderName = if ($secureBoot) { "grubx64.efi" } else { "BOOTX64.EFI" }
    $expectedNames = @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")
    $fileMap = @{}
    foreach ($entry in $manifest.files) {
        $name = [string]$entry.name
        if ($name -notin $expectedNames -or $fileMap.ContainsKey($name)) { throw "Beklenmeyen veya yinelenen yedek dosyası: $name" }
        if ($entry.existed -isnot [bool]) { throw "Yedek dosya durumu geçersiz: $name" }
        if ($entry.existed) {
            if ([int64]$entry.size_bytes -le 0 -or [string]$entry.sha256 -notmatch '^[a-f0-9]{64}$') { throw "Yedek boyutu/hash alanı geçersiz: $name" }
            $backupFile = Join-Path $backupFullPath $name
            if (-not (Test-Path -LiteralPath $backupFile -PathType Leaf)) { throw "Yedek dosyası eksik: $name" }
            if ((Get-Item -LiteralPath $backupFile).Length -ne [int64]$entry.size_bytes -or (Get-Sha256 -Path $backupFile) -ne [string]$entry.sha256) {
                throw "Yedek dosyası bütünlük kontrolünden geçemedi: $name"
            }
        }
        else {
            if ([int64]$entry.size_bytes -ne 0 -or [string]$entry.sha256 -ne "") { throw "Olmayan dosya için metadata geçersiz: $name" }
        }
        $fileMap[$name] = $entry
    }
    foreach ($name in $expectedNames) {
        if (-not $fileMap.ContainsKey($name)) { throw "Yedek manifestinde $name girdisi eksik." }
    }
    if (-not $fileMap["YVANO.VERSION"].existed) {
        throw "Geri yükleme manifestinde önceki sürüm işaretçisi eksik; otomatik sürüm doğrulaması yapılamaz."
    }
    $backupVersion = (Get-Content -LiteralPath (Join-Path $backupFullPath "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($backupVersion -ne [string]$manifest.from_version) {
        throw "Yedek içindeki YVANO.VERSION değeri backup manifestindeki from_version ile eşleşmiyor."
    }

    if ($secureBoot) {
        $mokPath = Join-Path $EfiBootDirectory "YVANO-MOK.cer"
        if (-not (Test-Path -LiteralPath $mokPath -PathType Leaf)) { throw "Secure Boot USB'sinde YVANO-MOK.cer bulunamadı." }
        $mok = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($mokPath)
        foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
            if (-not $fileMap[$name].existed) { throw "Secure Boot EFI yedeği eksik: $name" }
            $signature = Get-AuthenticodeSignature -FilePath (Join-Path $backupFullPath $name)
            if ($null -eq $signature.SignerCertificate -or
                $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                throw "Yedek Secure Boot imzası MOK sertifikasıyla eşleşmiyor: $name"
            }
        }
    }

    $requiredRestoreBytes = [int64](8MB)
    foreach ($name in $expectedNames) {
        if ($fileMap[$name].existed) {
            $requiredRestoreBytes += [int64]$fileMap[$name].size_bytes
        }
        $currentPath = Join-Path $EfiBootDirectory $name
        if (Test-Path -LiteralPath $currentPath -PathType Leaf) {
            $requiredRestoreBytes += [int64](Get-Item -LiteralPath $currentPath).Length
        }
    }
    if ([int64]$volume.SizeRemaining -lt $requiredRestoreBytes) {
        throw "USB üzerinde geri yükleme staging ve güvenlik yedeği için yeterli alan yok. Gerekli yaklaşık alan: $requiredRestoreBytes bytes."
    }

    Write-Host "USB: Disk $($disk.Number), $($disk.FriendlyName)"
    Write-Host "Geri alınacak sürüm: $($manifest.to_version) -> $($manifest.from_version)"
    Write-Host "Yedek: $backupFullPath"
    Write-Host "Dosyaların ve SHA-256 özetlerinin doğrulaması: PASS"
    if ($WhatIfPreference) { Write-Host "WhatIf: geri yükleme planı doğrulandı; USB'ye yazılmadı."; return }

    $confirmation = Read-Host "Devam etmek için YVANO-RESTORE $DriveLetter yaz"
    if ($confirmation -cne "YVANO-RESTORE $DriveLetter") { throw "Onay eşleşmedi. USB değiştirilmedi." }
    if (-not $PSCmdlet.ShouldProcess(($DriveLetter + ": " + $disk.FriendlyName), "YVANO OS yedeğini geri yükle")) { return }

    $timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
    $safetyDirectory = Join-Path $BackupRoot "before-restore-$timestamp"
    $stageDirectory = Join-Path $EfiBootDirectory (".yvano-restore-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $safetyDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path $stageDirectory -Force | Out-Null
    $safetyEntries = @()
    try {
        foreach ($name in $expectedNames) {
            $destination = Join-Path $EfiBootDirectory $name
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $safetyFile = Join-Path $safetyDirectory $name
                Copy-Item -LiteralPath $destination -Destination $safetyFile -Force
                if ((Get-Item -LiteralPath $safetyFile).Length -ne (Get-Item -LiteralPath $destination).Length -or
                    (Get-Sha256 -Path $safetyFile) -ne (Get-Sha256 -Path $destination)) {
                    throw "Geri yükleme öncesi güvenlik kopyası doğrulanamadı: $name"
                }
                $safetyEntries += [ordered]@{
                    name = $name
                    existed = $true
                    size_bytes = [int64](Get-Item -LiteralPath $safetyFile).Length
                    sha256 = Get-Sha256 -Path $safetyFile
                }
            }
            else {
                $safetyEntries += [ordered]@{ name = $name; existed = $false; size_bytes = 0; sha256 = "" }
            }

            if ($fileMap[$name].existed) {
                $staged = Join-Path $stageDirectory $name
                Copy-Item -LiteralPath (Join-Path $backupFullPath $name) -Destination $staged -Force
                if ((Get-Item -LiteralPath $staged).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $staged) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yükleme staging doğrulaması başarısız: $name"
                }
            }
        }

        $safetyManifest = [ordered]@{
            schema_version = 1
            product = "YVANO OS"
            repository = $Repository
            from_version = [string]$manifest.to_version
            to_version = [string]$manifest.from_version
            secure_boot = [bool]$secureBoot
            created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            files = @($safetyEntries)
        }
        [IO.File]::WriteAllText(
            (Join-Path $safetyDirectory "backup-manifest.json"),
            (($safetyManifest | ConvertTo-Json -Depth 8) + [Environment]::NewLine),
            [Text.UTF8Encoding]::new($false)
        )

        # Restore the version marker last so it describes the final file set.
        foreach ($name in @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")) {
            $destination = Join-Path $EfiBootDirectory $name
            if ($fileMap[$name].existed) {
                Move-Item -LiteralPath (Join-Path $stageDirectory $name) -Destination $destination -Force
                if ((Get-Item -LiteralPath $destination).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $destination) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yüklenen dosya doğrulanamadı: $name"
                }
            }
            elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                Remove-Item -LiteralPath $destination -Force
            }
        }

        if ($secureBoot) {
            foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
                $signature = Get-AuthenticodeSignature -FilePath (Join-Path $EfiBootDirectory $name)
                if ($null -eq $signature.SignerCertificate -or
                    $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                    [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                    throw "Geri yüklenen Secure Boot imzası doğrulanamadı: $name"
                }
            }
        }
        Write-Host "Geri yükleme tamamlandı: $($manifest.to_version) -> $($manifest.from_version)" -ForegroundColor Green
        Write-Host "Geri yükleme öncesi güvenlik kopyası: $safetyDirectory"
    }
    catch {
        Write-Warning "Geri yükleme başarısız; işlem öncesi kopyadan kurtarma deneniyor."
        $rollbackErrors = @()
        foreach ($entry in $safetyEntries) {
            $name = [string]$entry.name
            try {
                $safetyFile = Join-Path $safetyDirectory $name
                $destination = Join-Path $EfiBootDirectory $name
                if ($entry.existed) {
                    if (-not (Test-Path -LiteralPath $safetyFile -PathType Leaf) -or (Get-Sha256 -Path $safetyFile) -ne [string]$entry.sha256) {
                        throw "Güvenlik kopyası geçersiz: $name"
                    }
                    Copy-Item -LiteralPath $safetyFile -Destination $destination -Force
                }
                elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                    Remove-Item -LiteralPath $destination -Force
                }
            }
            catch { $rollbackErrors += $_.Exception.Message }
        }
        if ($rollbackErrors.Count -gt 0) { throw "Geri yükleme ve güvenlik kopyasına dönüş başarısız: $($rollbackErrors -join '; ')" }
        throw "Geri yükleme başarısız; işlem öncesi USB durumu geri yüklendi. Hata: $($_.Exception.Message)"
    }
    finally {
        if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
finally {
    if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
}
 -or
        $manifest.secure_boot -isnot [bool] -or
        @($manifest.files).Count -ne 3) {
        throw "Yedek manifesti ürün, sürüm veya şema doğrulamasından geçemedi."
    }

    $secureBoot = [bool]$manifest.secure_boot
    $bootloaderName = if ($secureBoot) { "grubx64.efi" } else { "BOOTX64.EFI" }
    $expectedNames = @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")
    $fileMap = @{}
    foreach ($entry in $manifest.files) {
        $name = [string]$entry.name
        if ($name -notin $expectedNames -or $fileMap.ContainsKey($name)) { throw "Beklenmeyen veya yinelenen yedek dosyası: $name" }
        if ($entry.existed -isnot [bool]) { throw "Yedek dosya durumu geçersiz: $name" }
        if ($entry.existed) {
            if ([int64]$entry.size_bytes -le 0 -or [string]$entry.sha256 -notmatch '^[a-f0-9]{64}$') { throw "Yedek boyutu/hash alanı geçersiz: $name" }
            $backupFile = Join-Path $backupFullPath $name
            if (-not (Test-Path -LiteralPath $backupFile -PathType Leaf)) { throw "Yedek dosyası eksik: $name" }
            if ((Get-Item -LiteralPath $backupFile).Length -ne [int64]$entry.size_bytes -or (Get-Sha256 -Path $backupFile) -ne [string]$entry.sha256) {
                throw "Yedek dosyası bütünlük kontrolünden geçemedi: $name"
            }
        }
        else {
            if ([int64]$entry.size_bytes -ne 0 -or [string]$entry.sha256 -ne "") { throw "Olmayan dosya için metadata geçersiz: $name" }
        }
        $fileMap[$name] = $entry
    }
    foreach ($name in $expectedNames) {
        if (-not $fileMap.ContainsKey($name)) { throw "Yedek manifestinde $name girdisi eksik." }
    }

    if ($secureBoot) {
        $mokPath = Join-Path $EfiBootDirectory "YVANO-MOK.cer"
        if (-not (Test-Path -LiteralPath $mokPath -PathType Leaf)) { throw "Secure Boot USB'sinde YVANO-MOK.cer bulunamadı." }
        $mok = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($mokPath)
        foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
            if (-not $fileMap[$name].existed) { throw "Secure Boot EFI yedeği eksik: $name" }
            $signature = Get-AuthenticodeSignature -FilePath (Join-Path $backupFullPath $name)
            if ($null -eq $signature.SignerCertificate -or
                $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                throw "Yedek Secure Boot imzası MOK sertifikasıyla eşleşmiyor: $name"
            }
        }
    }

    $requiredRestoreBytes = [int64](8MB)
    foreach ($name in $expectedNames) {
        if ($fileMap[$name].existed) {
            $requiredRestoreBytes += [int64]$fileMap[$name].size_bytes
        }
        $currentPath = Join-Path $EfiBootDirectory $name
        if (Test-Path -LiteralPath $currentPath -PathType Leaf) {
            $requiredRestoreBytes += [int64](Get-Item -LiteralPath $currentPath).Length
        }
    }
    if ([int64]$volume.SizeRemaining -lt $requiredRestoreBytes) {
        throw "USB üzerinde geri yükleme staging ve güvenlik yedeği için yeterli alan yok. Gerekli yaklaşık alan: $requiredRestoreBytes bytes."
    }

    Write-Host "USB: Disk $($disk.Number), $($disk.FriendlyName)"
    Write-Host "Geri alınacak sürüm: $($manifest.to_version) -> $($manifest.from_version)"
    Write-Host "Yedek: $backupFullPath"
    Write-Host "Dosyaların ve SHA-256 özetlerinin doğrulaması: PASS"
    if ($WhatIfPreference) { Write-Host "WhatIf: geri yükleme planı doğrulandı; USB'ye yazılmadı."; return }

    $confirmation = Read-Host "Devam etmek için YVANO-RESTORE $DriveLetter yaz"
    if ($confirmation -cne "YVANO-RESTORE $DriveLetter") { throw "Onay eşleşmedi. USB değiştirilmedi." }
    if (-not $PSCmdlet.ShouldProcess(($DriveLetter + ": " + $disk.FriendlyName), "YVANO OS yedeğini geri yükle")) { return }

    $timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
    $safetyDirectory = Join-Path $BackupRoot "before-restore-$timestamp"
    $stageDirectory = Join-Path $EfiBootDirectory (".yvano-restore-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $safetyDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path $stageDirectory -Force | Out-Null
    $safetyEntries = @()
    try {
        foreach ($name in $expectedNames) {
            $destination = Join-Path $EfiBootDirectory $name
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $safetyFile = Join-Path $safetyDirectory $name
                Copy-Item -LiteralPath $destination -Destination $safetyFile -Force
                if ((Get-Item -LiteralPath $safetyFile).Length -ne (Get-Item -LiteralPath $destination).Length -or
                    (Get-Sha256 -Path $safetyFile) -ne (Get-Sha256 -Path $destination)) {
                    throw "Geri yükleme öncesi güvenlik kopyası doğrulanamadı: $name"
                }
                $safetyEntries += [ordered]@{
                    name = $name
                    existed = $true
                    size_bytes = [int64](Get-Item -LiteralPath $safetyFile).Length
                    sha256 = Get-Sha256 -Path $safetyFile
                }
            }
            else {
                $safetyEntries += [ordered]@{ name = $name; existed = $false; size_bytes = 0; sha256 = "" }
            }

            if ($fileMap[$name].existed) {
                $staged = Join-Path $stageDirectory $name
                Copy-Item -LiteralPath (Join-Path $backupFullPath $name) -Destination $staged -Force
                if ((Get-Item -LiteralPath $staged).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $staged) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yükleme staging doğrulaması başarısız: $name"
                }
            }
        }

        $safetyManifest = [ordered]@{
            schema_version = 1
            product = "YVANO OS"
            repository = $Repository
            from_version = [string]$manifest.to_version
            to_version = [string]$manifest.to_version
            secure_boot = [bool]$secureBoot
            created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            files = @($safetyEntries)
        }
        [IO.File]::WriteAllText(
            (Join-Path $safetyDirectory "backup-manifest.json"),
            (($safetyManifest | ConvertTo-Json -Depth 8) + [Environment]::NewLine),
            [Text.UTF8Encoding]::new($false)
        )

        # Restore the version marker last so it describes the final file set.
        foreach ($name in @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")) {
            $destination = Join-Path $EfiBootDirectory $name
            if ($fileMap[$name].existed) {
                Move-Item -LiteralPath (Join-Path $stageDirectory $name) -Destination $destination -Force
                if ((Get-Item -LiteralPath $destination).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $destination) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yüklenen dosya doğrulanamadı: $name"
                }
            }
            elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                Remove-Item -LiteralPath $destination -Force
            }
        }

        if ($secureBoot) {
            foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
                $signature = Get-AuthenticodeSignature -FilePath (Join-Path $EfiBootDirectory $name)
                if ($null -eq $signature.SignerCertificate -or
                    $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                    [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                    throw "Geri yüklenen Secure Boot imzası doğrulanamadı: $name"
                }
            }
        }
        Write-Host "Geri yükleme tamamlandı: $($manifest.to_version) -> $($manifest.from_version)" -ForegroundColor Green
        Write-Host "Geri yükleme öncesi güvenlik kopyası: $safetyDirectory"
    }
    catch {
        Write-Warning "Geri yükleme başarısız; işlem öncesi kopyadan kurtarma deneniyor."
        $rollbackErrors = @()
        foreach ($entry in $safetyEntries) {
            $name = [string]$entry.name
            try {
                $safetyFile = Join-Path $safetyDirectory $name
                $destination = Join-Path $EfiBootDirectory $name
                if ($entry.existed) {
                    if (-not (Test-Path -LiteralPath $safetyFile -PathType Leaf) -or (Get-Sha256 -Path $safetyFile) -ne [string]$entry.sha256) {
                        throw "Güvenlik kopyası geçersiz: $name"
                    }
                    Copy-Item -LiteralPath $safetyFile -Destination $destination -Force
                }
                elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                    Remove-Item -LiteralPath $destination -Force
                }
            }
            catch { $rollbackErrors += $_.Exception.Message }
        }
        if ($rollbackErrors.Count -gt 0) { throw "Geri yükleme ve güvenlik kopyasına dönüş başarısız: $($rollbackErrors -join '; ')" }
        throw "Geri yükleme başarısız; işlem öncesi USB durumu geri yüklendi. Hata: $($_.Exception.Message)"
    }
    finally {
        if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
finally {
    if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
}
 -or
        $manifest.secure_boot -isnot [bool] -or
        @($manifest.files).Count -ne 3) {
        throw "Yedek manifesti ürün, sürüm veya şema doğrulamasından geçemedi."
    }

    $secureBoot = [bool]$manifest.secure_boot
    $currentVersionPath = Join-Path $EfiBootDirectory "YVANO.VERSION"
    if (-not (Test-Path -LiteralPath $currentVersionPath -PathType Leaf)) {
        throw "Güncel YVANO.VERSION işaretçisi bulunamadı; yedek hedef sürümle eşleştirilemiyor."
    }
    $activeVersion = (Get-Content -LiteralPath $currentVersionPath -Raw -Encoding ASCII).Trim()
    if ($activeVersion -ne [string]$manifest.to_version) {
        throw "Yedek $($manifest.from_version) sürümüne ait, hedefin mevcut sürümünün $($manifest.to_version) olması bekleniyordu; USB şu anda $activeVersion."
    }

    $bootloaderName = if ($secureBoot) { "grubx64.efi" } else { "BOOTX64.EFI" }
    $expectedNames = @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")
    $fileMap = @{}
    foreach ($entry in $manifest.files) {
        $name = [string]$entry.name
        if ($name -notin $expectedNames -or $fileMap.ContainsKey($name)) { throw "Beklenmeyen veya yinelenen yedek dosyası: $name" }
        if ($entry.existed -isnot [bool]) { throw "Yedek dosya durumu geçersiz: $name" }
        if ($entry.existed) {
            if ([int64]$entry.size_bytes -le 0 -or [string]$entry.sha256 -notmatch '^[a-f0-9]{64}$') { throw "Yedek boyutu/hash alanı geçersiz: $name" }
            $backupFile = Join-Path $backupFullPath $name
            if (-not (Test-Path -LiteralPath $backupFile -PathType Leaf)) { throw "Yedek dosyası eksik: $name" }
            if ((Get-Item -LiteralPath $backupFile).Length -ne [int64]$entry.size_bytes -or (Get-Sha256 -Path $backupFile) -ne [string]$entry.sha256) {
                throw "Yedek dosyası bütünlük kontrolünden geçemedi: $name"
            }
        }
        else {
            if ([int64]$entry.size_bytes -ne 0 -or [string]$entry.sha256 -ne "") { throw "Olmayan dosya için metadata geçersiz: $name" }
        }
        $fileMap[$name] = $entry
    }
    foreach ($name in $expectedNames) {
        if (-not $fileMap.ContainsKey($name)) { throw "Yedek manifestinde $name girdisi eksik." }
    }
    if (-not $fileMap["YVANO.VERSION"].existed) {
        throw "Geri yükleme manifestinde önceki sürüm işaretçisi eksik; otomatik sürüm doğrulaması yapılamaz."
    }
    $backupVersion = (Get-Content -LiteralPath (Join-Path $backupFullPath "YVANO.VERSION") -Raw -Encoding ASCII).Trim()
    if ($backupVersion -ne [string]$manifest.from_version) {
        throw "Yedek içindeki YVANO.VERSION değeri backup manifestindeki from_version ile eşleşmiyor."
    }

    if ($secureBoot) {
        $mokPath = Join-Path $EfiBootDirectory "YVANO-MOK.cer"
        if (-not (Test-Path -LiteralPath $mokPath -PathType Leaf)) { throw "Secure Boot USB'sinde YVANO-MOK.cer bulunamadı." }
        $mok = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($mokPath)
        foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
            if (-not $fileMap[$name].existed) { throw "Secure Boot EFI yedeği eksik: $name" }
            $signature = Get-AuthenticodeSignature -FilePath (Join-Path $backupFullPath $name)
            if ($null -eq $signature.SignerCertificate -or
                $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                throw "Yedek Secure Boot imzası MOK sertifikasıyla eşleşmiyor: $name"
            }
        }
    }

    $requiredRestoreBytes = [int64](8MB)
    foreach ($name in $expectedNames) {
        if ($fileMap[$name].existed) {
            $requiredRestoreBytes += [int64]$fileMap[$name].size_bytes
        }
        $currentPath = Join-Path $EfiBootDirectory $name
        if (Test-Path -LiteralPath $currentPath -PathType Leaf) {
            $requiredRestoreBytes += [int64](Get-Item -LiteralPath $currentPath).Length
        }
    }
    if ([int64]$volume.SizeRemaining -lt $requiredRestoreBytes) {
        throw "USB üzerinde geri yükleme staging ve güvenlik yedeği için yeterli alan yok. Gerekli yaklaşık alan: $requiredRestoreBytes bytes."
    }

    Write-Host "USB: Disk $($disk.Number), $($disk.FriendlyName)"
    Write-Host "Geri alınacak sürüm: $($manifest.to_version) -> $($manifest.from_version)"
    Write-Host "Yedek: $backupFullPath"
    Write-Host "Dosyaların ve SHA-256 özetlerinin doğrulaması: PASS"
    if ($WhatIfPreference) { Write-Host "WhatIf: geri yükleme planı doğrulandı; USB'ye yazılmadı."; return }

    $confirmation = Read-Host "Devam etmek için YVANO-RESTORE $DriveLetter yaz"
    if ($confirmation -cne "YVANO-RESTORE $DriveLetter") { throw "Onay eşleşmedi. USB değiştirilmedi." }
    if (-not $PSCmdlet.ShouldProcess(($DriveLetter + ": " + $disk.FriendlyName), "YVANO OS yedeğini geri yükle")) { return }

    $timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
    $safetyDirectory = Join-Path $BackupRoot "before-restore-$timestamp"
    $stageDirectory = Join-Path $EfiBootDirectory (".yvano-restore-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $safetyDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path $stageDirectory -Force | Out-Null
    $safetyEntries = @()
    try {
        foreach ($name in $expectedNames) {
            $destination = Join-Path $EfiBootDirectory $name
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $safetyFile = Join-Path $safetyDirectory $name
                Copy-Item -LiteralPath $destination -Destination $safetyFile -Force
                if ((Get-Item -LiteralPath $safetyFile).Length -ne (Get-Item -LiteralPath $destination).Length -or
                    (Get-Sha256 -Path $safetyFile) -ne (Get-Sha256 -Path $destination)) {
                    throw "Geri yükleme öncesi güvenlik kopyası doğrulanamadı: $name"
                }
                $safetyEntries += [ordered]@{
                    name = $name
                    existed = $true
                    size_bytes = [int64](Get-Item -LiteralPath $safetyFile).Length
                    sha256 = Get-Sha256 -Path $safetyFile
                }
            }
            else {
                $safetyEntries += [ordered]@{ name = $name; existed = $false; size_bytes = 0; sha256 = "" }
            }

            if ($fileMap[$name].existed) {
                $staged = Join-Path $stageDirectory $name
                Copy-Item -LiteralPath (Join-Path $backupFullPath $name) -Destination $staged -Force
                if ((Get-Item -LiteralPath $staged).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $staged) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yükleme staging doğrulaması başarısız: $name"
                }
            }
        }

        $safetyManifest = [ordered]@{
            schema_version = 1
            product = "YVANO OS"
            repository = $Repository
            from_version = [string]$manifest.to_version
            to_version = [string]$manifest.from_version
            secure_boot = [bool]$secureBoot
            created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            files = @($safetyEntries)
        }
        [IO.File]::WriteAllText(
            (Join-Path $safetyDirectory "backup-manifest.json"),
            (($safetyManifest | ConvertTo-Json -Depth 8) + [Environment]::NewLine),
            [Text.UTF8Encoding]::new($false)
        )

        # Restore the version marker last so it describes the final file set.
        foreach ($name in @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")) {
            $destination = Join-Path $EfiBootDirectory $name
            if ($fileMap[$name].existed) {
                Move-Item -LiteralPath (Join-Path $stageDirectory $name) -Destination $destination -Force
                if ((Get-Item -LiteralPath $destination).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $destination) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yüklenen dosya doğrulanamadı: $name"
                }
            }
            elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                Remove-Item -LiteralPath $destination -Force
            }
        }

        if ($secureBoot) {
            foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
                $signature = Get-AuthenticodeSignature -FilePath (Join-Path $EfiBootDirectory $name)
                if ($null -eq $signature.SignerCertificate -or
                    $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                    [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                    throw "Geri yüklenen Secure Boot imzası doğrulanamadı: $name"
                }
            }
        }
        Write-Host "Geri yükleme tamamlandı: $($manifest.to_version) -> $($manifest.from_version)" -ForegroundColor Green
        Write-Host "Geri yükleme öncesi güvenlik kopyası: $safetyDirectory"
    }
    catch {
        Write-Warning "Geri yükleme başarısız; işlem öncesi kopyadan kurtarma deneniyor."
        $rollbackErrors = @()
        foreach ($entry in $safetyEntries) {
            $name = [string]$entry.name
            try {
                $safetyFile = Join-Path $safetyDirectory $name
                $destination = Join-Path $EfiBootDirectory $name
                if ($entry.existed) {
                    if (-not (Test-Path -LiteralPath $safetyFile -PathType Leaf) -or (Get-Sha256 -Path $safetyFile) -ne [string]$entry.sha256) {
                        throw "Güvenlik kopyası geçersiz: $name"
                    }
                    Copy-Item -LiteralPath $safetyFile -Destination $destination -Force
                }
                elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                    Remove-Item -LiteralPath $destination -Force
                }
            }
            catch { $rollbackErrors += $_.Exception.Message }
        }
        if ($rollbackErrors.Count -gt 0) { throw "Geri yükleme ve güvenlik kopyasına dönüş başarısız: $($rollbackErrors -join '; ')" }
        throw "Geri yükleme başarısız; işlem öncesi USB durumu geri yüklendi. Hata: $($_.Exception.Message)"
    }
    finally {
        if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
finally {
    if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
}
 -or
        $manifest.secure_boot -isnot [bool] -or
        @($manifest.files).Count -ne 3) {
        throw "Yedek manifesti ürün, sürüm veya şema doğrulamasından geçemedi."
    }

    $secureBoot = [bool]$manifest.secure_boot
    $bootloaderName = if ($secureBoot) { "grubx64.efi" } else { "BOOTX64.EFI" }
    $expectedNames = @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")
    $fileMap = @{}
    foreach ($entry in $manifest.files) {
        $name = [string]$entry.name
        if ($name -notin $expectedNames -or $fileMap.ContainsKey($name)) { throw "Beklenmeyen veya yinelenen yedek dosyası: $name" }
        if ($entry.existed -isnot [bool]) { throw "Yedek dosya durumu geçersiz: $name" }
        if ($entry.existed) {
            if ([int64]$entry.size_bytes -le 0 -or [string]$entry.sha256 -notmatch '^[a-f0-9]{64}$') { throw "Yedek boyutu/hash alanı geçersiz: $name" }
            $backupFile = Join-Path $backupFullPath $name
            if (-not (Test-Path -LiteralPath $backupFile -PathType Leaf)) { throw "Yedek dosyası eksik: $name" }
            if ((Get-Item -LiteralPath $backupFile).Length -ne [int64]$entry.size_bytes -or (Get-Sha256 -Path $backupFile) -ne [string]$entry.sha256) {
                throw "Yedek dosyası bütünlük kontrolünden geçemedi: $name"
            }
        }
        else {
            if ([int64]$entry.size_bytes -ne 0 -or [string]$entry.sha256 -ne "") { throw "Olmayan dosya için metadata geçersiz: $name" }
        }
        $fileMap[$name] = $entry
    }
    foreach ($name in $expectedNames) {
        if (-not $fileMap.ContainsKey($name)) { throw "Yedek manifestinde $name girdisi eksik." }
    }

    if ($secureBoot) {
        $mokPath = Join-Path $EfiBootDirectory "YVANO-MOK.cer"
        if (-not (Test-Path -LiteralPath $mokPath -PathType Leaf)) { throw "Secure Boot USB'sinde YVANO-MOK.cer bulunamadı." }
        $mok = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($mokPath)
        foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
            if (-not $fileMap[$name].existed) { throw "Secure Boot EFI yedeği eksik: $name" }
            $signature = Get-AuthenticodeSignature -FilePath (Join-Path $backupFullPath $name)
            if ($null -eq $signature.SignerCertificate -or
                $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                throw "Yedek Secure Boot imzası MOK sertifikasıyla eşleşmiyor: $name"
            }
        }
    }

    $requiredRestoreBytes = [int64](8MB)
    foreach ($name in $expectedNames) {
        if ($fileMap[$name].existed) {
            $requiredRestoreBytes += [int64]$fileMap[$name].size_bytes
        }
        $currentPath = Join-Path $EfiBootDirectory $name
        if (Test-Path -LiteralPath $currentPath -PathType Leaf) {
            $requiredRestoreBytes += [int64](Get-Item -LiteralPath $currentPath).Length
        }
    }
    if ([int64]$volume.SizeRemaining -lt $requiredRestoreBytes) {
        throw "USB üzerinde geri yükleme staging ve güvenlik yedeği için yeterli alan yok. Gerekli yaklaşık alan: $requiredRestoreBytes bytes."
    }

    Write-Host "USB: Disk $($disk.Number), $($disk.FriendlyName)"
    Write-Host "Geri alınacak sürüm: $($manifest.to_version) -> $($manifest.from_version)"
    Write-Host "Yedek: $backupFullPath"
    Write-Host "Dosyaların ve SHA-256 özetlerinin doğrulaması: PASS"
    if ($WhatIfPreference) { Write-Host "WhatIf: geri yükleme planı doğrulandı; USB'ye yazılmadı."; return }

    $confirmation = Read-Host "Devam etmek için YVANO-RESTORE $DriveLetter yaz"
    if ($confirmation -cne "YVANO-RESTORE $DriveLetter") { throw "Onay eşleşmedi. USB değiştirilmedi." }
    if (-not $PSCmdlet.ShouldProcess(($DriveLetter + ": " + $disk.FriendlyName), "YVANO OS yedeğini geri yükle")) { return }

    $timestamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
    $safetyDirectory = Join-Path $BackupRoot "before-restore-$timestamp"
    $stageDirectory = Join-Path $EfiBootDirectory (".yvano-restore-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $safetyDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path $stageDirectory -Force | Out-Null
    $safetyEntries = @()
    try {
        foreach ($name in $expectedNames) {
            $destination = Join-Path $EfiBootDirectory $name
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $safetyFile = Join-Path $safetyDirectory $name
                Copy-Item -LiteralPath $destination -Destination $safetyFile -Force
                if ((Get-Item -LiteralPath $safetyFile).Length -ne (Get-Item -LiteralPath $destination).Length -or
                    (Get-Sha256 -Path $safetyFile) -ne (Get-Sha256 -Path $destination)) {
                    throw "Geri yükleme öncesi güvenlik kopyası doğrulanamadı: $name"
                }
                $safetyEntries += [ordered]@{
                    name = $name
                    existed = $true
                    size_bytes = [int64](Get-Item -LiteralPath $safetyFile).Length
                    sha256 = Get-Sha256 -Path $safetyFile
                }
            }
            else {
                $safetyEntries += [ordered]@{ name = $name; existed = $false; size_bytes = 0; sha256 = "" }
            }

            if ($fileMap[$name].existed) {
                $staged = Join-Path $stageDirectory $name
                Copy-Item -LiteralPath (Join-Path $backupFullPath $name) -Destination $staged -Force
                if ((Get-Item -LiteralPath $staged).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $staged) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yükleme staging doğrulaması başarısız: $name"
                }
            }
        }

        $safetyManifest = [ordered]@{
            schema_version = 1
            product = "YVANO OS"
            repository = $Repository
            from_version = [string]$manifest.to_version
            to_version = [string]$manifest.to_version
            secure_boot = [bool]$secureBoot
            created_at_utc = (Get-Date).ToUniversalTime().ToString("o")
            files = @($safetyEntries)
        }
        [IO.File]::WriteAllText(
            (Join-Path $safetyDirectory "backup-manifest.json"),
            (($safetyManifest | ConvertTo-Json -Depth 8) + [Environment]::NewLine),
            [Text.UTF8Encoding]::new($false)
        )

        # Restore the version marker last so it describes the final file set.
        foreach ($name in @($bootloaderName, "YVANO.EFI", "YVANO.VERSION")) {
            $destination = Join-Path $EfiBootDirectory $name
            if ($fileMap[$name].existed) {
                Move-Item -LiteralPath (Join-Path $stageDirectory $name) -Destination $destination -Force
                if ((Get-Item -LiteralPath $destination).Length -ne [int64]$fileMap[$name].size_bytes -or
                    (Get-Sha256 -Path $destination) -ne [string]$fileMap[$name].sha256) {
                    throw "Geri yüklenen dosya doğrulanamadı: $name"
                }
            }
            elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                Remove-Item -LiteralPath $destination -Force
            }
        }

        if ($secureBoot) {
            foreach ($name in @("grubx64.efi", "YVANO.EFI")) {
                $signature = Get-AuthenticodeSignature -FilePath (Join-Path $EfiBootDirectory $name)
                if ($null -eq $signature.SignerCertificate -or
                    $signature.SignerCertificate.Thumbprint -ne $mok.Thumbprint -or
                    [string]$signature.Status -in @("NotSigned", "HashMismatch")) {
                    throw "Geri yüklenen Secure Boot imzası doğrulanamadı: $name"
                }
            }
        }
        Write-Host "Geri yükleme tamamlandı: $($manifest.to_version) -> $($manifest.from_version)" -ForegroundColor Green
        Write-Host "Geri yükleme öncesi güvenlik kopyası: $safetyDirectory"
    }
    catch {
        Write-Warning "Geri yükleme başarısız; işlem öncesi kopyadan kurtarma deneniyor."
        $rollbackErrors = @()
        foreach ($entry in $safetyEntries) {
            $name = [string]$entry.name
            try {
                $safetyFile = Join-Path $safetyDirectory $name
                $destination = Join-Path $EfiBootDirectory $name
                if ($entry.existed) {
                    if (-not (Test-Path -LiteralPath $safetyFile -PathType Leaf) -or (Get-Sha256 -Path $safetyFile) -ne [string]$entry.sha256) {
                        throw "Güvenlik kopyası geçersiz: $name"
                    }
                    Copy-Item -LiteralPath $safetyFile -Destination $destination -Force
                }
                elseif (Test-Path -LiteralPath $destination -PathType Leaf) {
                    Remove-Item -LiteralPath $destination -Force
                }
            }
            catch { $rollbackErrors += $_.Exception.Message }
        }
        if ($rollbackErrors.Count -gt 0) { throw "Geri yükleme ve güvenlik kopyasına dönüş başarısız: $($rollbackErrors -join '; ')" }
        throw "Geri yükleme başarısız; işlem öncesi USB durumu geri yüklendi. Hata: $($_.Exception.Message)"
    }
    finally {
        if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
finally {
    if ($stageDirectory -and (Test-Path -LiteralPath $stageDirectory)) { Remove-Item -LiteralPath $stageDirectory -Recurse -Force -ErrorAction SilentlyContinue }
}
