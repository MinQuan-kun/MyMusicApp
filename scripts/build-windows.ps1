param([switch]$SkipTests)
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$cargoScript = Join-Path $PSScriptRoot 'cargo-windows.ps1'
if (-not $SkipTests) {
    & powershell -NoProfile -ExecutionPolicy Bypass -File $cargoScript test --locked
    if ($LASTEXITCODE -ne 0) { throw 'Windows tests failed' }
}
& powershell -NoProfile -ExecutionPolicy Bypass -File $cargoScript build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'Windows build failed' }
$out = Join-Path $root 'dist\windows'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'apps\windows\target\release\miku-music.exe') -Destination (Join-Path $out 'Miku-Music.exe') -Force
Copy-Item -LiteralPath (Join-Path $root 'docs\USER_GUIDE.vi.md') -Destination (Join-Path $out 'HUONG-DAN.md') -Force
Copy-Item -LiteralPath (Join-Path $root 'docs\THIRD_PARTY.md') -Destination $out -Force
Copy-Item -LiteralPath (Join-Path $root 'apps\windows\tools-manifest.json') -Destination $out -Force
Compress-Archive -Path (Join-Path $out '*') -DestinationPath (Join-Path $root 'dist\Miku-Music-Windows-x64.zip') -Force
Get-FileHash -LiteralPath (Join-Path $out 'Miku-Music.exe') -Algorithm SHA256
