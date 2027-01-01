$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$exe = Join-Path $root 'dist\windows\Miku-Music.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw 'Build Windows release first.' }
$sandbox = Join-Path $root '.tools\ui-smoke'
New-Item -ItemType Directory -Force -Path $sandbox | Out-Null
$fixture = Join-Path $sandbox 'Silence - kiem thu.wav'
$stream = [IO.File]::Create($fixture)
$writer = New-Object IO.BinaryWriter($stream)
try {
    $dataLength = 8000 * 2 * 60
    $writer.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $writer.Write([int]($dataLength + 36))
    $writer.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $writer.Write([int]16)
    $writer.Write([int16]1); $writer.Write([int16]1); $writer.Write([int]8000); $writer.Write([int]16000)
    $writer.Write([int16]2); $writer.Write([int16]16); $writer.Write([Text.Encoding]::ASCII.GetBytes('data')); $writer.Write([int]$dataLength)
    $zeroes = New-Object byte[] 16000
    1..60 | ForEach-Object { $writer.Write($zeroes) }
} finally { $writer.Dispose(); $stream.Dispose() }
$old = $env:MIKU_DATA_DIR
try {
    $env:MIKU_DATA_DIR = Join-Path $sandbox 'library'
    # This is the interactive app under test, with its own isolated library.
    $appProcess = Start-Process -FilePath $exe -WindowStyle Normal -PassThru
    @{ processId=$appProcess.Id; dataDir=$env:MIKU_DATA_DIR; fixture=$fixture } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $sandbox 'process.json')
    Write-Host "Isolated UI test process: $($appProcess.Id)"
    Write-Host "Silent fixture: $fixture"
} finally { $env:MIKU_DATA_DIR = $old }
