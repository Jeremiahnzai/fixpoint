<#
.SYNOPSIS
  Measures FixPoint cold start, idle CPU and idle RAM on this machine (§8 budgets).
.DESCRIPTION
  Launches the installed app with FIXPOINT_STARTUP_LOG set, reads the process-start → first-paint
  time the app reports, then samples CPU and memory of fixpoint.exe plus its WebView2 processes:
  first with the window visible (Overview), then minimised. Stops only the app it started.
.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts/measure.ps1 -Exe "$env:LOCALAPPDATA\FixPoint\fixpoint.exe"
#>
param(
  [Parameter(Mandatory)] [string] $Exe,
  [int] $SettleSeconds = 10,
  [int] $SampleSeconds = 60
)
$ErrorActionPreference = 'Stop'

Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Win { [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd); }
"@

function Get-AppProcesses([int] $appPid) {
  $exeName = [IO.Path]::GetFileName($Exe)
  $web = Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" |
    Where-Object { $_.CommandLine -like "*--webview-exe-name=$exeName*" }
  @(Get-Process -Id $appPid) + @($web | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue })
}

# Task Manager's "Memory" column is the private working set; PrivateMemorySize64 is the
# private commit, which also counts reserved pages that aren't resident.
function Get-PrivateWorkingSetMB([int[]] $ids) {
  # "Process V2" instances are named "<name>:<pid>" (Windows 10 1709+), so PIDs map exactly.
  $samples = (Get-Counter '\Process V2(*)\Working Set - Private' -ErrorAction SilentlyContinue).CounterSamples
  $sum = 0
  foreach ($c in $samples) { if ($c.InstanceName -match ':(\d+)$' -and $ids -contains [int]$Matches[1]) { $sum += $c.CookedValue } }
  [math]::Round($sum / 1MB, 1)
}

function Measure-Window([int] $appPid, [int] $seconds) {
  $cores = [Environment]::ProcessorCount
  $before = @{}; Get-AppProcesses $appPid | ForEach-Object { $before[$_.Id] = $_.TotalProcessorTime.TotalMilliseconds }
  $sw = [Diagnostics.Stopwatch]::StartNew()
  Start-Sleep -Seconds $seconds
  $procs = Get-AppProcesses $appPid
  $cpuMs = 0
  foreach ($p in $procs) { $start = if ($before.ContainsKey($p.Id)) { $before[$p.Id] } else { 0 }; $cpuMs += $p.TotalProcessorTime.TotalMilliseconds - $start }
  [pscustomobject]@{
    CpuPercent   = [math]::Round(100 * $cpuMs / ($sw.Elapsed.TotalMilliseconds * $cores), 2)
    WorkingSetMB = [math]::Round(($procs | Measure-Object WorkingSet64 -Sum).Sum / 1MB, 1)
    PrivateMB    = [math]::Round(($procs | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)
    PrivateWsMB  = Get-PrivateWorkingSetMB @($procs | ForEach-Object Id)
    Processes    = $procs.Count
  }
}

$log = Join-Path ([IO.Path]::GetTempPath()) "fixpoint-startup-$PID.txt"
Remove-Item $log -ErrorAction SilentlyContinue
$env:FIXPOINT_STARTUP_LOG = $log
$app = Start-Process -FilePath $Exe -PassThru
Remove-Item Env:FIXPOINT_STARTUP_LOG

$deadline = (Get-Date).AddSeconds(30)
while (-not (Test-Path $log) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 100 }
$startup = if (Test-Path $log) { [int](Get-Content $log) } else { $null }

Start-Sleep -Seconds $SettleSeconds
$visible = Measure-Window $app.Id $SampleSeconds

$app.Refresh()
[void][Win]::ShowWindow($app.MainWindowHandle, 6)   # SW_MINIMIZE
Start-Sleep -Seconds 3
$minimised = Measure-Window $app.Id $SampleSeconds

Stop-Process -Id $app.Id
Remove-Item $log -ErrorAction SilentlyContinue

[pscustomobject]@{
  StartupToFirstPaintMs = $startup
  IdleCpuVisiblePct     = $visible.CpuPercent
  IdleCpuMinimisedPct   = $minimised.CpuPercent
  IdleWorkingSetMB      = $visible.WorkingSetMB
  IdlePrivateMB         = $visible.PrivateMB
  IdlePrivateWsMB       = $visible.PrivateWsMB   # what Task Manager's Memory column shows
  ProcessesCounted      = $visible.Processes
  LogicalCores          = [Environment]::ProcessorCount
} | Format-List
