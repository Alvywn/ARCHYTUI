param(
  [string]$Path = (Join-Path $env:LOCALAPPDATA "ARCHYT\release-signing\private-key.xml")
)
$ErrorActionPreference = "Stop"

$fullPath = [IO.Path]::GetFullPath($Path)
$directory = [IO.Path]::GetDirectoryName($fullPath)
$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$localAppData = (Resolve-Path -LiteralPath $env:LOCALAPPDATA).Path
$privateKeyDirectory = [IO.Path]::GetFullPath((Join-Path $localAppData "ARCHYT\release-signing"))
if (-not ([IO.Path]::GetFullPath($directory)).Equals($privateKeyDirectory, [StringComparison]::OrdinalIgnoreCase)) {
  throw "Signing keys must be stored in %LOCALAPPDATA%\ARCHYT\release-signing."
}
New-Item -ItemType Directory -Force -Path $directory | Out-Null
$canonicalDirectory = (Resolve-Path -LiteralPath $directory).Path
if (-not $canonicalDirectory.Equals($privateKeyDirectory, [StringComparison]::OrdinalIgnoreCase)) {
  throw "Signing key directory resolves outside %LOCALAPPDATA%\ARCHYT\release-signing."
}
$candidate = [IO.Path]::GetFullPath((Join-Path $canonicalDirectory ([IO.Path]::GetFileName($fullPath))))
if ($candidate.StartsWith(($repoRoot.TrimEnd('\') + '\'), [StringComparison]::OrdinalIgnoreCase)) {
  throw "Signing keys must be stored outside the repository."
}
if (Test-Path -LiteralPath $fullPath) { throw "Key file already exists; refusing to overwrite it." }

$ecdsa = [Security.Cryptography.ECDsaCng]::new(256)
try {
  $parameters = $ecdsa.ExportParameters($true)
  $xml = "<ECDSAKeyValue><Curve>P-256</Curve><X>$([Convert]::ToBase64String($parameters.Q.X))</X><Y>$([Convert]::ToBase64String($parameters.Q.Y))</Y><D>$([Convert]::ToBase64String($parameters.D))</D></ECDSAKeyValue>"
  $bytes = [Text.Encoding]::UTF8.GetBytes($xml)
  $stream = [IO.File]::Open($fullPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
  try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) } finally { $stream.Dispose() }
  Write-Host "Private key created outside the repository. Keep it backed up securely; it was not printed."
  Write-Host "Embed these public coordinates in crates/platform/src/update.rs:"
  $xHex = ([BitConverter]::ToString($parameters.Q.X) -replace "-", "").ToLowerInvariant()
  $yHex = ([BitConverter]::ToString($parameters.Q.Y) -replace "-", "").ToLowerInvariant()
  Write-Host "X=$xHex"
  Write-Host "Y=$yHex"
} finally {
  $ecdsa.Dispose()
}
