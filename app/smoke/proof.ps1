# What the installed program holds (docs/specs/W1-updater.md section 12): no text of a test build,
# both public keys and the address of the releases. It installs and removes HARVEST.
param([Parameter(Mandatory)][string]$Installer, [switch]$AllowNoKeys)
$ErrorActionPreference = 'Stop'

$program = "$env:LOCALAPPDATA\HARVEST"
$done = Start-Process (Resolve-Path $Installer) -ArgumentList '/S' -Wait -PassThru
if ($done.ExitCode -ne 0) { throw "proof: the installer ended with $($done.ExitCode)" }
try {
  $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes("$program\harvest.exe"))
  function Holds($part) { $text.Contains($part, [StringComparison]::Ordinal) }
  if (Holds 'harvest-test-updates-build') { throw 'proof: this is a test build' }
  if (-not (Holds 'https://github.com/TTTSNB/harvest')) { throw 'proof: the address of the releases is not there' }
  foreach ($name in 'main', 'spare') {
    $key = "$(Get-Content -Raw "$PSScriptRoot\..\..\crates\update\keys\$name.pub")".Trim()
    if (-not $key) {
      if (-not $AllowNoKeys) { throw "proof: keys/$name.pub is empty" }
      Write-Host "skipped: keys/$name.pub is empty"
    } elseif (-not (Holds $key)) { throw "proof: the $name key is not in the program" }
  }
  Write-Host 'ok  proof: a release build'
} finally {
  Start-Process "$program\uninstall.exe" -ArgumentList '/S' -Wait
  $end = (Get-Date).AddSeconds(60)
  while ((Test-Path $program) -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 500 }
}
