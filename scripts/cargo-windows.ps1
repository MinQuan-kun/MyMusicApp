param([Parameter(ValueFromRemainingArguments=$true)][string[]]$CargoArgs = @('build','--release','--locked'))
$ErrorActionPreference = 'Stop'
# Cargo can find MSVC itself, while rc.exe still needs the SDK environment.
# A link.exe on PATH alone may also come from Git/MSYS rather than Visual Studio.
if (-not (Get-Command cl.exe -ErrorAction SilentlyContinue) -or
    -not (Get-Command link.exe -ErrorAction SilentlyContinue) -or
    -not (Get-Command rc.exe -ErrorAction SilentlyContinue)) {
    $env:VSCMD_SKIP_SENDTELEMETRY = '1'
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $vswhere)) { throw 'Install Visual Studio C++ Build Tools first.' }
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $vs) { throw 'Visual Studio C++ toolchain was not found.' }
    $devcmd = Join-Path $vs 'Common7\Tools\VsDevCmd.bat'
    $environment = & cmd.exe /d /c "call `"$devcmd`" -arch=x64 -host_arch=x64 >nul && set"
    if ($LASTEXITCODE -ne 0) { throw 'Could not initialize Visual Studio environment.' }
    foreach ($line in $environment) {
        if ($line -match '^([^=]+)=(.*)$') { [Environment]::SetEnvironmentVariable($matches[1],$matches[2],'Process') }
    }
}
$sdkRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\.tools\windows-sdk'))
if (Test-Path -LiteralPath $sdkRoot) {
    $sdkLibraries = Get-ChildItem -LiteralPath $sdkRoot -Filter kernel32.lib -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match '[\\/]x64[\\/]' } | Select-Object -First 1
    if ($sdkLibraries) {
        $um = $sdkLibraries.DirectoryName
        $ucrtLibrary = Get-ChildItem -LiteralPath $sdkRoot -Filter ucrt.lib -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match '[\\/]x64[\\/]' } | Select-Object -First 1
        $sdkIncludes = Get-ChildItem -LiteralPath (Join-Path $sdkRoot 'microsoft.windows.sdk.cpp') -Filter windows.h -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
        $env:LIB = $um + ';' + $ucrtLibrary.DirectoryName + ';' + $env:LIB
        if ($sdkIncludes) {
            $inc = $sdkIncludes.Directory.Parent.FullName
            $env:INCLUDE = (Join-Path $inc 'um') + ';' + (Join-Path $inc 'shared') + ';' + (Join-Path $inc 'ucrt') + ';' + (Join-Path $inc 'winrt') + ';' + $env:INCLUDE
        }
        $rc = Get-ChildItem -LiteralPath $sdkRoot -Filter rc.exe -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match '[\\/]x64[\\/]' } | Select-Object -First 1
        if ($rc) { $env:PATH = $rc.DirectoryName + ';' + $env:PATH }
    }
}
$nativeRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\apps\windows'))
Push-Location $nativeRoot
try { & cargo @CargoArgs; $result = $LASTEXITCODE } finally { Pop-Location }
exit $result
