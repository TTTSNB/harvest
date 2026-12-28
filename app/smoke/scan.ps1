# Has Microsoft's own scanner look at the installer and at the program in it. A new, unsigned program can be stopped
# by a guess of that scanner (seen on 2026-12-27 on a Windows 11 PC); it is better to hear of it here than from the user.
# It proves little when it is green: the scanner on a PC also asks a service of Microsoft, and can judge otherwise.
# It asks on the day of the build: the signatures of his day are first seen when he downloads (G2 in docs/measurements/not-yet-seen.md).
param([Parameter(Mandatory)][string[]]$Path)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$tool = Get-Item "$env:ProgramData\Microsoft\Windows Defender\Platform\*\MpCmdRun.exe" -ErrorAction SilentlyContinue |
  Where-Object { $_.Directory.Name -match '^\d+(\.\d+){1,3}(-|$)' } |
  Sort-Object { [version]($_.Directory.Name -replace '-.*$') } | Select-Object -Last 1
if (-not $tool) { $tool = Get-Item "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" }

& $tool.FullName -SignatureUpdate | Out-Host
if ($LASTEXITCODE -ne 0) { Write-Host "the newest signatures could not be fetched ($LASTEXITCODE); those of this machine are used" }

# 0: nothing found. 2: found, or the scan did not work; the text says which.
function Look([string]$file) {
  $said = & $tool.FullName -Scan -ScanType 3 -File $file -DisableRemediation 2>&1 | Out-String
  [pscustomobject]@{ Code = $LASTEXITCODE; Said = $said.Trim() }
}

# The harmless test text that every scanner must find (EICAR), put together here so that no file of the repository
# holds it. A scanner that does not find it is off, and its "nothing found" is worth nothing.
$probe = Join-Path ([IO.Path]::GetTempPath()) "scan-probe-$PID.txt"
[IO.File]::WriteAllText($probe, ('X5O!P%@AP[4\PZX54(P^)7CC)7}$' + 'EICAR-STANDARD-' + 'ANTIVIRUS-TEST-FILE!$H+H*'))
try {
  $control = Look $probe
  $gone = -not (Test-Path $probe)
} finally { Remove-Item $probe -Force -ErrorAction SilentlyContinue }
if ($control.Code -ne 2 -and -not $gone) { throw "the scanner did not find the test text ($($control.Code)), so it proves nothing here: $($control.Said)" }
Write-Host "ok  the scanner finds the test text"

$bad = 0
foreach ($file in $Path) {
  $full = (Get-Item $file).FullName
  $seen = Look $full
  if ($seen.Code -eq 0) { Write-Host "ok  nothing found in $(Split-Path $full -Leaf)" }
  else { $bad++; Write-Host "FAULT  $(Split-Path $full -Leaf) ($($seen.Code)): $($seen.Said)" }
}
if ($bad) { throw "$bad file(s) would be stopped on a PC: see docs/specs/W4-release.md section 5" }
