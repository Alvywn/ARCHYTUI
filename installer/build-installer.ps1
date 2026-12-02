param(
  [string]$Version = "0.4.1",
  [switch]$NoBuild
)
$ErrorActionPreference = "Stop"
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must be a stable semantic version such as 0.4.1." }

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Source = Join-Path $root "target\release"
$dist = Join-Path $root "dist"

$iscc = (Get-Command iscc.exe -ErrorAction SilentlyContinue).Source
if (-not $iscc) {
  foreach ($p in @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe")) {
    if (Test-Path $p) { $iscc = $p; break }
  }
}
if (-not $iscc) { throw "Inno Setup 6 not found. Install it from https://jrsoftware.org/isinfo.php (or: winget install JRSoftware.InnoSetup)." }

if (-not $NoBuild) {
  $sep = [char]0x1f
  $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~$sep--remap-path-prefix=$root=archyt"
  Push-Location $root
  try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
  } finally {
    Pop-Location
    Remove-Item Env:\CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
  }
}

$files = @("archyt.exe", "archyt-guard.exe")
foreach ($f in $files) {
  if (-not (Test-Path (Join-Path $Source $f))) { throw "Missing $f in $Source." }
}

$needles = @($env:USERNAME, $env:USERPROFILE, $root) | Where-Object { $_ -and $_.Length -ge 3 } | Select-Object -Unique
foreach ($f in $files) {
  $bytes = [IO.File]::ReadAllBytes((Join-Path $Source $f))
  $ascii = [Text.Encoding]::ASCII.GetString($bytes)
  $wide = [Text.Encoding]::Unicode.GetString($bytes)
  foreach ($n in $needles) {
    if ($ascii.IndexOf($n, [StringComparison]::OrdinalIgnoreCase) -ge 0 -or $wide.IndexOf($n, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
      throw "Privacy check failed: $f still contains a local path or user name. Rebuild without -NoBuild."
    }
  }
}
Write-Host "Privacy check passed: no local paths or user name inside the binaries."

New-Item -ItemType Directory -Force $dist | Out-Null
& $iscc "/DAppVersion=$Version" "/DSourceDir=$Source" (Join-Path $PSScriptRoot "ARCHYT.iss")
if ($LASTEXITCODE -ne 0) { throw "ISCC failed ($LASTEXITCODE)" }

$stage = Join-Path $dist "ARCHYT-$Version"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $stage "fonts") | Out-Null
foreach ($f in $files) { Copy-Item (Join-Path $Source $f) $stage }
Copy-Item (Join-Path $root "LICENSE.md") $stage
Copy-Item (Join-Path $root "assets\fonts\*") (Join-Path $stage "fonts")
$zip = Join-Path $dist "ARCHYT-$Version-win-x64.zip"
Remove-Item -Force $zip -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
Remove-Item -Recurse -Force $stage

$setup = Join-Path $dist "ARCHYT-Setup-$Version.exe"
$sumsPath = Join-Path $dist "SHA256SUMS.txt"
$signaturePath = Join-Path $dist "SHA256SUMS.txt.sig"
$sumLines = foreach ($artifact in @($setup, $zip)) {
  $hash = (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
  "$hash  $([IO.Path]::GetFileName($artifact))"
}
[IO.File]::WriteAllText($sumsPath, (($sumLines -join "`n") + "`n"), [Text.UTF8Encoding]::new($false))

$keyPath = $env:ARCHYT_UPDATE_SIGNING_KEY
if ([string]::IsNullOrWhiteSpace($keyPath)) {
  Remove-Item -LiteralPath $signaturePath -Force -ErrorAction SilentlyContinue
  Write-Warning "ARCHYT_UPDATE_SIGNING_KEY is unset. Update clients will refuse automatic installation until SHA256SUMS.txt.sig is signed."
} else {
  $keyPath = (Resolve-Path -LiteralPath $keyPath).Path
  if ($keyPath.StartsWith(($root.TrimEnd('\') + '\'), [StringComparison]::OrdinalIgnoreCase)) { throw "Signing keys must be stored outside the repository." }
  if ((Get-Item -LiteralPath $keyPath).Length -gt 4096) { throw "Signing key file exceeds 4 KiB." }
  $keyText = [IO.File]::ReadAllText($keyPath)
  $settings = [Xml.XmlReaderSettings]::new()
  $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
  $settings.XmlResolver = $null
  $reader = [Xml.XmlReader]::Create([IO.StringReader]::new($keyText), $settings)
  try { $keyXml = [Xml.XmlDocument]::new(); $keyXml.XmlResolver = $null; $keyXml.Load($reader) } finally { $reader.Dispose() }
  if ($keyXml.DocumentElement.Name -ne "ECDSAKeyValue" -or $keyXml.DocumentElement.Curve -ne "P-256") { throw "Signing key must be an ARCHYT P-256 XML key." }
  $parameters = [Security.Cryptography.ECParameters]::new()
  $parameters.Curve = [Security.Cryptography.ECCurve]::CreateFromFriendlyName("nistP256")
  $point = [Security.Cryptography.ECPoint]::new()
  $point.X = [Convert]::FromBase64String($keyXml.DocumentElement.X)
  $point.Y = [Convert]::FromBase64String($keyXml.DocumentElement.Y)
  $parameters.Q = $point
  $parameters.D = [Convert]::FromBase64String($keyXml.DocumentElement.D)
  if ($parameters.Q.X.Length -ne 32 -or $parameters.Q.Y.Length -ne 32 -or $parameters.D.Length -ne 32) { throw "Signing key coordinates have invalid lengths." }
  $updateSource = [IO.File]::ReadAllText((Join-Path $root "crates\platform\src\update.rs"))
  $publicX = [regex]::Match($updateSource, 'const RELEASE_KEY_X: &str = "([0-9a-f]{64})"').Groups[1].Value
  $publicY = [regex]::Match($updateSource, 'const RELEASE_KEY_Y: &str = "([0-9a-f]{64})"').Groups[1].Value
  $keyX = ([BitConverter]::ToString($parameters.Q.X) -replace "-", "").ToLowerInvariant()
  $keyY = ([BitConverter]::ToString($parameters.Q.Y) -replace "-", "").ToLowerInvariant()
  if ($keyX -ne $publicX -or $keyY -ne $publicY) { throw "Signing key does not match the public key embedded in the app." }
  $signer = [Security.Cryptography.ECDsaCng]::new()
  try {
    $signer.ImportParameters($parameters)
    $sumsBytes = [IO.File]::ReadAllBytes($sumsPath)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $digest = $sha.ComputeHash($sumsBytes) } finally { $sha.Dispose() }
    $signature = $signer.SignHash($digest)
    if ($signature.Length -ne 64) { throw "CNG returned a signature in an unexpected format." }
    $signatureHex = ([BitConverter]::ToString($signature) -replace "-", "").ToLowerInvariant() + "`n"
    [IO.File]::WriteAllText($signaturePath, $signatureHex, [Text.Encoding]::ASCII)
  } finally { $signer.Dispose() }
  Write-Host "Created signed release manifest: dist\SHA256SUMS.txt.sig"
}

Write-Host "Done: dist\ARCHYT-Setup-$Version.exe, dist\ARCHYT-$Version-win-x64.zip, and SHA256SUMS.txt"
