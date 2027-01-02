[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version,
    [Parameter(Mandatory = $false)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$MinimumSupportedVersion = "0.3.0",
    [Parameter(Mandatory = $false)]
    [string]$OutputDirectory = "dist",
    [Parameter(Mandatory = $false)]
    [bool]$Critical = $false,
    [Parameter(Mandatory = $false)]
    [string[]]$Features = @(
        "Windows host USB updater validates signed release provenance before writing EFI files.",
        "USB update backups include a hash manifest and a manual verified recovery command."
    ),
    [Parameter(Mandatory = $false)]
    [string[]]$Fixes = @(
        "Update staging checks payload hashes and available USB space.",
        "Failed file replacement attempts restore previously verified EFI backups."
    ),
    [Parameter(Mandatory = $false)]
    [string[]]$SecurityNotes = @(
        "GitHub artifact attestations and SHA-256 payload checks are required.",
        "Secure Boot media preserves shim and MokManager and re-signs YVANO EFI images with the enrolled MOK key."
    )
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$CargoManifest = Get-Content -LiteralPath (Join-Path $Root "Cargo.toml") -Raw -Encoding UTF8
$WorkspaceSection = [regex]::Match($CargoManifest, '(?ms)^\[workspace\.package\]\s*(?<body>.*?)(?=^\[|\z)')
if (-not $WorkspaceSection.Success) { throw "Cargo.toml içinde [workspace.package] bölümü bulunamadı." }
$VersionMatch = [regex]::Match($WorkspaceSection.Groups["body"].Value, '(?m)^\s*version\s*=\s*"([^"]+)"\s*$')
if (-not $VersionMatch.Success) { throw "[workspace.package] version alanı bulunamadı." }
$WorkspaceVersion = $VersionMatch.Groups[1].Value

if ($WorkspaceVersion -ne $Version) {
    throw "Sürüm uyuşmazlığı: Cargo.toml=$WorkspaceVersion, istenen paket=$Version."
}
if ([version]$MinimumSupportedVersion -gt [version]$Version) {
    throw "MinimumSupportedVersion hedef sürümden büyük olamaz."
}

$Bootloader = Join-Path $Root "target\x86_64-unknown-uefi\release\yvano-bootloader.efi"
$Kernel = Join-Path $Root "target\x86_64-unknown-uefi\release\yvano-kernel.efi"
foreach ($Path in @($Bootloader, $Kernel)) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "Gerekli UEFI çıktısı bulunamadı: $Path. Önce scripts/build.ps1 çalıştır."
    }
    if ((Get-Item -LiteralPath $Path).Length -le 0) { throw "UEFI çıktısı boş: $Path" }
}

$OutputPath = if ([IO.Path]::IsPathRooted($OutputDirectory)) { $OutputDirectory } else { Join-Path $Root $OutputDirectory }
New-Item -ItemType Directory -Path $OutputPath -Force | Out-Null

$Tag = "v$Version"
$PackageName = "yvano-os-$Tag-uefi-update.zip"
$PackagePath = Join-Path $OutputPath $PackageName
$ManifestPath = Join-Path $OutputPath "manifest.json"
$Stage = Join-Path $env:TEMP ("yvano-update-package-" + [Guid]::NewGuid().ToString("N"))
$PayloadDirectory = Join-Path $Stage "payload"

try {
    New-Item -ItemType Directory -Path $PayloadDirectory -Force | Out-Null
    Copy-Item -LiteralPath $Bootloader -Destination (Join-Path $PayloadDirectory "yvano-bootloader.efi")
    Copy-Item -LiteralPath $Kernel -Destination (Join-Path $PayloadDirectory "yvano-kernel.efi")
    [IO.File]::WriteAllText((Join-Path $PayloadDirectory "YVANO.VERSION"), ($Version + [Environment]::NewLine), [Text.UTF8Encoding]::new($false))

    if (Test-Path -LiteralPath $PackagePath) { Remove-Item -LiteralPath $PackagePath -Force }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($Stage, $PackagePath, [IO.Compression.CompressionLevel]::Optimal, $false)

    $PayloadFiles = @("payload/yvano-bootloader.efi", "payload/yvano-kernel.efi", "payload/YVANO.VERSION")
    $PayloadMetadata = foreach ($RelativePath in $PayloadFiles) {
        $LocalPath = Join-Path $Stage ($RelativePath -replace '/', [IO.Path]::DirectorySeparatorChar)
        $Item = Get-Item -LiteralPath $LocalPath
        [ordered]@{
            path       = $RelativePath
            size_bytes = [int64]$Item.Length
            sha256     = (Get-FileHash -LiteralPath $LocalPath -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }

    $PackageItem = Get-Item -LiteralPath $PackagePath
    $PackageHash = (Get-FileHash -LiteralPath $PackagePath -Algorithm SHA256).Hash.ToLowerInvariant()
    $ReleaseUrl = "https://github.com/selimstone/yvano-os/releases/tag/$Tag"
    $PackageUrl = "https://github.com/selimstone/yvano-os/releases/download/$Tag/$PackageName"

    $Manifest = [ordered]@{
        schema_version            = 1
        product                   = "YVANO OS"
        repository                = "selimstone/yvano-os"
        version                   = $Version
        release_tag               = $Tag
        channel                   = "stable"
        generated_at_utc          = (Get-Date).ToUniversalTime().ToString("o")
        architecture              = "x86_64"
        firmware                  = "UEFI"
        boot_protocol_version     = 1
        minimum_supported_version = $MinimumSupportedVersion
        critical                  = [bool]$Critical
        compatibility             = [ordered]@{
            minimum_supported_version = $MinimumSupportedVersion
            architecture              = "x86_64"
            firmware                  = "UEFI"
            boot_protocol_version     = 1
            update_target             = "UEFI removable USB"
        }
        changelog                 = [ordered]@{
            features = @($Features)
            fixes    = @($Fixes)
            security = @($SecurityNotes)
        }
        release_url               = $ReleaseUrl
        release_notes_url         = $ReleaseUrl
        package                   = [ordered]@{
            file         = $PackageName
            download_url = $PackageUrl
            size_bytes   = [int64]$PackageItem.Length
            sha256       = $PackageHash
        }
        payload                   = @($PayloadMetadata)
        security                  = [ordered]@{
            provenance           = "github-artifact-attestation"
            attestation_required = $true
            attestation_workflow = ".github/workflows/release.yml"
            secure_boot_signing  = "target-usb-mok-private-key-required"
        }
    }

    $Json = $Manifest | ConvertTo-Json -Depth 10
    [IO.File]::WriteAllText($ManifestPath, $Json + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
    $RoundTrip = Get-Content -LiteralPath $ManifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($RoundTrip.version -ne $Version -or $RoundTrip.package.sha256 -ne $PackageHash -or
        $RoundTrip.critical -isnot [bool] -or
        $RoundTrip.compatibility.minimum_supported_version -ne $MinimumSupportedVersion -or
        @($RoundTrip.changelog.features).Count -eq 0) {
        throw "Oluşturulan manifest doğrulaması başarısız."
    }

    Write-Host "YVANO update package created." -ForegroundColor Green
    Write-Host "Version:  $Version"
    Write-Host "Package:  $PackagePath"
    Write-Host "Size:     $($PackageItem.Length) bytes"
    Write-Host "SHA-256:  $PackageHash"
    Write-Host "Manifest: $ManifestPath"
}
finally {
    if (Test-Path -LiteralPath $Stage) { Remove-Item -LiteralPath $Stage -Recurse -Force -ErrorAction SilentlyContinue }
}
