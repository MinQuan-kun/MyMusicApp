param([string]$SdkRoot = (Join-Path $PSScriptRoot '..\.tools\android-sdk'))
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$SdkRoot = [IO.Path]::GetFullPath($SdkRoot)
New-Item -ItemType Directory -Force -Path $SdkRoot | Out-Null
$manager = Join-Path $SdkRoot 'cmdline-tools\latest\bin\sdkmanager.bat'
if (-not (Test-Path -LiteralPath $manager)) {
    Write-Host 'Downloading Android command-line tools from Google...'
    [xml]$repository = (Invoke-WebRequest -UseBasicParsing 'https://dl.google.com/android/repository/repository2-1.xml').Content
    $package = $repository.'sdk-repository'.remotePackage | Where-Object path -EQ 'cmdline-tools;latest' | Select-Object -First 1
    $archive = $package.archives.archive | Where-Object 'host-os' -EQ 'windows' | Select-Object -First 1
    $zip = Join-Path $SdkRoot 'commandline-tools.zip'
    Invoke-WebRequest -UseBasicParsing -Uri ('https://dl.google.com/android/repository/' + $archive.complete.url) -OutFile $zip
    $expected = $archive.complete.checksum.InnerText
    if (-not $expected) { $expected = [string]$archive.complete.checksum }
    if ((Get-FileHash -LiteralPath $zip -Algorithm SHA1).Hash -ine $expected.Trim()) { throw 'Android tools checksum mismatch' }
    $unpack = Join-Path $SdkRoot 'bootstrap'
    Expand-Archive -LiteralPath $zip -DestinationPath $unpack -Force
    New-Item -ItemType Directory -Force -Path (Join-Path $SdkRoot 'cmdline-tools') | Out-Null
    Move-Item -LiteralPath (Join-Path $unpack 'cmdline-tools') -Destination (Join-Path $SdkRoot 'cmdline-tools\latest')
    Remove-Item -LiteralPath $zip
}
Write-Host 'Installing Android SDK 35 and build tools 36 from Google...'
[xml]$repository = (Invoke-WebRequest -UseBasicParsing 'https://dl.google.com/android/repository/repository2-1.xml').Content
foreach ($spec in @(@('platforms;android-35','platforms\android-35'),@('build-tools;36.0.0','build-tools\36.0.0'),@('platform-tools','platform-tools'))) {
    $destination = Join-Path $SdkRoot $spec[1]
    if (Test-Path -LiteralPath (Join-Path $destination 'source.properties')) { continue }
    $candidates = @($repository.'sdk-repository'.remotePackage | Where-Object path -EQ $spec[0])
    # Base SDK comes after extension SDKs in this repository; do not install ext15 as android-35.
    $package = if ($spec[0] -eq 'platforms;android-35') { $candidates | Select-Object -Last 1 } else { $candidates | Select-Object -First 1 }
    $archive = $package.archives.archive | Where-Object { $_.'host-os' -eq 'windows' -or -not $_.'host-os' } | Select-Object -First 1
    if (-not $archive) { throw "SDK package not found: $($spec[0])" }
    $zip = Join-Path $SdkRoot (($spec[0] -replace ';','-') + '.zip')
    Invoke-WebRequest -UseBasicParsing -Uri ('https://dl.google.com/android/repository/' + $archive.complete.url) -OutFile $zip
    $expected = $archive.complete.checksum.InnerText
    if (-not $expected) { $expected = [string]$archive.complete.checksum }
    if ((Get-FileHash -LiteralPath $zip -Algorithm SHA1).Hash -ine $expected.Trim()) { throw "SDK checksum mismatch: $($spec[0])" }
    $staging = Join-Path $SdkRoot ([Guid]::NewGuid().ToString())
    Expand-Archive -LiteralPath $zip -DestinationPath $staging
    $source = (Get-ChildItem -LiteralPath $staging -Directory | Select-Object -First 1).FullName
    foreach ($checked in @($source,$destination)) {
        if (-not [IO.Path]::GetFullPath($checked).StartsWith($SdkRoot + '\',[StringComparison]::OrdinalIgnoreCase)) { throw 'SDK path escaped SDK root' }
    }
    New-Item -ItemType Directory -Force -Path (Split-Path $destination) | Out-Null
    Move-Item -LiteralPath $source -Destination $destination
    Remove-Item -LiteralPath $zip
}
$nativeRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\apps\android'))
New-Item -ItemType Directory -Force -Path $nativeRoot | Out-Null
[IO.File]::WriteAllText((Join-Path $nativeRoot 'local.properties'),('sdk.dir=' + $SdkRoot.Replace('\','/').Replace(':','\:')), (New-Object Text.UTF8Encoding($false)))
Write-Host "Android SDK ready: $SdkRoot"
