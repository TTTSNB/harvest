# The update smoke test on a hosted Windows runner: installs test build 0.0.1 and runs E1 to E4.
# It installs and removes HARVEST: run it on a machine that is thrown away.
# -Installers: a folder with 0.0.1.exe, 0.0.2.exe and 0.0.3.exe. -Key: the job's own secret key.
param([Parameter(Mandatory)][string]$Installers, [Parameter(Mandatory)][string]$Key)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$work = Join-Path $env:RUNNER_TEMP 'harvest-update'
New-Item -ItemType Directory -Force $work | Out-Null
$done = Start-Process (Resolve-Path "$Installers\0.0.1.exe") -ArgumentList '/S' -Wait -PassThru
if ($done.ExitCode -ne 0) { throw "update smoke: the installer ended with $($done.ExitCode)" }
try {
  node "$PSScriptRoot\update.mjs" $Installers $Key $work
} finally {
  $uninstall = "$env:LOCALAPPDATA\HARVEST\uninstall.exe"
  if (Test-Path $uninstall) { Start-Process $uninstall -ArgumentList '/S' -Wait }
}
