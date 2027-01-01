param([switch]$SkipTests)
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$native = Join-Path $root 'apps\android'
if (-not (Test-Path -LiteralPath (Join-Path $native 'local.properties')) -and -not $env:ANDROID_HOME) {
    & (Join-Path $PSScriptRoot 'setup-android.ps1')
}
if (-not $env:MIKU_KEYSTORE) {
    $signing = Join-Path $root '.tools\signing'
    New-Item -ItemType Directory -Force -Path $signing | Out-Null
    $env:MIKU_KEYSTORE = Join-Path $signing 'miku-local-release.jks'
    $passwordFile = Join-Path $signing 'password.dpapi'
    if (-not (Test-Path -LiteralPath $passwordFile)) {
        if (Test-Path -LiteralPath $env:MIKU_KEYSTORE) { throw 'Signing password missing; restore the signing password before building.' }
        $bytes = New-Object byte[] 32
        $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
        $rng.GetBytes($bytes); $rng.Dispose()
        $password = ConvertTo-SecureString ([Convert]::ToBase64String($bytes)) -AsPlainText -Force
        $password | ConvertFrom-SecureString | Set-Content -LiteralPath $passwordFile
    }
    $secure = (Get-Content -LiteralPath $passwordFile -Raw).Trim() | ConvertTo-SecureString
    $pointer = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
    try { $env:MIKU_STORE_PASSWORD = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($pointer) }
    finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($pointer) }
    $env:MIKU_KEY_PASSWORD = $env:MIKU_STORE_PASSWORD
    $env:MIKU_KEY_ALIAS = 'miku'
    if (-not (Test-Path -LiteralPath $env:MIKU_KEYSTORE)) {
        & keytool -genkeypair -keystore $env:MIKU_KEYSTORE -storepass:env MIKU_STORE_PASSWORD -keypass:env MIKU_KEY_PASSWORD -alias miku -keyalg RSA -keysize 3072 -validity 10000 -dname 'CN=Miku Music Local, OU=Personal, O=Personal, C=VN'
        if ($LASTEXITCODE -ne 0) { throw 'Could not create local signing key' }
    }
    Write-Host 'Using the private local signing key in .tools/signing (not tracked by Git).'
}
Push-Location $native
try {
    $tasks = @(':app:assembleRelease','--console=plain','--no-daemon')
    if (-not $SkipTests) { $tasks = @(':app:testDebugUnitTest',':app:lintDebug') + $tasks }
    & .\gradlew.bat @tasks
    if ($LASTEXITCODE -ne 0) { throw 'Android build or checks failed' }
} finally { Pop-Location }
$out = Join-Path $root 'dist\android'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item -LiteralPath (Join-Path $native 'app\build\outputs\apk\release\app-release.apk') -Destination (Join-Path $out 'Miku-Music.apk') -Force
Write-Host "APK ready: $out\Miku-Music.apk"
Get-FileHash -LiteralPath (Join-Path $out 'Miku-Music.apk') -Algorithm SHA256
