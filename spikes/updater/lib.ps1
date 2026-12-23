# Shared by the trials. It installs and removes HARVEST: run on a machine that is thrown away.
$ErrorActionPreference = 'Stop'
$program = "$env:LOCALAPPDATA\HARVEST"
$exe = "$program\harvest.exe"
$recordsFolder = "$env:LOCALAPPDATA\HARVEST Records"
$records = "$recordsFolder\records.harvest"
$identifier = "$env:LOCALAPPDATA\io.github.tttsnb.harvest"
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\HARVEST'
$setups = "$env:GITHUB_WORKSPACE\setups"
$old = "$setups\HARVEST 0.0.1.exe"
$new = "$setups\HARVEST 0.0.2.exe"
$probe = "$env:GITHUB_WORKSPACE\spikes\updater\target\release\spike-updater.exe"
$shortcuts = @("$env:USERPROFILE\Desktop\HARVEST.lnk", "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\HARVEST.lnk")

function Result($id, $ok, $text) {
  $line = "RESULT ${id}: $(if ($ok) { 'PASS' } else { 'FAIL' }) - $text"
  Write-Host $line
  Write-Host "::notice title=trial $id::$line"
  if (-not $ok) { $script:failed = $true }
}
function Wait-For([scriptblock]$check, $seconds = 60) {
  $end = (Get-Date).AddSeconds($seconds)
  while (-not (& $check)) { if ((Get-Date) -gt $end) { return $false }; Start-Sleep -Milliseconds 300 }
  $true
}
function Get-Setups { @(Get-Process | Where-Object { $_.ProcessName -like 'HARVEST 0.0.*' -or $_.ProcessName -in 'uninstall', 'Un_A' }) }
function Stop-App {
  Get-Process harvest -ErrorAction SilentlyContinue | Stop-Process -Force
  Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -like '*io.github.tttsnb.harvest*' |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Start-Sleep -Seconds 1
}
function Get-Keys { @(cmdkey /list | Select-String -AllMatches 'HARVEST/data-key/[0-9a-f]{32}' | ForEach-Object { $_.Matches.Value } | Sort-Object -Unique) }
function Run-Setup($file, [string[]]$arguments = @('/S')) {
  $done = Start-Process $file -ArgumentList $arguments -PassThru -Wait
  $done.ExitCode
}
function Reset-Machine {
  Get-Setups | Stop-Process -Force
  Stop-App
  if (Test-Path "$program\uninstall.exe") { Start-Process "$program\uninstall.exe" -ArgumentList '/S' -Wait; [void](Wait-For { -not (Test-Path $program) }) }
  foreach ($path in @($program, $recordsFolder, $identifier) + $shortcuts) { if (Test-Path $path) { Remove-Item $path -Recurse -Force } }
  foreach ($key in Get-Keys) { cmdkey "/delete:$key" | Out-Null }
  if (Test-Path $uninstallKey) { Remove-Item $uninstallKey -Recurse -Force }
}
function Get-Installed {
  # While the installer writes, the file cannot be read.
  $hash = if (Test-Path $exe) { try { (Get-FileHash $exe -ErrorAction Stop).Hash } catch { 'being written' } }
  [pscustomobject]@{
    Display = (Get-ItemProperty $uninstallKey -ErrorAction SilentlyContinue).DisplayVersion
    File = if (Test-Path $exe) { (Get-Item $exe).VersionInfo.ProductVersion }
    Length = if (Test-Path $exe) { (Get-Item $exe).Length } else { -1 }
    Hash = $hash
    Uninstaller = Test-Path "$program\uninstall.exe"
  }
}
function Get-Kept {
  $shell = New-Object -ComObject WScript.Shell
  [pscustomobject]@{
    Records = if (Test-Path $records) { (Get-FileHash $records).Hash } else { 'none' }
    Keys = (Get-Keys) -join ','
    Links = ($shortcuts | ForEach-Object { if (Test-Path $_) { $shell.CreateShortcut($_).TargetPath } else { 'none' } }) -join ' | '
  }
}
function Compare-Kept($before) {
  $now = Get-Kept
  $said = @()
  $said += if ($now.Records -eq $before.Records) { 'records same' } else { 'RECORDS CHANGED' }
  $said += if ($now.Keys -eq $before.Keys -and $now.Keys) { 'credential same' } else { 'CREDENTIAL CHANGED' }
  $said += if ($now.Links -eq $before.Links) { 'shortcuts same' } else { "SHORTCUTS CHANGED: $($before.Links) -> $($now.Links)" }
  $said -join ', '
}
# Opens the installed app, reads the first heading and closes it again.
function Get-Heading {
  Stop-App
  $out = node "$env:GITHUB_WORKSPACE\spikes\updater\heading.mjs" $exe 2>&1 | Out-String
  Stop-App
  $out.Trim()
}
function New-Records {
  node "$env:GITHUB_WORKSPACE\app\smoke\walk.mjs" $exe | Out-Host
  if ($LASTEXITCODE -ne 0) { throw 'the walk that makes records failed' }
  Stop-App
}
