param([Parameter(Mandatory=$true)][int]$AppProcessId, [string]$OutputPath)
$ErrorActionPreference = 'Stop'
$samples = @()
1..6 | ForEach-Object {
    $appProcess = Get-Process -Id $AppProcessId
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$AppProcessId"
    $samples += [PSCustomObject]@{ privateWorkingSetBytes=[long]$perf.WorkingSetPrivate; workingSetBytes=$appProcess.WorkingSet64; privateCommitBytes=$appProcess.PrivateMemorySize64 }
    Start-Sleep -Milliseconds 500
}
$result = [PSCustomObject]@{
    processId=$AppProcessId
    samples=$samples.Count
    privateWorkingSetMiB=[math]::Round(($samples.privateWorkingSetBytes | Measure-Object -Average).Average/1MB,2)
    maxPrivateWorkingSetMiB=[math]::Round(($samples.privateWorkingSetBytes | Measure-Object -Maximum).Maximum/1MB,2)
    maxWorkingSetMiB=[math]::Round(($samples.workingSetBytes | Measure-Object -Maximum).Maximum/1MB,2)
}
$json = $result | ConvertTo-Json
if ($OutputPath) { $json | Set-Content -LiteralPath $OutputPath }
$json
