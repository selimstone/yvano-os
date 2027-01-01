#Requires -RunAsAdministrator
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+$')]
    [string]$RunId,
    [ValidatePattern('^[A-Za-z]

$ErrorActionPreference = "Stop"
$Repo = "selimstone/yvano-os"
$Artifact = "yvano-os-0.3.0-secure-boot-template"
$DriveLetter = $DriveLetter.ToUpperInvariant()
$Stage = Join-Path $env:TEMP "yvano-secure-boot-$RunId"
$KeyDirectory = Join-Path $env:USERPROFILE "YVANO-SecureBoot"
$CertificateSubject = "CN=YVANO OS Secure Boot MVP 0.3.0"
$ShimGuid = "605dab50-e046-4300-abb6-3dd810dd8b23"
$EfiCertX509Guid = "a5c059a1-94e4-4aa7-87b5-ab155c2bf072"
$VariableAttributes = [uint32]7

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    throw "GitHub CLI bulunamadı. Önce winget install --id GitHub.cli -e komutuyla kur."
}
gh auth status
if ($LASTEXITCODE -ne 0) { throw "GitHub CLI oturumu yok. Önce gh auth login çalıştır." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB" -or $Disk.Size -lt 12GB -or $Disk.Size -gt 18GB -or $Disk.IsBoot -or $Disk.IsSystem) {
    throw "$($DriveLetter): beklenen 16 GB USB olarak doğrulanamadı. Hiçbir değişiklik yapılmadı."
}
Write-Host "USB doğrulandı: Disk $($Disk.Number), $([math]::Round($Disk.Size / 1GB, 1)) GB" -ForegroundColor Green

if (-not (Confirm-SecureBootUEFI)) { throw "Secure Boot etkin değil veya doğrulanamadı. Bu akış durduruldu." }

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
        if ($typeGuid.ToString() -eq $EfiCertX509Guid) {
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
Write-Host "Firmware trust database certificates:" -ForegroundColor Cyan
$dbSubjects | Where-Object { $_ -match "Microsoft.*UEFI CA" } | ForEach-Object { Write-Host "  $_" }

if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
New-Item -ItemType Directory -Path $Stage | Out-Null
gh run download $RunId --repo $Repo --name $Artifact --dir $Stage
if ($LASTEXITCODE -ne 0) { throw "Secure Boot şablonu indirilemedi. USB değiştirilmedi." }

$BootDirectory = Join-Path $Stage "EFI\BOOT"
$Shim = Join-Path $BootDirectory "BOOTX64.EFI"
$SecondStage = Join-Path $BootDirectory "grubx64.efi"
$Kernel = Join-Path $BootDirectory "YVANO.EFI"
$MokManager = Join-Path $BootDirectory "mmx64.efi"
foreach ($file in @($Shim, $SecondStage, $Kernel, $MokManager)) {
    if (!(Test-Path $file -PathType Leaf)) { throw "Şablonda eksik dosya: $file. USB değiştirilmedi." }
}

$trustedMicrosoftCas = @(
    "Microsoft Corporation UEFI CA 2011",
    "Microsoft UEFI CA 2023"
) | Where-Object {
    $candidateCa = $_
    $dbSubjects | Where-Object { $_ -match [regex]::Escape($candidateCa) }
}
if (-not $trustedMicrosoftCas -or $trustedMicrosoftCas.Count -eq 0) {
    throw "UEFI db içinde desteklenen Microsoft UEFI CA 2011/2023 bulunamadı. Firmware ayarlarına dokunmadan duruldu."
}

function Get-TrustedMicrosoftUefiCa {
    param([System.Security.Cryptography.X509Certificates.X509Certificate2]$SignerCertificate, [string]$ImageName)
    if ($null -eq $SignerCertificate) {
        throw "$ImageName imzası doğrulanamadı. USB değiştirilmedi."
    }
    $issuer = $SignerCertificate.Issuer
    if ($issuer -notmatch "Microsoft Corporation UEFI CA 2011|Microsoft UEFI CA 2023") {
        throw "$ImageName için beklenmeyen Microsoft imza sağlayıcısı: $issuer"
    }
    return $issuer
}

$shimSignature = Get-AuthenticodeSignature -FilePath $Shim
$shimCa = Get-TrustedMicrosoftUefiCa -SignerCertificate $shimSignature.SignerCertificate -ImageName "shim 16.1"

$shimCaName = $shimCa -replace '^.*CN=([^,/]+).*$', '$1'
$shimCaName = [string]$shimCaName
$shimCaName = $shimCaName.Trim()
$shimCaFound = $false
foreach ($subject in $dbSubjects) {
    if ([string]$subject -like "*$shimCaName*") {
        $shimCaFound = $true
        break
    }
}
if ($shimCaFound -eq $false) {
    throw "shim imzasındaki Microsoft CA bilgisayarın UEFI db veritabanında bulunamadı. Firmware değiştirilmedi."
}

$mokManagerSignature = Get-AuthenticodeSignature -FilePath $MokManager
$mokManagerCertificate = $mokManagerSignature.SignerCertificate
if ($null -eq $mokManagerCertificate) {
    throw "MokManager imzası okunamadı. USB değiştirilmedi."
}
$mokManagerIssuer = [string]$mokManagerCertificate.Issuer
$mokManagerTrusted = $mokManagerIssuer.Contains("Fedora Secure Boot CA")
if ($mokManagerTrusted -eq $false) {
    throw "MokManager, shim'in Fedora üretici sertifikasıyla doğrulanamadı. USB değiştirilmedi."
}

Write-Host "UEFI db güvenilir Microsoft CA kayıtları: $($trustedMicrosoftCas -join '; ')" -ForegroundColor Green
Write-Host "shim imza sağlayıcısı: $shimCa" -ForegroundColor Green
Write-Host "MokManager Fedora Secure Boot CA imzası taşıyor; shim bunu üretici anahtarıyla doğrulayacak." -ForegroundColor Green

if ($PreflightOnly) {
    Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "PREFLIGHT PASS: USB ve UEFI NVRAM değiştirilmedi." -ForegroundColor Green
    Write-Host "Bu bilgisayar, Secure Boot açıkken seçilen Microsoft shim imza zincirini güvenilir buluyor."
    return
}

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class YvanoFirmwareApi
{
    private const UInt32 TOKEN_QUERY = 0x0008;
    private const UInt32 TOKEN_ADJUST_PRIVILEGES = 0x0020;
    private const UInt32 SE_PRIVILEGE_ENABLED = 0x00000002;

    [StructLayout(LayoutKind.Sequential)]
    private struct LUID { public UInt32 LowPart; public Int32 HighPart; }

    [StructLayout(LayoutKind.Sequential)]
    private struct LUID_AND_ATTRIBUTES { public LUID Luid; public UInt32 Attributes; }

    [StructLayout(LayoutKind.Sequential)]
    private struct TOKEN_PRIVILEGES { public UInt32 PrivilegeCount; public LUID_AND_ATTRIBUTES Privileges; }

    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentProcess();

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CloseHandle(IntPtr handle);

    [DllImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool OpenProcessToken(IntPtr process, UInt32 access, out IntPtr token);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool LookupPrivilegeValue(string systemName, string name, out LUID luid);

    [DllImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool AdjustTokenPrivileges(IntPtr token, bool disableAll, ref TOKEN_PRIVILEGES newState, UInt32 bufferLength, IntPtr previousState, IntPtr returnLength);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "SetFirmwareEnvironmentVariableExW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool SetVariable(string name, string guid, byte[] data, UInt32 size, UInt32 attributes);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "SetFirmwareEnvironmentVariableExW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool DeleteVariable(string name, string guid, IntPtr data, UInt32 size, UInt32 attributes);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "GetFirmwareEnvironmentVariableExW")]
    public static extern UInt32 GetVariable(string name, string guid, [Out] byte[] data, UInt32 size, out UInt32 attributes);

    public static void EnableFirmwarePrivilege()
    {
        IntPtr token;
        if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_ADJUST_PRIVILEGES, out token))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "OpenProcessToken failed");
        try {
            LUID luid;
            if (!LookupPrivilegeValue(null, "SeSystemEnvironmentPrivilege", out luid))
                throw new Win32Exception(Marshal.GetLastWin32Error(), "LookupPrivilegeValue failed");
            TOKEN_PRIVILEGES privileges = new TOKEN_PRIVILEGES();
            privileges.PrivilegeCount = 1;
            privileges.Privileges.Luid = luid;
            privileges.Privileges.Attributes = SE_PRIVILEGE_ENABLED;
            if (!AdjustTokenPrivileges(token, false, ref privileges, (UInt32)Marshal.SizeOf(typeof(TOKEN_PRIVILEGES)), IntPtr.Zero, IntPtr.Zero))
                throw new Win32Exception(Marshal.GetLastWin32Error(), "AdjustTokenPrivileges failed");
            int error = Marshal.GetLastWin32Error();
            if (error == 1300) throw new Win32Exception(error, "SeSystemEnvironmentPrivilege is not assigned");
        }
        finally { CloseHandle(token); }
    }

    public static bool Exists(string name, string guid)
    {
        byte[] buffer = new byte[4096];
        UInt32 attributes;
        UInt32 length = GetVariable(name, guid, buffer, (UInt32)buffer.Length, out attributes);
        if (length > 0) return true;
        int error = Marshal.GetLastWin32Error();
        if (error == 203) return false;
        throw new Win32Exception(error, "Unable to read firmware variable " + name);
    }

    public static void Remove(string name, string guid)
    {
        if (!DeleteVariable(name, guid, IntPtr.Zero, 0, 0))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "Unable to remove firmware variable " + name);
    }
}
'@

[YvanoFirmwareApi]::EnableFirmwarePrivilege()
if ([YvanoFirmwareApi]::Exists("MokNew", "{$ShimGuid}") -or [YvanoFirmwareApi]::Exists("MokAuth", "{$ShimGuid}")) {
    throw "Bekleyen bir MOK isteği zaten var. Üzerine yazılmadı; önce mevcut isteği tamamlayın veya iptal edin."
}

New-Item -ItemType Directory -Path $KeyDirectory -Force | Out-Null
$publicCertificatePath = Join-Path $KeyDirectory "YVANO-MOK.cer"
$privateKeyBackupPath = $null
$certificate = Get-ChildItem Cert:\CurrentUser\My | Where-Object {
    $_.Subject -eq $CertificateSubject -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date)
} | Sort-Object NotAfter -Descending | Select-Object -First 1

if ($null -eq $certificate) {
    $certificate = New-SelfSignedCertificate -Subject $CertificateSubject -CertStoreLocation "Cert:\CurrentUser\My" -Type CodeSigningCert -KeyAlgorithm RSA -KeyLength 2048 -HashAlgorithm SHA256 -KeyUsage DigitalSignature -KeyExportPolicy Exportable -NotAfter (Get-Date).AddYears(5)
}
Export-Certificate -Cert $certificate -FilePath $publicCertificatePath -Type CERT -Force | Out-Null
$privateKeyBackupPath = Join-Path $KeyDirectory "YVANO-MOK-$($certificate.Thumbprint).pfx"
if (!(Test-Path $privateKeyBackupPath)) {
    $pfxPassword = Read-Host "YVANO özel imza anahtarı yedek dosyası için parola belirle" -AsSecureString
    Export-PfxCertificate -Cert $certificate -FilePath $privateKeyBackupPath -Password $pfxPassword -Force | Out-Null
}
$certificateBytes = [System.IO.File]::ReadAllBytes($publicCertificatePath)

foreach ($file in @($SecondStage, $Kernel)) {
    $null = Set-AuthenticodeSignature -FilePath $file -Certificate $certificate -HashAlgorithm SHA256
    $verified = Get-AuthenticodeSignature -FilePath $file
    if ($null -eq $verified.SignerCertificate -or
        $verified.SignerCertificate.Thumbprint -ne $certificate.Thumbprint -or
        [string]$verified.Status -in @("NotSigned", "HashMismatch")) {
        throw "EFI imzası doğrulanamadı: $file. USB henüz biçimlendirilmedi."
    }
    Write-Host "İmzalandı: $(Split-Path $file -Leaf) [$($verified.Status)]" -ForegroundColor Green
}

Write-Host ""
Write-Host "Hazırlanacak USB: $($DriveLetter): ($([math]::Round($Disk.Size / 1GB, 1)) GB)" -ForegroundColor Yellow
Write-Host "İmzalama anahtarı: $($certificate.Thumbprint)"
Write-Host "Özel anahtar yedeği: $privateKeyBackupPath"
Write-Host "Yalnızca $($DriveLetter): bölümü biçimlendirilecek."
Write-Host "Secure Boot, PK, KEK, db, dbx, Windows Boot Manager ve dahili EFI bölümü değiştirilmeyecek."
$confirmUsb = Read-Host "USB'yi hazırlamak için YVANO-USB yaz"
if ($confirmUsb -cne "YVANO-USB") { throw "İşlem iptal edildi. USB biçimlendirilmedi." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB" -or $Disk.Size -lt 12GB -or $Disk.Size -gt 18GB -or $Disk.IsBoot -or $Disk.IsSystem) {
    throw "Son USB doğrulaması başarısız. Biçimlendirme yapılmadı."
}
Format-Volume -DriveLetter $DriveLetter -FileSystem FAT32 -NewFileSystemLabel "YVANO03SB" -Force -Confirm:$false | Out-Null
$usbRoot = "$($DriveLetter):\"
Copy-Item -LiteralPath (Join-Path $Stage "EFI") -Destination $usbRoot -Recurse -Force
foreach ($name in @("BOOTX64.EFI", "grubx64.efi", "YVANO.EFI", "mmx64.efi")) {
    if (!(Test-Path (Join-Path $usbRoot "EFI\BOOT\$name") -PathType Leaf)) {
        throw "USB dosya kontrolü başarısız: $name"
    }
}
Write-Host "Secure Boot USB dosyaları kopyalandı ve doğrulandı." -ForegroundColor Green

$usbPartitionAgain = Get-Partition -DriveLetter $DriveLetter
$usbDiskAgain = Get-Disk -Number $usbPartitionAgain.DiskNumber
if ($usbDiskAgain.Number -ne $Disk.Number -or [string]$usbDiskAgain.BusType -ne "USB") {
    throw "USB son kontrolünde değişiklik algılandı. MOK isteği yazılmadı."
}

$mokPassword = Read-Host "MOK Manager'da bir kez gireceğin 8-64 karakterlik parola" -AsSecureString
$mokPasswordAgain = Read-Host "MOK parolasını tekrar gir" -AsSecureString
$ptr1 = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($mokPassword)
$ptr2 = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($mokPasswordAgain)
try {
    $plain1 = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr1)
    $plain2 = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr2)
    if ($plain1.Length -lt 8 -or $plain1.Length -gt 64 -or
        $plain1 -cnotmatch '^[A-Za-z0-9]+

    $signatureType = [Guid]::Parse($EfiCertX509Guid).ToByteArray()
    $signatureOwner = [Guid]::Parse($ShimGuid).ToByteArray()
    $listSize = [uint32](28 + 16 + $certificateBytes.Length)
    $signatureSize = [uint32](16 + $certificateBytes.Length)
    $mokNew = New-Object byte[] ([int]$listSize)
    [Array]::Copy($signatureType, 0, $mokNew, 0, 16)
    [Array]::Copy([BitConverter]::GetBytes($listSize), 0, $mokNew, 16, 4)
    [Array]::Copy([BitConverter]::GetBytes([uint32]0), 0, $mokNew, 20, 4)
    [Array]::Copy([BitConverter]::GetBytes($signatureSize), 0, $mokNew, 24, 4)
    [Array]::Copy($signatureOwner, 0, $mokNew, 28, 16)
    [Array]::Copy($certificateBytes, 0, $mokNew, 44, $certificateBytes.Length)

    $passwordBytes = [Text.Encoding]::Unicode.GetBytes($plain1)
    $authInput = New-Object byte[] ($mokNew.Length + $passwordBytes.Length)
    [Array]::Copy($mokNew, 0, $authInput, 0, $mokNew.Length)
    [Array]::Copy($passwordBytes, 0, $authInput, $mokNew.Length, $passwordBytes.Length)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $mokAuth = $sha.ComputeHash($authInput) } finally { $sha.Dispose() }

    Write-Host ""
    Write-Host "Şimdi yalnızca shim'in MOK kayıt isteği yazılacak." -ForegroundColor Yellow
    Write-Host "Secure Boot kapatılmayacak; firmware db/PK/KEK anahtarları değiştirilmeyecek."
    Write-Host "Sonraki USB açılışında MokManager, YVANO imza sertifikasını onaylamanı isteyecek."
    $confirmEnroll = Read-Host "MOK kayıt isteğini yazmak için MOK-ISTEGI yaz"
    if ($confirmEnroll -cne "MOK-ISTEGI") { throw "MOK isteği iptal edildi. USB hazır; NVRAM isteği yazılmadı." }

    if (-not [YvanoFirmwareApi]::SetVariable("MokNew", "{$ShimGuid}", $mokNew, [uint32]$mokNew.Length, $VariableAttributes)) {
        $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw [ComponentModel.Win32Exception]::new($errorCode, "MokNew yazılamadı. Firmware isteği reddetti.")
    }
    if (-not [YvanoFirmwareApi]::SetVariable("MokAuth", "{$ShimGuid}", $mokAuth, [uint32]$mokAuth.Length, $VariableAttributes)) {
        $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        [YvanoFirmwareApi]::Remove("MokNew", "{$ShimGuid}")
        throw [ComponentModel.Win32Exception]::new($errorCode, "MokAuth yazılamadı; MokNew isteği geri alındı.")
    }
    if (-not [YvanoFirmwareApi]::Exists("MokNew", "{$ShimGuid}") -or -not [YvanoFirmwareApi]::Exists("MokAuth", "{$ShimGuid}")) {
        [YvanoFirmwareApi]::Remove("MokAuth", "{$ShimGuid}")
        [YvanoFirmwareApi]::Remove("MokNew", "{$ShimGuid}")
        throw "MOK istek doğrulaması başarısız; istek değişkenleri geri alındı."
    }
}
finally {
    if ($ptr1 -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr1) }
    if ($ptr2 -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr2) }
    $plain1 = $null
    $plain2 = $null
    $passwordBytes = $null
    $authInput = $null
    $mokAuth = $null
    $mokNew = $null
}

Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
Write-Host ""
Write-Host "YVANO SECURE BOOT USB HAZIR." -ForegroundColor Green
Write-Host "MOK kayıt isteği UEFI NVRAM'e yazıldı. İlk USB açılışında MokManager gelmeli."
Write-Host "Sertifika parmak izi: $($certificate.Thumbprint)"
Write-Host "Özel anahtar yedeğini kimseyle paylaşma: $privateKeyBackupPath"
Write-Host "Secure Boot hâlâ açık; Windows Boot Manager ve dahili disk değiştirilmedi."
)]
    [string]$DriveLetter = "D",

    [switch]$PreflightOnly
)

$ErrorActionPreference = "Stop"
$Repo = "selimstone/yvano-os"
$Artifact = "yvano-os-0.3.0-secure-boot-template"
$DriveLetter = $DriveLetter.ToUpperInvariant()
$Stage = Join-Path $env:TEMP "yvano-secure-boot-$RunId"
$KeyDirectory = Join-Path $env:USERPROFILE "YVANO-SecureBoot"
$CertificateSubject = "CN=YVANO OS Secure Boot MVP 0.3.0"
$ShimGuid = "605dab50-e046-4300-abb6-3dd810dd8b23"
$EfiCertX509Guid = "a5c059a1-94e4-4aa7-87b5-ab155c2bf072"
$VariableAttributes = [uint32]7

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    throw "GitHub CLI bulunamadı. Önce winget install --id GitHub.cli -e komutuyla kur."
}
gh auth status
if ($LASTEXITCODE -ne 0) { throw "GitHub CLI oturumu yok. Önce gh auth login çalıştır." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB" -or $Disk.Size -lt 12GB -or $Disk.Size -gt 18GB -or $Disk.IsBoot -or $Disk.IsSystem) {
    throw "$($DriveLetter): beklenen 16 GB USB olarak doğrulanamadı. Hiçbir değişiklik yapılmadı."
}
Write-Host "USB doğrulandı: Disk $($Disk.Number), $([math]::Round($Disk.Size / 1GB, 1)) GB" -ForegroundColor Green

if (-not (Confirm-SecureBootUEFI)) { throw "Secure Boot etkin değil veya doğrulanamadı. Bu akış durduruldu." }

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
        if ($typeGuid.ToString() -eq $EfiCertX509Guid) {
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
Write-Host "Firmware trust database certificates:" -ForegroundColor Cyan
$dbSubjects | Where-Object { $_ -match "Microsoft.*UEFI CA" } | ForEach-Object { Write-Host "  $_" }

if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
New-Item -ItemType Directory -Path $Stage | Out-Null
gh run download $RunId --repo $Repo --name $Artifact --dir $Stage
if ($LASTEXITCODE -ne 0) { throw "Secure Boot şablonu indirilemedi. USB değiştirilmedi." }

$BootDirectory = Join-Path $Stage "EFI\BOOT"
$Shim = Join-Path $BootDirectory "BOOTX64.EFI"
$SecondStage = Join-Path $BootDirectory "grubx64.efi"
$Kernel = Join-Path $BootDirectory "YVANO.EFI"
$MokManager = Join-Path $BootDirectory "mmx64.efi"
foreach ($file in @($Shim, $SecondStage, $Kernel, $MokManager)) {
    if (!(Test-Path $file -PathType Leaf)) { throw "Şablonda eksik dosya: $file. USB değiştirilmedi." }
}

$shimSignature = Get-AuthenticodeSignature -FilePath $Shim
if ($null -eq $shimSignature.SignerCertificate) { throw "Microsoft imzalı shim doğrulanamadı. USB değiştirilmedi." }
$shimIssuer = $shimSignature.SignerCertificate.Issuer
if ($shimIssuer -match "Microsoft Corporation UEFI CA 2011") {
    $requiredCa = "Microsoft Corporation UEFI CA 2011"
} elseif ($shimIssuer -match "Microsoft UEFI CA 2023") {
    $requiredCa = "Microsoft UEFI CA 2023"
} else {
    throw "Beklenmeyen shim imza sağlayıcısı: $shimIssuer"
}
if (-not ($dbSubjects | Where-Object { $_ -match [regex]::Escape($requiredCa) })) {
    throw "Bu bilgisayarın UEFI db veritabanında $requiredCa bulunamadı. Firmware ayarlarına dokunmadan duruldu."
}
Write-Host "Microsoft shim imzası firmware db ile eşleşiyor: $requiredCa" -ForegroundColor Green

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class YvanoFirmwareApi
{
    private const UInt32 TOKEN_QUERY = 0x0008;
    private const UInt32 TOKEN_ADJUST_PRIVILEGES = 0x0020;
    private const UInt32 SE_PRIVILEGE_ENABLED = 0x00000002;

    [StructLayout(LayoutKind.Sequential)]
    private struct LUID { public UInt32 LowPart; public Int32 HighPart; }

    [StructLayout(LayoutKind.Sequential)]
    private struct LUID_AND_ATTRIBUTES { public LUID Luid; public UInt32 Attributes; }

    [StructLayout(LayoutKind.Sequential)]
    private struct TOKEN_PRIVILEGES { public UInt32 PrivilegeCount; public LUID_AND_ATTRIBUTES Privileges; }

    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentProcess();

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CloseHandle(IntPtr handle);

    [DllImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool OpenProcessToken(IntPtr process, UInt32 access, out IntPtr token);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool LookupPrivilegeValue(string systemName, string name, out LUID luid);

    [DllImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool AdjustTokenPrivileges(IntPtr token, bool disableAll, ref TOKEN_PRIVILEGES newState, UInt32 bufferLength, IntPtr previousState, IntPtr returnLength);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "SetFirmwareEnvironmentVariableExW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool SetVariable(string name, string guid, byte[] data, UInt32 size, UInt32 attributes);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "SetFirmwareEnvironmentVariableExW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool DeleteVariable(string name, string guid, IntPtr data, UInt32 size, UInt32 attributes);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "GetFirmwareEnvironmentVariableExW")]
    public static extern UInt32 GetVariable(string name, string guid, [Out] byte[] data, UInt32 size, out UInt32 attributes);

    public static void EnableFirmwarePrivilege()
    {
        IntPtr token;
        if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_ADJUST_PRIVILEGES, out token))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "OpenProcessToken failed");
        try {
            LUID luid;
            if (!LookupPrivilegeValue(null, "SeSystemEnvironmentPrivilege", out luid))
                throw new Win32Exception(Marshal.GetLastWin32Error(), "LookupPrivilegeValue failed");
            TOKEN_PRIVILEGES privileges = new TOKEN_PRIVILEGES();
            privileges.PrivilegeCount = 1;
            privileges.Privileges.Luid = luid;
            privileges.Privileges.Attributes = SE_PRIVILEGE_ENABLED;
            if (!AdjustTokenPrivileges(token, false, ref privileges, (UInt32)Marshal.SizeOf(typeof(TOKEN_PRIVILEGES)), IntPtr.Zero, IntPtr.Zero))
                throw new Win32Exception(Marshal.GetLastWin32Error(), "AdjustTokenPrivileges failed");
            int error = Marshal.GetLastWin32Error();
            if (error == 1300) throw new Win32Exception(error, "SeSystemEnvironmentPrivilege is not assigned");
        }
        finally { CloseHandle(token); }
    }

    public static bool Exists(string name, string guid)
    {
        byte[] buffer = new byte[4096];
        UInt32 attributes;
        UInt32 length = GetVariable(name, guid, buffer, (UInt32)buffer.Length, out attributes);
        if (length > 0) return true;
        int error = Marshal.GetLastWin32Error();
        if (error == 203) return false;
        throw new Win32Exception(error, "Unable to read firmware variable " + name);
    }

    public static void Remove(string name, string guid)
    {
        if (!DeleteVariable(name, guid, IntPtr.Zero, 0, 0))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "Unable to remove firmware variable " + name);
    }
}
'@

[YvanoFirmwareApi]::EnableFirmwarePrivilege()
if ([YvanoFirmwareApi]::Exists("MokNew", "{$ShimGuid}") -or [YvanoFirmwareApi]::Exists("MokAuth", "{$ShimGuid}")) {
    throw "Bekleyen bir MOK isteği zaten var. Üzerine yazılmadı; önce mevcut isteği tamamlayın veya iptal edin."
}

New-Item -ItemType Directory -Path $KeyDirectory -Force | Out-Null
$publicCertificatePath = Join-Path $KeyDirectory "YVANO-MOK.cer"
$privateKeyBackupPath = Join-Path $KeyDirectory "YVANO-MOK.pfx"
$certificate = Get-ChildItem Cert:\CurrentUser\My | Where-Object {
    $_.Subject -eq $CertificateSubject -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date)
} | Sort-Object NotAfter -Descending | Select-Object -First 1

if ($null -eq $certificate) {
    $certificate = New-SelfSignedCertificate -Subject $CertificateSubject -CertStoreLocation "Cert:\CurrentUser\My" -Type CodeSigningCert -KeyAlgorithm RSA -KeyLength 2048 -HashAlgorithm SHA256 -KeyUsage DigitalSignature -KeyExportPolicy Exportable -NotAfter (Get-Date).AddYears(5)
}
Export-Certificate -Cert $certificate -FilePath $publicCertificatePath -Type CERT -Force | Out-Null
if (!(Test-Path $privateKeyBackupPath)) {
    $pfxPassword = Read-Host "YVANO özel imza anahtarı yedek dosyası için parola belirle" -AsSecureString
    Export-PfxCertificate -Cert $certificate -FilePath $privateKeyBackupPath -Password $pfxPassword -Force | Out-Null
}
$certificateBytes = [System.IO.File]::ReadAllBytes($publicCertificatePath)

foreach ($file in @($SecondStage, $Kernel)) {
    $null = Set-AuthenticodeSignature -FilePath $file -Certificate $certificate -HashAlgorithm SHA256
    $verified = Get-AuthenticodeSignature -FilePath $file
    if ($null -eq $verified.SignerCertificate -or $verified.SignerCertificate.Thumbprint -ne $certificate.Thumbprint) {
        throw "EFI imzası doğrulanamadı: $file. USB henüz biçimlendirilmedi."
    }
    Write-Host "İmzalandı: $(Split-Path $file -Leaf) [$($verified.Status)]" -ForegroundColor Green
}

Write-Host ""
Write-Host "Hazırlanacak USB: $($DriveLetter): ($([math]::Round($Disk.Size / 1GB, 1)) GB)" -ForegroundColor Yellow
Write-Host "İmzalama anahtarı: $($certificate.Thumbprint)"
Write-Host "Özel anahtar yedeği: $privateKeyBackupPath"
Write-Host "Yalnızca $($DriveLetter): bölümü biçimlendirilecek."
Write-Host "Secure Boot, PK, KEK, db, dbx, Windows Boot Manager ve dahili EFI bölümü değiştirilmeyecek."
$confirmUsb = Read-Host "USB'yi hazırlamak için YVANO-USB yaz"
if ($confirmUsb -cne "YVANO-USB") { throw "İşlem iptal edildi. USB biçimlendirilmedi." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB" -or $Disk.Size -lt 12GB -or $Disk.Size -gt 18GB -or $Disk.IsBoot -or $Disk.IsSystem) {
    throw "Son USB doğrulaması başarısız. Biçimlendirme yapılmadı."
}
Format-Volume -DriveLetter $DriveLetter -FileSystem FAT32 -NewFileSystemLabel "YVANO03SB" -Force -Confirm:$false | Out-Null
$usbRoot = "$($DriveLetter):\"
Copy-Item -LiteralPath (Join-Path $Stage "EFI") -Destination $usbRoot -Recurse -Force
foreach ($name in @("BOOTX64.EFI", "grubx64.efi", "YVANO.EFI", "mmx64.efi")) {
    if (!(Test-Path (Join-Path $usbRoot "EFI\BOOT\$name") -PathType Leaf)) {
        throw "USB dosya kontrolü başarısız: $name"
    }
}
Write-Host "Secure Boot USB dosyaları kopyalandı ve doğrulandı." -ForegroundColor Green

$usbPartitionAgain = Get-Partition -DriveLetter $DriveLetter
$usbDiskAgain = Get-Disk -Number $usbPartitionAgain.DiskNumber
if ($usbDiskAgain.Number -ne $Disk.Number -or [string]$usbDiskAgain.BusType -ne "USB") {
    throw "USB son kontrolünde değişiklik algılandı. MOK isteği yazılmadı."
}

$mokPassword = Read-Host "MOK Manager'da bir kez gireceğin 8-64 karakterlik parola" -AsSecureString
$mokPasswordAgain = Read-Host "MOK parolasını tekrar gir" -AsSecureString
$ptr1 = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($mokPassword)
$ptr2 = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($mokPasswordAgain)
try {
    $plain1 = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr1)
    $plain2 = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr2)
    if ($plain1.Length -lt 8 -or $plain1.Length -gt 64 -or $plain1 -cne $plain2) {
        throw "MOK parolaları eşleşmiyor veya uzunluk 8-64 aralığında değil. MOK isteği yazılmadı."
    }

    $signatureType = [Guid]::Parse($EfiCertX509Guid).ToByteArray()
    $signatureOwner = [Guid]::Parse($ShimGuid).ToByteArray()
    $listSize = [uint32](28 + 16 + $certificateBytes.Length)
    $signatureSize = [uint32](16 + $certificateBytes.Length)
    $mokNew = New-Object byte[] ([int]$listSize)
    [Array]::Copy($signatureType, 0, $mokNew, 0, 16)
    [Array]::Copy([BitConverter]::GetBytes($listSize), 0, $mokNew, 16, 4)
    [Array]::Copy([BitConverter]::GetBytes([uint32]0), 0, $mokNew, 20, 4)
    [Array]::Copy([BitConverter]::GetBytes($signatureSize), 0, $mokNew, 24, 4)
    [Array]::Copy($signatureOwner, 0, $mokNew, 28, 16)
    [Array]::Copy($certificateBytes, 0, $mokNew, 44, $certificateBytes.Length)

    $passwordBytes = [Text.Encoding]::Unicode.GetBytes($plain1)
    $authInput = New-Object byte[] ($mokNew.Length + $passwordBytes.Length)
    [Array]::Copy($mokNew, 0, $authInput, 0, $mokNew.Length)
    [Array]::Copy($passwordBytes, 0, $authInput, $mokNew.Length, $passwordBytes.Length)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $mokAuth = $sha.ComputeHash($authInput) } finally { $sha.Dispose() }

    Write-Host ""
    Write-Host "Şimdi yalnızca shim'in MOK kayıt isteği yazılacak." -ForegroundColor Yellow
    Write-Host "Secure Boot kapatılmayacak; firmware db/PK/KEK anahtarları değiştirilmeyecek."
    Write-Host "Sonraki USB açılışında MokManager, YVANO imza sertifikasını onaylamanı isteyecek."
    $confirmEnroll = Read-Host "MOK kayıt isteğini yazmak için MOK-ISTEGI yaz"
    if ($confirmEnroll -cne "MOK-ISTEGI") { throw "MOK isteği iptal edildi. USB hazır; NVRAM isteği yazılmadı." }

    if (-not [YvanoFirmwareApi]::SetVariable("MokNew", "{$ShimGuid}", $mokNew, [uint32]$mokNew.Length, $VariableAttributes)) {
        $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw [ComponentModel.Win32Exception]::new($errorCode, "MokNew yazılamadı. Firmware isteği reddetti.")
    }
    if (-not [YvanoFirmwareApi]::SetVariable("MokAuth", "{$ShimGuid}", $mokAuth, [uint32]$mokAuth.Length, $VariableAttributes)) {
        $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        [YvanoFirmwareApi]::Remove("MokNew", "{$ShimGuid}")
        throw [ComponentModel.Win32Exception]::new($errorCode, "MokAuth yazılamadı; MokNew isteği geri alındı.")
    }
    if (-not [YvanoFirmwareApi]::Exists("MokNew", "{$ShimGuid}") -or -not [YvanoFirmwareApi]::Exists("MokAuth", "{$ShimGuid}")) {
        [YvanoFirmwareApi]::Remove("MokAuth", "{$ShimGuid}")
        [YvanoFirmwareApi]::Remove("MokNew", "{$ShimGuid}")
        throw "MOK istek doğrulaması başarısız; istek değişkenleri geri alındı."
    }
}
finally {
    if ($ptr1 -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr1) }
    if ($ptr2 -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr2) }
    $plain1 = $null
    $plain2 = $null
    $passwordBytes = $null
    $authInput = $null
    $mokAuth = $null
    $mokNew = $null
}

Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
Write-Host ""
Write-Host "YVANO SECURE BOOT USB HAZIR." -ForegroundColor Green
Write-Host "MOK kayıt isteği UEFI NVRAM'e yazıldı. İlk USB açılışında MokManager gelmeli."
Write-Host "Sertifika parmak izi: $($certificate.Thumbprint)"
Write-Host "Özel anahtar yedeğini kimseyle paylaşma: $privateKeyBackupPath"
Write-Host "Secure Boot hâlâ açık; Windows Boot Manager ve dahili disk değiştirilmedi."
 -or $plain1 -cne $plain2) {
        throw "MOK parolaları eşleşmiyor veya parola 8-64 ASCII harf/rakam değil. MOK isteği yazılmadı."
    }

    $signatureType = [Guid]::Parse($EfiCertX509Guid).ToByteArray()
    $signatureOwner = [Guid]::Parse($ShimGuid).ToByteArray()
    $listSize = [uint32](28 + 16 + $certificateBytes.Length)
    $signatureSize = [uint32](16 + $certificateBytes.Length)
    $mokNew = New-Object byte[] ([int]$listSize)
    [Array]::Copy($signatureType, 0, $mokNew, 0, 16)
    [Array]::Copy([BitConverter]::GetBytes($listSize), 0, $mokNew, 16, 4)
    [Array]::Copy([BitConverter]::GetBytes([uint32]0), 0, $mokNew, 20, 4)
    [Array]::Copy([BitConverter]::GetBytes($signatureSize), 0, $mokNew, 24, 4)
    [Array]::Copy($signatureOwner, 0, $mokNew, 28, 16)
    [Array]::Copy($certificateBytes, 0, $mokNew, 44, $certificateBytes.Length)

    $passwordBytes = [Text.Encoding]::Unicode.GetBytes($plain1)
    $authInput = New-Object byte[] ($mokNew.Length + $passwordBytes.Length)
    [Array]::Copy($mokNew, 0, $authInput, 0, $mokNew.Length)
    [Array]::Copy($passwordBytes, 0, $authInput, $mokNew.Length, $passwordBytes.Length)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $mokAuth = $sha.ComputeHash($authInput) } finally { $sha.Dispose() }

    Write-Host ""
    Write-Host "Şimdi yalnızca shim'in MOK kayıt isteği yazılacak." -ForegroundColor Yellow
    Write-Host "Secure Boot kapatılmayacak; firmware db/PK/KEK anahtarları değiştirilmeyecek."
    Write-Host "Sonraki USB açılışında MokManager, YVANO imza sertifikasını onaylamanı isteyecek."
    $confirmEnroll = Read-Host "MOK kayıt isteğini yazmak için MOK-ISTEGI yaz"
    if ($confirmEnroll -cne "MOK-ISTEGI") { throw "MOK isteği iptal edildi. USB hazır; NVRAM isteği yazılmadı." }

    if (-not [YvanoFirmwareApi]::SetVariable("MokNew", "{$ShimGuid}", $mokNew, [uint32]$mokNew.Length, $VariableAttributes)) {
        $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw [ComponentModel.Win32Exception]::new($errorCode, "MokNew yazılamadı. Firmware isteği reddetti.")
    }
    if (-not [YvanoFirmwareApi]::SetVariable("MokAuth", "{$ShimGuid}", $mokAuth, [uint32]$mokAuth.Length, $VariableAttributes)) {
        $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        [YvanoFirmwareApi]::Remove("MokNew", "{$ShimGuid}")
        throw [ComponentModel.Win32Exception]::new($errorCode, "MokAuth yazılamadı; MokNew isteği geri alındı.")
    }
    if (-not [YvanoFirmwareApi]::Exists("MokNew", "{$ShimGuid}") -or -not [YvanoFirmwareApi]::Exists("MokAuth", "{$ShimGuid}")) {
        [YvanoFirmwareApi]::Remove("MokAuth", "{$ShimGuid}")
        [YvanoFirmwareApi]::Remove("MokNew", "{$ShimGuid}")
        throw "MOK istek doğrulaması başarısız; istek değişkenleri geri alındı."
    }
}
finally {
    if ($ptr1 -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr1) }
    if ($ptr2 -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr2) }
    $plain1 = $null
    $plain2 = $null
    $passwordBytes = $null
    $authInput = $null
    $mokAuth = $null
    $mokNew = $null
}

Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
Write-Host ""
Write-Host "YVANO SECURE BOOT USB HAZIR." -ForegroundColor Green
Write-Host "MOK kayıt isteği UEFI NVRAM'e yazıldı. İlk USB açılışında MokManager gelmeli."
Write-Host "Sertifika parmak izi: $($certificate.Thumbprint)"
Write-Host "Özel anahtar yedeğini kimseyle paylaşma: $privateKeyBackupPath"
Write-Host "Secure Boot hâlâ açık; Windows Boot Manager ve dahili disk değiştirilmedi."
)]
    [string]$DriveLetter = "D",

    [switch]$PreflightOnly
)

$ErrorActionPreference = "Stop"
$Repo = "selimstone/yvano-os"
$Artifact = "yvano-os-0.3.0-secure-boot-template"
$DriveLetter = $DriveLetter.ToUpperInvariant()
$Stage = Join-Path $env:TEMP "yvano-secure-boot-$RunId"
$KeyDirectory = Join-Path $env:USERPROFILE "YVANO-SecureBoot"
$CertificateSubject = "CN=YVANO OS Secure Boot MVP 0.3.0"
$ShimGuid = "605dab50-e046-4300-abb6-3dd810dd8b23"
$EfiCertX509Guid = "a5c059a1-94e4-4aa7-87b5-ab155c2bf072"
$VariableAttributes = [uint32]7

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    throw "GitHub CLI bulunamadı. Önce winget install --id GitHub.cli -e komutuyla kur."
}
gh auth status
if ($LASTEXITCODE -ne 0) { throw "GitHub CLI oturumu yok. Önce gh auth login çalıştır." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB" -or $Disk.Size -lt 12GB -or $Disk.Size -gt 18GB -or $Disk.IsBoot -or $Disk.IsSystem) {
    throw "$($DriveLetter): beklenen 16 GB USB olarak doğrulanamadı. Hiçbir değişiklik yapılmadı."
}
Write-Host "USB doğrulandı: Disk $($Disk.Number), $([math]::Round($Disk.Size / 1GB, 1)) GB" -ForegroundColor Green

if (-not (Confirm-SecureBootUEFI)) { throw "Secure Boot etkin değil veya doğrulanamadı. Bu akış durduruldu." }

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
        if ($typeGuid.ToString() -eq $EfiCertX509Guid) {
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
Write-Host "Firmware trust database certificates:" -ForegroundColor Cyan
$dbSubjects | Where-Object { $_ -match "Microsoft.*UEFI CA" } | ForEach-Object { Write-Host "  $_" }

if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
New-Item -ItemType Directory -Path $Stage | Out-Null
gh run download $RunId --repo $Repo --name $Artifact --dir $Stage
if ($LASTEXITCODE -ne 0) { throw "Secure Boot şablonu indirilemedi. USB değiştirilmedi." }

$BootDirectory = Join-Path $Stage "EFI\BOOT"
$Shim = Join-Path $BootDirectory "BOOTX64.EFI"
$SecondStage = Join-Path $BootDirectory "grubx64.efi"
$Kernel = Join-Path $BootDirectory "YVANO.EFI"
$MokManager = Join-Path $BootDirectory "mmx64.efi"
foreach ($file in @($Shim, $SecondStage, $Kernel, $MokManager)) {
    if (!(Test-Path $file -PathType Leaf)) { throw "Şablonda eksik dosya: $file. USB değiştirilmedi." }
}

$shimSignature = Get-AuthenticodeSignature -FilePath $Shim
if ($null -eq $shimSignature.SignerCertificate) { throw "Microsoft imzalı shim doğrulanamadı. USB değiştirilmedi." }
$shimIssuer = $shimSignature.SignerCertificate.Issuer
if ($shimIssuer -match "Microsoft Corporation UEFI CA 2011") {
    $requiredCa = "Microsoft Corporation UEFI CA 2011"
} elseif ($shimIssuer -match "Microsoft UEFI CA 2023") {
    $requiredCa = "Microsoft UEFI CA 2023"
} else {
    throw "Beklenmeyen shim imza sağlayıcısı: $shimIssuer"
}
if (-not ($dbSubjects | Where-Object { $_ -match [regex]::Escape($requiredCa) })) {
    throw "Bu bilgisayarın UEFI db veritabanında $requiredCa bulunamadı. Firmware ayarlarına dokunmadan duruldu."
}
Write-Host "Microsoft shim imzası firmware db ile eşleşiyor: $requiredCa" -ForegroundColor Green

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class YvanoFirmwareApi
{
    private const UInt32 TOKEN_QUERY = 0x0008;
    private const UInt32 TOKEN_ADJUST_PRIVILEGES = 0x0020;
    private const UInt32 SE_PRIVILEGE_ENABLED = 0x00000002;

    [StructLayout(LayoutKind.Sequential)]
    private struct LUID { public UInt32 LowPart; public Int32 HighPart; }

    [StructLayout(LayoutKind.Sequential)]
    private struct LUID_AND_ATTRIBUTES { public LUID Luid; public UInt32 Attributes; }

    [StructLayout(LayoutKind.Sequential)]
    private struct TOKEN_PRIVILEGES { public UInt32 PrivilegeCount; public LUID_AND_ATTRIBUTES Privileges; }

    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentProcess();

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CloseHandle(IntPtr handle);

    [DllImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool OpenProcessToken(IntPtr process, UInt32 access, out IntPtr token);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool LookupPrivilegeValue(string systemName, string name, out LUID luid);

    [DllImport("advapi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool AdjustTokenPrivileges(IntPtr token, bool disableAll, ref TOKEN_PRIVILEGES newState, UInt32 bufferLength, IntPtr previousState, IntPtr returnLength);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "SetFirmwareEnvironmentVariableExW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool SetVariable(string name, string guid, byte[] data, UInt32 size, UInt32 attributes);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "SetFirmwareEnvironmentVariableExW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool DeleteVariable(string name, string guid, IntPtr data, UInt32 size, UInt32 attributes);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "GetFirmwareEnvironmentVariableExW")]
    public static extern UInt32 GetVariable(string name, string guid, [Out] byte[] data, UInt32 size, out UInt32 attributes);

    public static void EnableFirmwarePrivilege()
    {
        IntPtr token;
        if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_ADJUST_PRIVILEGES, out token))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "OpenProcessToken failed");
        try {
            LUID luid;
            if (!LookupPrivilegeValue(null, "SeSystemEnvironmentPrivilege", out luid))
                throw new Win32Exception(Marshal.GetLastWin32Error(), "LookupPrivilegeValue failed");
            TOKEN_PRIVILEGES privileges = new TOKEN_PRIVILEGES();
            privileges.PrivilegeCount = 1;
            privileges.Privileges.Luid = luid;
            privileges.Privileges.Attributes = SE_PRIVILEGE_ENABLED;
            if (!AdjustTokenPrivileges(token, false, ref privileges, (UInt32)Marshal.SizeOf(typeof(TOKEN_PRIVILEGES)), IntPtr.Zero, IntPtr.Zero))
                throw new Win32Exception(Marshal.GetLastWin32Error(), "AdjustTokenPrivileges failed");
            int error = Marshal.GetLastWin32Error();
            if (error == 1300) throw new Win32Exception(error, "SeSystemEnvironmentPrivilege is not assigned");
        }
        finally { CloseHandle(token); }
    }

    public static bool Exists(string name, string guid)
    {
        byte[] buffer = new byte[4096];
        UInt32 attributes;
        UInt32 length = GetVariable(name, guid, buffer, (UInt32)buffer.Length, out attributes);
        if (length > 0) return true;
        int error = Marshal.GetLastWin32Error();
        if (error == 203) return false;
        throw new Win32Exception(error, "Unable to read firmware variable " + name);
    }

    public static void Remove(string name, string guid)
    {
        if (!DeleteVariable(name, guid, IntPtr.Zero, 0, 0))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "Unable to remove firmware variable " + name);
    }
}
'@

[YvanoFirmwareApi]::EnableFirmwarePrivilege()
if ([YvanoFirmwareApi]::Exists("MokNew", "{$ShimGuid}") -or [YvanoFirmwareApi]::Exists("MokAuth", "{$ShimGuid}")) {
    throw "Bekleyen bir MOK isteği zaten var. Üzerine yazılmadı; önce mevcut isteği tamamlayın veya iptal edin."
}

New-Item -ItemType Directory -Path $KeyDirectory -Force | Out-Null
$publicCertificatePath = Join-Path $KeyDirectory "YVANO-MOK.cer"
$privateKeyBackupPath = Join-Path $KeyDirectory "YVANO-MOK.pfx"
$certificate = Get-ChildItem Cert:\CurrentUser\My | Where-Object {
    $_.Subject -eq $CertificateSubject -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date)
} | Sort-Object NotAfter -Descending | Select-Object -First 1

if ($null -eq $certificate) {
    $certificate = New-SelfSignedCertificate -Subject $CertificateSubject -CertStoreLocation "Cert:\CurrentUser\My" -Type CodeSigningCert -KeyAlgorithm RSA -KeyLength 2048 -HashAlgorithm SHA256 -KeyUsage DigitalSignature -KeyExportPolicy Exportable -NotAfter (Get-Date).AddYears(5)
}
Export-Certificate -Cert $certificate -FilePath $publicCertificatePath -Type CERT -Force | Out-Null
if (!(Test-Path $privateKeyBackupPath)) {
    $pfxPassword = Read-Host "YVANO özel imza anahtarı yedek dosyası için parola belirle" -AsSecureString
    Export-PfxCertificate -Cert $certificate -FilePath $privateKeyBackupPath -Password $pfxPassword -Force | Out-Null
}
$certificateBytes = [System.IO.File]::ReadAllBytes($publicCertificatePath)

foreach ($file in @($SecondStage, $Kernel)) {
    $null = Set-AuthenticodeSignature -FilePath $file -Certificate $certificate -HashAlgorithm SHA256
    $verified = Get-AuthenticodeSignature -FilePath $file
    if ($null -eq $verified.SignerCertificate -or $verified.SignerCertificate.Thumbprint -ne $certificate.Thumbprint) {
        throw "EFI imzası doğrulanamadı: $file. USB henüz biçimlendirilmedi."
    }
    Write-Host "İmzalandı: $(Split-Path $file -Leaf) [$($verified.Status)]" -ForegroundColor Green
}

Write-Host ""
Write-Host "Hazırlanacak USB: $($DriveLetter): ($([math]::Round($Disk.Size / 1GB, 1)) GB)" -ForegroundColor Yellow
Write-Host "İmzalama anahtarı: $($certificate.Thumbprint)"
Write-Host "Özel anahtar yedeği: $privateKeyBackupPath"
Write-Host "Yalnızca $($DriveLetter): bölümü biçimlendirilecek."
Write-Host "Secure Boot, PK, KEK, db, dbx, Windows Boot Manager ve dahili EFI bölümü değiştirilmeyecek."
$confirmUsb = Read-Host "USB'yi hazırlamak için YVANO-USB yaz"
if ($confirmUsb -cne "YVANO-USB") { throw "İşlem iptal edildi. USB biçimlendirilmedi." }

$Partition = Get-Partition -DriveLetter $DriveLetter
$Disk = Get-Disk -Number $Partition.DiskNumber
if ([string]$Disk.BusType -ne "USB" -or $Disk.Size -lt 12GB -or $Disk.Size -gt 18GB -or $Disk.IsBoot -or $Disk.IsSystem) {
    throw "Son USB doğrulaması başarısız. Biçimlendirme yapılmadı."
}
Format-Volume -DriveLetter $DriveLetter -FileSystem FAT32 -NewFileSystemLabel "YVANO03SB" -Force -Confirm:$false | Out-Null
$usbRoot = "$($DriveLetter):\"
Copy-Item -LiteralPath (Join-Path $Stage "EFI") -Destination $usbRoot -Recurse -Force
foreach ($name in @("BOOTX64.EFI", "grubx64.efi", "YVANO.EFI", "mmx64.efi")) {
    if (!(Test-Path (Join-Path $usbRoot "EFI\BOOT\$name") -PathType Leaf)) {
        throw "USB dosya kontrolü başarısız: $name"
    }
}
Write-Host "Secure Boot USB dosyaları kopyalandı ve doğrulandı." -ForegroundColor Green

$usbPartitionAgain = Get-Partition -DriveLetter $DriveLetter
$usbDiskAgain = Get-Disk -Number $usbPartitionAgain.DiskNumber
if ($usbDiskAgain.Number -ne $Disk.Number -or [string]$usbDiskAgain.BusType -ne "USB") {
    throw "USB son kontrolünde değişiklik algılandı. MOK isteği yazılmadı."
}

$mokPassword = Read-Host "MOK Manager'da bir kez gireceğin 8-64 karakterlik parola" -AsSecureString
$mokPasswordAgain = Read-Host "MOK parolasını tekrar gir" -AsSecureString
$ptr1 = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($mokPassword)
$ptr2 = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($mokPasswordAgain)
try {
    $plain1 = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr1)
    $plain2 = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr2)
    if ($plain1.Length -lt 8 -or $plain1.Length -gt 64 -or $plain1 -cne $plain2) {
        throw "MOK parolaları eşleşmiyor veya uzunluk 8-64 aralığında değil. MOK isteği yazılmadı."
    }

    $signatureType = [Guid]::Parse($EfiCertX509Guid).ToByteArray()
    $signatureOwner = [Guid]::Parse($ShimGuid).ToByteArray()
    $listSize = [uint32](28 + 16 + $certificateBytes.Length)
    $signatureSize = [uint32](16 + $certificateBytes.Length)
    $mokNew = New-Object byte[] ([int]$listSize)
    [Array]::Copy($signatureType, 0, $mokNew, 0, 16)
    [Array]::Copy([BitConverter]::GetBytes($listSize), 0, $mokNew, 16, 4)
    [Array]::Copy([BitConverter]::GetBytes([uint32]0), 0, $mokNew, 20, 4)
    [Array]::Copy([BitConverter]::GetBytes($signatureSize), 0, $mokNew, 24, 4)
    [Array]::Copy($signatureOwner, 0, $mokNew, 28, 16)
    [Array]::Copy($certificateBytes, 0, $mokNew, 44, $certificateBytes.Length)

    $passwordBytes = [Text.Encoding]::Unicode.GetBytes($plain1)
    $authInput = New-Object byte[] ($mokNew.Length + $passwordBytes.Length)
    [Array]::Copy($mokNew, 0, $authInput, 0, $mokNew.Length)
    [Array]::Copy($passwordBytes, 0, $authInput, $mokNew.Length, $passwordBytes.Length)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $mokAuth = $sha.ComputeHash($authInput) } finally { $sha.Dispose() }

    Write-Host ""
    Write-Host "Şimdi yalnızca shim'in MOK kayıt isteği yazılacak." -ForegroundColor Yellow
    Write-Host "Secure Boot kapatılmayacak; firmware db/PK/KEK anahtarları değiştirilmeyecek."
    Write-Host "Sonraki USB açılışında MokManager, YVANO imza sertifikasını onaylamanı isteyecek."
    $confirmEnroll = Read-Host "MOK kayıt isteğini yazmak için MOK-ISTEGI yaz"
    if ($confirmEnroll -cne "MOK-ISTEGI") { throw "MOK isteği iptal edildi. USB hazır; NVRAM isteği yazılmadı." }

    if (-not [YvanoFirmwareApi]::SetVariable("MokNew", "{$ShimGuid}", $mokNew, [uint32]$mokNew.Length, $VariableAttributes)) {
        $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw [ComponentModel.Win32Exception]::new($errorCode, "MokNew yazılamadı. Firmware isteği reddetti.")
    }
    if (-not [YvanoFirmwareApi]::SetVariable("MokAuth", "{$ShimGuid}", $mokAuth, [uint32]$mokAuth.Length, $VariableAttributes)) {
        $errorCode = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        [YvanoFirmwareApi]::Remove("MokNew", "{$ShimGuid}")
        throw [ComponentModel.Win32Exception]::new($errorCode, "MokAuth yazılamadı; MokNew isteği geri alındı.")
    }
    if (-not [YvanoFirmwareApi]::Exists("MokNew", "{$ShimGuid}") -or -not [YvanoFirmwareApi]::Exists("MokAuth", "{$ShimGuid}")) {
        [YvanoFirmwareApi]::Remove("MokAuth", "{$ShimGuid}")
        [YvanoFirmwareApi]::Remove("MokNew", "{$ShimGuid}")
        throw "MOK istek doğrulaması başarısız; istek değişkenleri geri alındı."
    }
}
finally {
    if ($ptr1 -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr1) }
    if ($ptr2 -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr2) }
    $plain1 = $null
    $plain2 = $null
    $passwordBytes = $null
    $authInput = $null
    $mokAuth = $null
    $mokNew = $null
}

Remove-Item $Stage -Recurse -Force -ErrorAction SilentlyContinue
Write-Host ""
Write-Host "YVANO SECURE BOOT USB HAZIR." -ForegroundColor Green
Write-Host "MOK kayıt isteği UEFI NVRAM'e yazıldı. İlk USB açılışında MokManager gelmeli."
Write-Host "Sertifika parmak izi: $($certificate.Thumbprint)"
Write-Host "Özel anahtar yedeğini kimseyle paylaşma: $privateKeyBackupPath"
Write-Host "Secure Boot hâlâ açık; Windows Boot Manager ve dahili disk değiştirilmedi."
