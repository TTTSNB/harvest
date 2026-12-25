# The pictures of the installed program (docs/specs/W4-release.md, T9), on a hosted Windows runner that is thrown away.
# It installs the program for the runner's account, moves the clock of the machine to a fixed day for the time the program runs,
# and runs pictures.mjs, which takes the pictures. Run `docs/guide/pictures.mjs` on the folder it fills.
#
# Why the clock: the program prints the day of the machine in places no cut of a picture can leave out: the Added column of
# Documents, the last backup in the bar at the foot, the names of the files of an export. A picture of them taken today would name
# today. With the machine at a fixed day (-Day, 20 January 2026 by default) every one of them says that day, the same one the
# page's own clock is given. `-Day ''` leaves the clock alone: pictures.mjs then lists every picture that names the real day.
# The clock is put back at the end, whatever happens: real time is the time it was before plus the time the run took.
param(
  [Parameter(Mandatory)][string]$Installer,
  [Parameter(Mandatory)][string]$Family,
  [Parameter(Mandatory)][string]$Out,
  [string]$Day = '2026-01-20 10:15'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

function Assert($ok, $what) { if (-not $ok) { throw "pictures: $what" } }

# It installs, makes records and moves the clock of the machine: never on anybody's PC.
Assert ($env:GITHUB_ACTIONS -eq 'true') "this runs on GitHub's machine only, which is thrown away afterwards"
$Installer = (Resolve-Path $Installer).Path
$Family = (Resolve-Path $Family).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$program = "$env:LOCALAPPDATA\HARVEST"
$exe = "$program\harvest.exe"
Assert (-not (Test-Path "$env:LOCALAPPDATA\HARVEST Records")) 'this machine already has records: run this on one that is thrown away'
Assert (@(Get-ChildItem $Family -File).Count -gt 0) "the folder $Family holds no files"

$run = Start-Process $Installer -ArgumentList '/S' -Wait -PassThru
Assert ($run.ExitCode -eq 0) "the installer ended with $($run.ExitCode)"
Assert (Test-Path $exe) 'the program is not in the local app data folder'

# The day the run began, for the check of each picture.
$began = Get-Date
$env:PICTURES_REAL_DAY = $began.ToString('yyyy-MM-dd')
$watch = [Diagnostics.Stopwatch]::StartNew()
$stopped = @()
$moved = $false
try {
  if ($Day) {
    # A virtual machine takes its time from its host, and Windows from a time server, both within minutes.
    foreach ($name in 'w32time', 'vmictimesync') {
      $service = Get-Service $name -ErrorAction SilentlyContinue
      if ($service -and $service.Status -eq 'Running') { Stop-Service $name -Force; $stopped += $name }
    }
    Set-Date -Date ([datetime]::Parse($Day)) | Out-Null
    $moved = $true
    Write-Host "the clock of this machine is moved to $Day for the run (the real time was $($began.ToString('s')))"
  }
  node "$PSScriptRoot\pictures.mjs" $exe $Family $Out
  $code = $LASTEXITCODE
} finally {
  if ($moved) {
    Set-Date -Date ($began + $watch.Elapsed) | Out-Null
    foreach ($name in $stopped) { Start-Service $name -ErrorAction SilentlyContinue }
    try { w32tm /resync /force 2>&1 | Out-Null } catch { Write-Host 'no resync of the clock (the time was put back by hand above)' }
    Write-Host "the clock is put back: $((Get-Date).ToString('s'))"
  }
}
Stop-Process -Name harvest -Force -ErrorAction SilentlyContinue
exit $code
