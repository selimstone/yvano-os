#Requires -RunAsAdministrator
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$RunId,
    [string]$DriveLetter = "D",
    [switch]$PreflightOnly
)

# Windows PowerShell 5.1 needs a UTF-8 BOM to decode Turkish source literals correctly.
# Also use UTF-8 for console and native-process output.
$Utf8Encoding = [System.Text.UTF8Encoding]::new($false)
try { & "$env:SystemRoot\System32\chcp.com" 65001 *> $null } catch { }
[Console]::OutputEncoding = $Utf8Encoding
$OutputEncoding = $Utf8Encoding

$ErrorActionPreference = "Stop"
$Repo = "selimstone/yvano-os"
$Artifact = "yvano-os-secure-boot-template"
$DriveLetter = $DriveLetter.ToUpperInvariant()
$Stage = Join-Path $env:TEMP "yvano-secure-boot-$RunId"
$KeyDirectory = Join-Path $env:USERPROFILE "YVANO-SecureBoot"
$CargoManifest = Get-Content -LiteralPath (Join-Path $PSScriptRoot "..\\Cargo.toml") -Raw -Encoding UTF8
$VersionSection = [regex]::Match($CargoManifest, '(?ms)^\[workspace\.package\]\s*(?<body>.*?)(?=^\[|\z)')
$VersionMatch = [regex]::Match($VersionSection.Groups["body"].Value, '(?m)^\s*version\s*=\s*"([^"]+)"\s*

if ($RunId -notmatch '^\d+$') { throw "RunId yalnızca rakam içermelidir." }
if ($DriveLetter.Length -ne 1 -or $DriveLetter -notmatch '^[A-Z]$') { throw "DriveLetter tek bir sürücü harfi olmalıdır." }
if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    throw "GitHub CLI bulunamadı. Önce winget install --id GitHub.cli -e komutuyla kur."
}
gh auth status
if ($LASTEXITCODE -ne 0) { throw "GitHub CLI oturumu yok. Önce gh auth login çalıştır." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB") { throw "$($DriveLetter): USB olarak doğrulanamadı. Hiçbir değişiklik yapılmadı." }
if ($Disk.Size -lt 12GB -or $Disk.Size -gt 18GB) { throw "$($DriveLetter): beklenen 16 GB USB kapasitesinde değil." }
if ($Disk.IsBoot -or $Disk.IsSystem) { throw "Sistem diski tespit edildi. İşlem durduruldu." }
Write-Host "USB doğrulandı: Disk $($Disk.Number), $([math]::Round($Disk.Size / 1GB, 1)) GB" -ForegroundColor Green

if (-not (Confirm-SecureBootUEFI)) { throw "Secure Boot etkin değil veya doğrulanamadı. Akış durduruldu." }

function Get-EfiX509Subjects {
    param([byte[]]$Data)
    $subjects = @()
    $offset = 0
    while ($offset + 28 -le $Data.Length) {
        $listSize = [BitConverter]::ToUInt32($Data, $offset + 16)
        $headerSize = [BitConverter]::ToUInt32($Data, $offset + 20)
        $signatureSize = [BitConverter]::ToUInt32($Data, $offset + 24)
        if ($listSize -lt 28 -or $signatureSize -lt 16 -or $offset + $listSize -gt $Data.Length) {
            throw "UEFI signature database biçimi geçersiz."
        }

        $typeBytes = New-Object byte[] 16
        [Array]::Copy($Data, $offset, $typeBytes, 0, 16)
        $typeGuid = [Guid]::new($typeBytes)

        if ($typeGuid.ToString() -eq "a5c059a1-94e4-4aa7-87b5-ab155c2bf072") {
            $entry = $offset + 28 + $headerSize
            $end = $offset + $listSize
            while ($entry + $signatureSize -le $end) {
                $certificateLength = [int]$signatureSize - 16
                if ($certificateLength -gt 0) {
                    $certificateBytes = New-Object byte[] $certificateLength
                    [Array]::Copy($Data, $entry + 16, $certificateBytes, 0, $certificateLength)
                    try {
                        $certificate = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($certificateBytes)
                        $subjects += $certificate.Subject
                        $certificate.Dispose()
                    } catch { }
                }
                $entry += $signatureSize
            }
        }
        $offset += $listSize
    }
    return $subjects
}

$db = Get-SecureBootUEFI -Name db
$dbSubjects = Get-EfiX509Subjects -Data $db.Bytes

if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
New-Item -ItemType Directory -Path $Stage | Out-Null
gh run download $RunId --repo $Repo --name $Artifact --dir $Stage
if ($LASTEXITCODE -ne 0) { throw "Secure Boot medya şablonu indirilemedi. USB değiştirilmedi." }

$BootDirectory = Join-Path $Stage "EFI\BOOT"
$Shim = Join-Path $BootDirectory "BOOTX64.EFI"
$SecondStage = Join-Path $BootDirectory "grubx64.efi"
$Kernel = Join-Path $BootDirectory "YVANO.EFI"
$MokManager = Join-Path $BootDirectory "mmx64.efi"
foreach ($file in @($Shim, $SecondStage, $Kernel, $MokManager)) {
    if (!(Test-Path $file -PathType Leaf)) { throw "Şablonda eksik dosya: $file. USB değiştirilmedi." }
}

$shimSignature = Get-AuthenticodeSignature -FilePath $Shim
if ($null -eq $shimSignature.SignerCertificate) { throw "Microsoft shim imzası okunamadı. USB değiştirilmedi." }
$shimIssuer = [string]$shimSignature.SignerCertificate.Issuer
$shimCaName = ""
if ($shimIssuer.Contains("Microsoft Corporation UEFI CA 2011")) {
    $shimCaName = "Microsoft Corporation UEFI CA 2011"
} elseif ($shimIssuer.Contains("Microsoft UEFI CA 2023")) {
    $shimCaName = "Microsoft UEFI CA 2023"
} else {
    throw "Beklenmeyen shim imza sağlayıcısı: $shimIssuer"
}

$shimCaFound = $false
foreach ($subject in $dbSubjects) {
    if ([string]$subject -like "*$shimCaName*") {
        $shimCaFound = $true
        break
    }
}
if ($shimCaFound -eq $false) { throw "Bilgisayarın UEFI db veritabanında $shimCaName bulunamadı. Firmware değiştirilmedi." }

$mokManagerSignature = Get-AuthenticodeSignature -FilePath $MokManager
if ($null -eq $mokManagerSignature.SignerCertificate) { throw "MokManager imzası okunamadı. USB değiştirilmedi." }
$mokManagerIssuer = [string]$mokManagerSignature.SignerCertificate.Issuer
if ($mokManagerIssuer.Contains("Fedora Secure Boot CA") -eq $false) {
    throw "MokManager beklenen Fedora üretici imzasını taşımıyor. USB değiştirilmedi."
}

Write-Host "Microsoft shim imzası ve bilgisayarın UEFI db CA eşleşmesi: PASS" -ForegroundColor Green
Write-Host "Fedora MokManager imzası: PASS" -ForegroundColor Green

if ($PreflightOnly) {
    Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "PREFLIGHT PASS: USB ve firmware değişkenleri değiştirilmedi." -ForegroundColor Green
    return
}

New-Item -ItemType Directory -Path $KeyDirectory -Force | Out-Null
$publicCertificatePath = Join-Path $KeyDirectory "YVANO-MOK.cer"
$certificate = Get-ChildItem Cert:\CurrentUser\My | Where-Object {
    $_.Subject -eq $CertificateSubject -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date)
} | Sort-Object NotAfter -Descending | Select-Object -First 1

if ($null -eq $certificate) {
    $certificate = New-SelfSignedCertificate -Subject $CertificateSubject -CertStoreLocation "Cert:\CurrentUser\My" -Type CodeSigningCert -KeyAlgorithm RSA -KeyLength 2048 -HashAlgorithm SHA256 -KeyUsage DigitalSignature -KeyExportPolicy Exportable -NotAfter (Get-Date).AddYears(5)
}

Export-Certificate -Cert $certificate -FilePath $publicCertificatePath -Type CERT -Force | Out-Null
$privateKeyBackupPath = Join-Path $KeyDirectory "YVANO-MOK-$($certificate.Thumbprint).pfx"
if (!(Test-Path $privateKeyBackupPath)) {
    $pfxPassword = Read-Host "Özel imza anahtarı yedeği için parola belirle" -AsSecureString
    Export-PfxCertificate -Cert $certificate -FilePath $privateKeyBackupPath -Password $pfxPassword -Force | Out-Null
}

foreach ($file in @($SecondStage, $Kernel)) {
    $null = Set-AuthenticodeSignature -FilePath $file -Certificate $certificate -HashAlgorithm SHA256
    $verified = Get-AuthenticodeSignature -FilePath $file
    if ($null -eq $verified.SignerCertificate) { throw "EFI imzası okunamadı: $file. USB biçimlendirilmedi." }
    if ($verified.SignerCertificate.Thumbprint -ne $certificate.Thumbprint) { throw "EFI imza sertifikası eşleşmedi: $file. USB biçimlendirilmedi." }
    if ([string]$verified.Status -eq "NotSigned") { throw "EFI dosyası imzasız kaldı: $file. USB biçimlendirilmedi." }
    if ([string]$verified.Status -eq "HashMismatch") { throw "EFI imza özeti uyuşmuyor: $file. USB biçimlendirilmedi." }
    Write-Host "İmzalandı: $(Split-Path $file -Leaf)" -ForegroundColor Green
}

Copy-Item -LiteralPath $publicCertificatePath -Destination (Join-Path $BootDirectory "YVANO-MOK.cer") -Force

Write-Host ""
Write-Host "Hazırlanacak USB: $($DriveLetter): ($([math]::Round($Disk.Size / 1GB, 1)) GB)" -ForegroundColor Yellow
Write-Host "Özel anahtar yalnızca bu bilgisayarda kalacak: $privateKeyBackupPath"
Write-Host "UEFI NVRAM, PK, KEK, db, dbx, Secure Boot ve Windows Boot Manager ayarlarına yazılmayacak."
$confirmUsb = Read-Host "Yalnızca USB'yi biçimlendirip Secure Boot MVP3 hazırlamak için YVANO-USB yaz"
if ($confirmUsb -cne "YVANO-USB") { throw "İşlem iptal edildi. USB biçimlendirilmedi." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB" -or $Disk.Size -lt 12GB -or $Disk.Size -gt 18GB -or $Disk.IsBoot -or $Disk.IsSystem) {
    throw "Son USB doğrulaması başarısız. Biçimlendirme yapılmadı."
}

Format-Volume -DriveLetter $DriveLetter -FileSystem FAT32 -NewFileSystemLabel "YVANO03SB" -Force -Confirm:$false | Out-Null
$usbRoot = "$($DriveLetter):\"
Copy-Item -LiteralPath (Join-Path $Stage "EFI") -Destination $usbRoot -Recurse -Force
$versionMarker = Join-Path $usbRoot "EFI\\BOOT\\YVANO.VERSION"
[IO.File]::WriteAllText($versionMarker, ($YvanoVersion + [Environment]::NewLine), [Text.UTF8Encoding]::new($false))

foreach ($name in @("BOOTX64.EFI", "grubx64.efi", "YVANO.EFI", "mmx64.efi", "YVANO-MOK.cer")) {
    if (!(Test-Path (Join-Path $usbRoot "EFI\BOOT\$name") -PathType Leaf)) {
        throw "USB dosya kontrolü başarısız: $name"
    }
}

Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
Write-Host ""
Write-Host "YVANO SECURE BOOT USB HAZIR." -ForegroundColor Green
Write-Host "İlk açılışta shim, MOK Manager'ı açarsa Enroll key from disk seç."
Write-Host "EFI\BOOT\YVANO-MOK.cer dosyasını seçip ekranda onayla. Sonra yeniden başlat ve USB'yi bir kez daha seç."
Write-Host "Bu işlem Secure Boot'u kapatmaz ve Windows EFI/Boot Manager alanlarına yazmaz."
)
if (-not $VersionSection.Success -or -not $VersionMatch.Success) { throw "YVANO workspace version could not be read." }
$YvanoVersion = $VersionMatch.Groups[1].Value
$CertificateSubject = "CN=YVANO OS Secure Boot $YvanoVersion"

if ($RunId -notmatch '^\d+$') { throw "RunId yalnızca rakam içermelidir." }
if ($DriveLetter.Length -ne 1 -or $DriveLetter -notmatch '^[A-Z]$') { throw "DriveLetter tek bir sürücü harfi olmalıdır." }
if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    throw "GitHub CLI bulunamadı. Önce winget install --id GitHub.cli -e komutuyla kur."
}
gh auth status
if ($LASTEXITCODE -ne 0) { throw "GitHub CLI oturumu yok. Önce gh auth login çalıştır." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB") { throw "$($DriveLetter): USB olarak doğrulanamadı. Hiçbir değişiklik yapılmadı." }
if ($Disk.Size -lt 12GB -or $Disk.Size -gt 18GB) { throw "$($DriveLetter): beklenen 16 GB USB kapasitesinde değil." }
if ($Disk.IsBoot -or $Disk.IsSystem) { throw "Sistem diski tespit edildi. İşlem durduruldu." }
Write-Host "USB doğrulandı: Disk $($Disk.Number), $([math]::Round($Disk.Size / 1GB, 1)) GB" -ForegroundColor Green

if (-not (Confirm-SecureBootUEFI)) { throw "Secure Boot etkin değil veya doğrulanamadı. Akış durduruldu." }

function Get-EfiX509Subjects {
    param([byte[]]$Data)
    $subjects = @()
    $offset = 0
    while ($offset + 28 -le $Data.Length) {
        $listSize = [BitConverter]::ToUInt32($Data, $offset + 16)
        $headerSize = [BitConverter]::ToUInt32($Data, $offset + 20)
        $signatureSize = [BitConverter]::ToUInt32($Data, $offset + 24)
        if ($listSize -lt 28 -or $signatureSize -lt 16 -or $offset + $listSize -gt $Data.Length) {
            throw "UEFI signature database biçimi geçersiz."
        }

        $typeBytes = New-Object byte[] 16
        [Array]::Copy($Data, $offset, $typeBytes, 0, 16)
        $typeGuid = [Guid]::new($typeBytes)

        if ($typeGuid.ToString() -eq "a5c059a1-94e4-4aa7-87b5-ab155c2bf072") {
            $entry = $offset + 28 + $headerSize
            $end = $offset + $listSize
            while ($entry + $signatureSize -le $end) {
                $certificateLength = [int]$signatureSize - 16
                if ($certificateLength -gt 0) {
                    $certificateBytes = New-Object byte[] $certificateLength
                    [Array]::Copy($Data, $entry + 16, $certificateBytes, 0, $certificateLength)
                    try {
                        $certificate = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($certificateBytes)
                        $subjects += $certificate.Subject
                        $certificate.Dispose()
                    } catch { }
                }
                $entry += $signatureSize
            }
        }
        $offset += $listSize
    }
    return $subjects
}

$db = Get-SecureBootUEFI -Name db
$dbSubjects = Get-EfiX509Subjects -Data $db.Bytes

if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
New-Item -ItemType Directory -Path $Stage | Out-Null
gh run download $RunId --repo $Repo --name $Artifact --dir $Stage
if ($LASTEXITCODE -ne 0) { throw "Secure Boot medya şablonu indirilemedi. USB değiştirilmedi." }

$BootDirectory = Join-Path $Stage "EFI\BOOT"
$Shim = Join-Path $BootDirectory "BOOTX64.EFI"
$SecondStage = Join-Path $BootDirectory "grubx64.efi"
$Kernel = Join-Path $BootDirectory "YVANO.EFI"
$MokManager = Join-Path $BootDirectory "mmx64.efi"
foreach ($file in @($Shim, $SecondStage, $Kernel, $MokManager)) {
    if (!(Test-Path $file -PathType Leaf)) { throw "Şablonda eksik dosya: $file. USB değiştirilmedi." }
}

$shimSignature = Get-AuthenticodeSignature -FilePath $Shim
if ($null -eq $shimSignature.SignerCertificate) { throw "Microsoft shim imzası okunamadı. USB değiştirilmedi." }
$shimIssuer = [string]$shimSignature.SignerCertificate.Issuer
$shimCaName = ""
if ($shimIssuer.Contains("Microsoft Corporation UEFI CA 2011")) {
    $shimCaName = "Microsoft Corporation UEFI CA 2011"
} elseif ($shimIssuer.Contains("Microsoft UEFI CA 2023")) {
    $shimCaName = "Microsoft UEFI CA 2023"
} else {
    throw "Beklenmeyen shim imza sağlayıcısı: $shimIssuer"
}

$shimCaFound = $false
foreach ($subject in $dbSubjects) {
    if ([string]$subject -like "*$shimCaName*") {
        $shimCaFound = $true
        break
    }
}
if ($shimCaFound -eq $false) { throw "Bilgisayarın UEFI db veritabanında $shimCaName bulunamadı. Firmware değiştirilmedi." }

$mokManagerSignature = Get-AuthenticodeSignature -FilePath $MokManager
if ($null -eq $mokManagerSignature.SignerCertificate) { throw "MokManager imzası okunamadı. USB değiştirilmedi." }
$mokManagerIssuer = [string]$mokManagerSignature.SignerCertificate.Issuer
if ($mokManagerIssuer.Contains("Fedora Secure Boot CA") -eq $false) {
    throw "MokManager beklenen Fedora üretici imzasını taşımıyor. USB değiştirilmedi."
}

Write-Host "Microsoft shim imzası ve bilgisayarın UEFI db CA eşleşmesi: PASS" -ForegroundColor Green
Write-Host "Fedora MokManager imzası: PASS" -ForegroundColor Green

if ($PreflightOnly) {
    Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "PREFLIGHT PASS: USB ve firmware değişkenleri değiştirilmedi." -ForegroundColor Green
    return
}

New-Item -ItemType Directory -Path $KeyDirectory -Force | Out-Null
$publicCertificatePath = Join-Path $KeyDirectory "YVANO-MOK.cer"
$certificate = Get-ChildItem Cert:\CurrentUser\My | Where-Object {
    $_.Subject -eq $CertificateSubject -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date)
} | Sort-Object NotAfter -Descending | Select-Object -First 1

if ($null -eq $certificate) {
    $certificate = New-SelfSignedCertificate -Subject $CertificateSubject -CertStoreLocation "Cert:\CurrentUser\My" -Type CodeSigningCert -KeyAlgorithm RSA -KeyLength 2048 -HashAlgorithm SHA256 -KeyUsage DigitalSignature -KeyExportPolicy Exportable -NotAfter (Get-Date).AddYears(5)
}

Export-Certificate -Cert $certificate -FilePath $publicCertificatePath -Type CERT -Force | Out-Null
$privateKeyBackupPath = Join-Path $KeyDirectory "YVANO-MOK-$($certificate.Thumbprint).pfx"
if (!(Test-Path $privateKeyBackupPath)) {
    $pfxPassword = Read-Host "Özel imza anahtarı yedeği için parola belirle" -AsSecureString
    Export-PfxCertificate -Cert $certificate -FilePath $privateKeyBackupPath -Password $pfxPassword -Force | Out-Null
}

foreach ($file in @($SecondStage, $Kernel)) {
    $null = Set-AuthenticodeSignature -FilePath $file -Certificate $certificate -HashAlgorithm SHA256
    $verified = Get-AuthenticodeSignature -FilePath $file
    if ($null -eq $verified.SignerCertificate) { throw "EFI imzası okunamadı: $file. USB biçimlendirilmedi." }
    if ($verified.SignerCertificate.Thumbprint -ne $certificate.Thumbprint) { throw "EFI imza sertifikası eşleşmedi: $file. USB biçimlendirilmedi." }
    if ([string]$verified.Status -eq "NotSigned") { throw "EFI dosyası imzasız kaldı: $file. USB biçimlendirilmedi." }
    if ([string]$verified.Status -eq "HashMismatch") { throw "EFI imza özeti uyuşmuyor: $file. USB biçimlendirilmedi." }
    Write-Host "İmzalandı: $(Split-Path $file -Leaf)" -ForegroundColor Green
}

Copy-Item -LiteralPath $publicCertificatePath -Destination (Join-Path $BootDirectory "YVANO-MOK.cer") -Force

Write-Host ""
Write-Host "Hazırlanacak USB: $($DriveLetter): ($([math]::Round($Disk.Size / 1GB, 1)) GB)" -ForegroundColor Yellow
Write-Host "Özel anahtar yalnızca bu bilgisayarda kalacak: $privateKeyBackupPath"
Write-Host "UEFI NVRAM, PK, KEK, db, dbx, Secure Boot ve Windows Boot Manager ayarlarına yazılmayacak."
$confirmUsb = Read-Host "Yalnızca USB'yi biçimlendirip Secure Boot MVP3 hazırlamak için YVANO-USB yaz"
if ($confirmUsb -cne "YVANO-USB") { throw "İşlem iptal edildi. USB biçimlendirilmedi." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB" -or $Disk.Size -lt 12GB -or $Disk.Size -gt 18GB -or $Disk.IsBoot -or $Disk.IsSystem) {
    throw "Son USB doğrulaması başarısız. Biçimlendirme yapılmadı."
}

Format-Volume -DriveLetter $DriveLetter -FileSystem FAT32 -NewFileSystemLabel "YVANO03SB" -Force -Confirm:$false | Out-Null
$usbRoot = "$($DriveLetter):\"
Copy-Item -LiteralPath (Join-Path $Stage "EFI") -Destination $usbRoot -Recurse -Force

foreach ($name in @("BOOTX64.EFI", "grubx64.efi", "YVANO.EFI", "mmx64.efi", "YVANO-MOK.cer")) {
    if (!(Test-Path (Join-Path $usbRoot "EFI\BOOT\$name") -PathType Leaf)) {
        throw "USB dosya kontrolü başarısız: $name"
    }
}

Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
Write-Host ""
Write-Host "YVANO SECURE BOOT USB HAZIR." -ForegroundColor Green
Write-Host "İlk açılışta shim, MOK Manager'ı açarsa Enroll key from disk seç."
Write-Host "EFI\BOOT\YVANO-MOK.cer dosyasını seçip ekranda onayla. Sonra yeniden başlat ve USB'yi bir kez daha seç."
Write-Host "Bu işlem Secure Boot'u kapatmaz ve Windows EFI/Boot Manager alanlarına yazmaz."
