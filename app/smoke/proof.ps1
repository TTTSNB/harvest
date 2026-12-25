# What the installed program holds (docs/specs/W1-updater.md section 12): no text of a test build,
# both public keys and the address of the releases; and (docs/specs/W3-help.md section 2) the one address of
# the help mailbox, from HARVEST_HELP_ADDRESS, and no other that the privacy guard's pattern finds.
# -AllowNoKeys is the switch of a build that is no release: it also lets the help address be missing.
# It installs and removes HARVEST.
param([Parameter(Mandatory)][string]$Installer, [switch]$AllowNoKeys)
$ErrorActionPreference = 'Stop'

$program = "$env:LOCALAPPDATA\HARVEST"
$done = Start-Process (Resolve-Path $Installer) -ArgumentList '/S' -Wait -PassThru
if ($done.ExitCode -ne 0) { throw "proof: the installer ended with $($done.ExitCode)" }
$wrong = @()
try {
  $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes("$program\harvest.exe"))
  function Holds($part) { $text.Contains($part, [StringComparison]::Ordinal) }
  if (Holds 'harvest-test-updates-build') { $wrong += 'this is a test build' }
  else {
    if (-not (Holds 'https://github.com/TTTSNB/harvest')) { $wrong += 'the address of the releases is not there' }
    foreach ($name in 'main', 'spare') {
      $key = "$(Get-Content -Raw "$PSScriptRoot\..\..\crates\update\keys\$name.pub")".Trim()
      if (-not $key) {
        if (-not $AllowNoKeys) { $wrong += "keys/$name.pub is empty" }
        else { Write-Host "skipped: keys/$name.pub is empty" }
      } elseif (-not (Holds $key)) { $wrong += "the $name key is not in the program" }
    }
    $address = $env:HARVEST_HELP_ADDRESS
    if (-not $address) {
      if (-not $AllowNoKeys) { $wrong += 'HARVEST_HELP_ADDRESS is not set' }
      else { Write-Host 'skipped: no help address' }
    } else {
      if (-not (Holds $address)) { $wrong += 'the help address is not in the program' }
      # Where it stands alone, as in tools/release.py; inside a longer address it is not it.
      $alone = '(?<![A-Za-z0-9._+@/-])' + [regex]::Escape($address) + '(?![A-Za-z0-9-]|\.[A-Za-z0-9])'
      $rest = [regex]::Replace($text, $alone, "`0")
      $email = '(?i)(?<![\w.@/+-])(?!noreply@)[a-z0-9][\w.+-]*@(?!users\.noreply\.github\.com|example\.(?:com|org))(?:[a-z0-9-]+\.)+(?:com|org|net|edu|gov|io|cloud)\b'
      $others = @([regex]::Matches($rest, $email) | ForEach-Object Value | Sort-Object -Unique)
      if ($others) { $wrong += "another address is in the program: $($others -join ', ')" }
    }
  }
} finally {
  Start-Process "$program\uninstall.exe" -ArgumentList '/S' -Wait
  $end = (Get-Date).AddSeconds(60)
  while ((Test-Path $program) -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 500 }
}
if ($wrong) {
  $wrong | ForEach-Object { Write-Host "proof: $_" }
  exit 1
}
Write-Host 'ok  proof: a release build'
