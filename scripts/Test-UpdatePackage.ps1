[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version,
    [Parameter(Mandatory = $false)]
    [string]$PackageDirectory = "dist"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Directory = if ([IO.Path]::IsPathRooted($PackageDirectory)) { $PackageDirectory } else { Join-Path $Root $PackageDirectory }
$Tag = "v$Version"
$PackageName = "yvano-os-$Tag-uefi-update.zip"
$PackagePath = Join-Path $Directory $PackageName
$ManifestPath = Join-Path $Directory "manifest.json"

foreach ($path in @($PackagePath, $ManifestPath)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Expected package artifact missing: $path" }
}

$manifest = Get-Content -LiteralPath $ManifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ($manifest.version -ne $Version -or $manifest.release_tag -ne $Tag) { throw "Manifest version mismatch." }
if ($manifest.critical -isnot [bool]) { throw "Manifest critical flag must be a boolean." }
if ($manifest.compatibility.minimum_supported_version -ne $manifest.minimum_supported_version -or
    $manifest.compatibility.architecture -ne "x86_64" -or
    $manifest.compatibility.firmware -ne "UEFI" -or
    $manifest.compatibility.boot_protocol_version -ne $manifest.boot_protocol_version) {
    throw "Manifest compatibility metadata mismatch."
}
foreach ($category in @("features", "fixes", "security")) {
    if (@($manifest.changelog.$category | Where-Object { $_ -isnot [string] -or [string]::IsNullOrWhiteSpace($_) }).Count -gt 0) {
        throw "Manifest changelog category contains an invalid entry: $category"
    }
}
if ($manifest.repository -ne "selimstone/yvano-os" -or $manifest.architecture -ne "x86_64" -or $manifest.firmware -ne "UEFI") {
    throw "Manifest product/repository/platform mismatch."
}
if ([string]$manifest.package.sha256 -ne (Get-FileHash -LiteralPath $PackagePath -Algorithm SHA256).Hash.ToLowerInvariant()) {
    throw "Package SHA-256 mismatch."
}
if ([int64]$manifest.package.size_bytes -ne (Get-Item -LiteralPath $PackagePath).Length) { throw "Package size mismatch." }

Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($PackagePath)
try {
    $expected = @("payload/yvano-bootloader.efi", "payload/yvano-kernel.efi", "payload/YVANO.VERSION")
    $actual = @($archive.Entries | Where-Object { -not $_.FullName.EndsWith("/") } | ForEach-Object { $_.FullName })
    if ($actual.Count -ne $expected.Count) { throw "Unexpected package entry count." }
    foreach ($entry in $expected) {
        if ($actual -notcontains $entry) { throw "Missing package entry: $entry" }
        $metadata = @($manifest.payload | Where-Object { $_.path -eq $entry })
        if ($metadata.Count -ne 1) { throw "Manifest does not contain exactly one entry for $entry" }
        $zipEntry = $archive.GetEntry($entry)
        if ($null -eq $zipEntry -or $zipEntry.Length -ne [int64]$metadata[0].size_bytes) { throw "Entry size mismatch: $entry" }
        $stream = $zipEntry.Open()
        $hash = [System.Security.Cryptography.SHA256]::Create()
        try {
            $computed = [BitConverter]::ToString($hash.ComputeHash($stream)).Replace("-", "").ToLowerInvariant()
        }
        finally {
            $stream.Dispose()
            $hash.Dispose()
        }
        if ($computed -ne [string]$metadata[0].sha256) { throw "Entry hash mismatch: $entry" }
    }
}
finally { $archive.Dispose() }

$versionEntry = @($manifest.payload | Where-Object { $_.path -eq "payload/YVANO.VERSION" })[0]
if ([string]$versionEntry.sha256 -notmatch '^[a-f0-9]{64}$') { throw "Version marker hash is malformed." }
if ($manifest.security.provenance -ne "github-artifact-attestation" -or
    $manifest.security.attestation_required -ne $true -or
    $manifest.security.attestation_workflow -ne ".github/workflows/release.yml") {
    throw "Manifest provenance policy is malformed."
}

Write-Host "Update package validation: PASS" -ForegroundColor Green
Write-Host "Version: $Version"
Write-Host "Package size: $($manifest.package.size_bytes) bytes"
Write-Host "ZIP, manifest and all payload hashes match."
