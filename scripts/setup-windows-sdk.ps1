$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\.tools\windows-sdk'))
New-Item -ItemType Directory -Force -Path $root | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
$version = '10.0.26100.9457'
foreach ($id in @('microsoft.windows.sdk.cpp','microsoft.windows.sdk.cpp.x64')) {
    $target = Join-Path $root $id
    if (Test-Path -LiteralPath (Join-Path $target '.complete')) { continue }
    $url = "https://api.nuget.org/v3-flatcontainer/$id/$version/$id.$version.nupkg"
    $zip = Join-Path $root "$id.zip"
    Write-Host "Downloading $id from Microsoft NuGet..."
    if (-not (Test-Path -LiteralPath $zip)) { Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip }
    $registration = Invoke-RestMethod "https://api.nuget.org/v3/registration5-gz-semver2/$id/$version.json"
    $catalog = Invoke-RestMethod $registration.catalogEntry
    $expected = $catalog.packageHash
    if ($catalog.packageHashAlgorithm -ne 'SHA512' -or -not $expected) { throw 'NuGet package hash missing' }
    $actual = [Convert]::ToBase64String([Security.Cryptography.SHA512]::Create().ComputeHash([IO.File]::ReadAllBytes($zip)))
    if ($actual -cne $expected) { throw "Checksum mismatch: $id" }
    [IO.Compression.ZipFile]::ExtractToDirectory($zip,$target)
    Set-Content -LiteralPath (Join-Path $target '.complete') -Value $version
    Remove-Item -LiteralPath $zip
}
Write-Host "Local Windows SDK installed: $root"
