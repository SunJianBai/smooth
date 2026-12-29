# Run with PowerShell 7 after cargo build --release.
param([string]$Destination = (Join-Path $PSScriptRoot '..\out'),
      [ValidateSet('x64','arm64')][string]$Architecture = 'x64')
$ErrorActionPreference = 'Stop'
$binary = Join-Path $PSScriptRoot '..\target\release\smooth.exe'
$Destination = (New-Item -ItemType Directory -Path $Destination -Force).FullName
$file = if ($Architecture -eq 'arm64') { 'Smooth-U-arm64.exe' } else { 'Smooth-U.exe' }
$asset = Join-Path $Destination $file
$archive = Join-Path $Destination "Smooth-U-$Architecture.zip"
Copy-Item -LiteralPath $binary -Destination $asset -Force
$zip = [IO.Compression.ZipFile]::Open($archive, [IO.Compression.ZipArchiveMode]::Create)
try {
    $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $asset, 'Smooth U/Smooth U.exe', [IO.Compression.CompressionLevel]::Optimal)
} finally {
    $zip.Dispose()
}
Get-FileHash -LiteralPath $asset,$archive -Algorithm SHA256
