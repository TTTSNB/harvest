# The smoke test of the built installer, on a hosted Windows runner. Any failure stops the job.
# It installs and removes HARVEST and adds a user: run it on a machine that is thrown away.
# -Cli is `harvest-cli.exe`, for E12 (the totals of the workbook).
# An ordinary Windows 11 Home PC with an Intel or AMD processor is first seen when he installs (G1 in docs/measurements/not-yet-seen.md).
param([Parameter(Mandatory)][string]$Installer, [string]$Cli)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$Installer = (Resolve-Path $Installer).Path
$program = "$env:LOCALAPPDATA\HARVEST"
$exe = "$program\harvest.exe"
$records = "$env:LOCALAPPDATA\HARVEST Records\records.harvest"
$identifier = "$env:LOCALAPPDATA\io.github.tttsnb.harvest"

function Assert($ok, $what) { if (-not $ok) { throw "smoke: $what" } }

function Wait-Until($what, [scriptblock]$check, $seconds = 90) {
  $end = (Get-Date).AddSeconds($seconds)
  while (-not (& $check)) {
    Assert ((Get-Date) -lt $end) "waited $seconds s for $what"
    Start-Sleep -Milliseconds 500
  }
}

# -Wait covers the whole process tree: an uninstaller hands over to a copy of itself.
function Run-Silent($file, [string[]]$arguments, $as) {
  $options = @{ FilePath = $file; ArgumentList = $arguments; Wait = $true; PassThru = $true }
  # A new environment: with this account's, the other user's folders would resolve into this profile.
  if ($as) { $options += @{ Credential = $as; LoadUserProfile = $true; UseNewEnvironment = $true; WorkingDirectory = $env:PUBLIC } }
  $done = Start-Process @options
  Assert ($done.ExitCode -eq 0) "$(Split-Path $file -Leaf) $arguments ended with $($done.ExitCode)"
}

function Uninstall([string[]]$arguments) {
  Run-Silent "$program\uninstall.exe" $arguments
  Wait-Until 'the program folder to go' { -not (Test-Path $program) }
}

function Get-Keys { @(cmdkey /list | Select-String -AllMatches 'HARVEST/data-key/[0-9a-f]{32}' | ForEach-Object { $_.Matches.Value } | Sort-Object -Unique) }

function Get-WebViews { @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -like '*io.github.tttsnb.harvest*') }

# What the running program connects to (docs/measurements/network.md): network.ps1 watches from here to the end,
# and is stopped by the trap below when a step fails, so that the log holds what was seen up to then.
$watchDir = Join-Path ([IO.Path]::GetTempPath()) 'harvest-smoke-network'
$watcher = $null
$port80 = $null
$port80Dir = "$watchDir\port80"
$port80Result = $null

function Start-Watcher {
  if (Test-Path $watchDir) { Remove-Item -Recurse -Force $watchDir }
  New-Item -ItemType Directory $watchDir | Out-Null
  $pwsh = (Get-Process -Id $PID).Path
  $watchArguments = @('-NoProfile', '-File', "$PSScriptRoot\network.ps1", '-Out', "`"$watchDir`"", '-Folder', "`"$program`"")
  # A build that holds the public keys has updates on, and asks GitHub for a new version. Without them it connects to nothing.
  $keys = @(Get-ChildItem "$PSScriptRoot\..\..\crates\update\keys\*.pub")
  Assert ($keys.Count -eq 2) 'the two public keys of the updater are not where the test looks for them'
  if (@($keys | Where-Object Length -gt 0).Count -gt 0) { $watchArguments += '-Updates' }
  $script:watcher = Start-Process $pwsh -ArgumentList $watchArguments -PassThru -WindowStyle Hidden -RedirectStandardOutput "$watchDir\stdout.txt" -RedirectStandardError "$watchDir\stderr.txt"
  # Without this the exit code of a process that was not waited for can come back empty.
  $null = $script:watcher.Handle
  Wait-Until 'the network watcher to take its first sample' { (Test-Path "$watchDir\ready") -or $script:watcher.HasExited } 60
  Assert (-not $script:watcher.HasExited) 'the network watcher ended at once'
}

# The web view opens a connection to ::1:80 at each start, the address of its own page. A listener of the test's own
# on 127.0.0.1 and [::1], ports 80 and 443, answers nothing: any byte on 80 is a FAULT, on 443 only a TLS handshake may come (port80.mjs says why).
function Start-Port80 {
  # GitHub's machine comes with a web server of its own (IIS) on port 80. It is stopped there, and nowhere else:
  # on a person's PC the test says who holds the port and ends.
  $web = Get-Service W3SVC -ErrorAction SilentlyContinue
  if ($env:GITHUB_ACTIONS -eq 'true' -and $web -and $web.Status -ne 'Stopped') {
    Stop-Service W3SVC -Force
    Wait-Until 'the web server of the machine to leave ports 80 and 443' { -not (Get-NetTCPConnection -State Listen -LocalPort 80,443 -ErrorAction SilentlyContinue) } 30
    Write-Host 'the web server of the machine (IIS) was stopped, to listen on port 80'
  }
  $node = (Get-Command node).Source
  $script:port80 = Start-Process $node -ArgumentList @("`"$PSScriptRoot\port80.mjs`"", "`"$port80Dir`"") -PassThru -WindowStyle Hidden -RedirectStandardOutput "$watchDir\port80-stdout.txt" -RedirectStandardError "$watchDir\port80-stderr.txt"
  $null = $script:port80.Handle
  Wait-Until 'the listener on port 80' { (Test-Path "$port80Dir\ready") -or (Test-Path "$port80Dir\failed") -or $script:port80.HasExited } 60
  if (-not (Test-Path "$port80Dir\ready")) {
    foreach ($file in @("$port80Dir\failed", "$watchDir\port80-stderr.txt")) { if (Test-Path $file) { Get-Content $file | Write-Host } }
    Assert $false 'the listener on port 80 or 443 could not start: who holds the port is above'
  }
}

# Stops the listener and prints its report. Returns what is wrong with it, or an empty string.
function Stop-Port80 {
  if ($null -eq $script:port80) { return '' }
  $done = $script:port80
  $script:port80 = $null
  New-Item -ItemType Directory -Force $port80Dir | Out-Null
  New-Item -ItemType File "$port80Dir\stop" -Force | Out-Null
  $ended = $done.WaitForExit(30000)
  if (-not $ended) { Stop-Process -Id $done.Id -Force -ErrorAction SilentlyContinue }
  foreach ($file in @("$port80Dir\port80-report.txt", "$watchDir\port80-stderr.txt")) {
    if ((Test-Path $file) -and (Get-Item $file).Length -gt 0) { Write-Host "--- $(Split-Path $file -Leaf)"; Get-Content $file | Write-Host }
  }
  if (-not $ended -or -not (Test-Path "$port80Dir\port80-result.json")) { return 'the listener on port 80 did not end cleanly' }
  $script:port80Result = Get-Content "$port80Dir\port80-result.json" -Raw | ConvertFrom-Json
  if ($done.ExitCode -ne 0) { return 'a byte came to port 80, something but a TLS handshake to port 443, or it could not be listened on (the report is above)' }
  return ''
}

# Stops the watcher and prints its report. $failing: another step failed, so a FAULT here only adds to the log.
function Stop-Watcher([bool]$failing) {
  $wrong = Stop-Port80
  if ($null -eq $script:watcher) { if ($wrong -and -not $failing) { throw "smoke: $wrong" }; return }
  $done = $script:watcher
  $script:watcher = $null
  New-Item -ItemType File "$watchDir\stop" -Force | Out-Null
  $ended = $done.WaitForExit(60000)
  if (-not $ended) { Stop-Process -Id $done.Id -Force -ErrorAction SilentlyContinue }
  foreach ($file in @('network-report.txt', 'stdout.txt', 'stderr.txt')) {
    if ((Test-Path "$watchDir\$file") -and (Get-Item "$watchDir\$file").Length -gt 0) { Write-Host "--- $file"; Get-Content "$watchDir\$file" | Write-Host }
  }
  $clean = $ended -and $done.ExitCode -eq 0 -and (Test-Path "$watchDir\network-report.txt")
  if ($wrong -and -not $failing) { throw "smoke: $wrong" }
  if (-not $clean -and -not $failing) { throw 'smoke: the network watch found a FAULT, or did not end cleanly (its report is above)' }
}

# The rule that picks the watched processes is tried first, on invented lists.
& (Get-Process -Id $PID).Path -NoProfile -File "$PSScriptRoot\network.ps1" -SelfTest
Assert ($LASTEXITCODE -eq 0) 'the self-test of network.ps1 failed (its lines are above)'
trap { Stop-Watcher $true; break }
Start-Watcher
Start-Port80

# 1. A standard user can install and remove it, and nothing asks for more rights.
$manifest = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($Installer))
$levels = @([regex]::Matches($manifest, 'requestedExecutionLevel\s+level="(\w+)"') | ForEach-Object { $_.Groups[1].Value })
Assert ($levels.Count -gt 0 -and @($levels | Where-Object { $_ -ne 'asInvoker' }).Count -eq 0) "the installer asks for: $levels"
Write-Host 'ok  1 the installer asks for asInvoker'

$name = 'harvestsmoke'
$password = ConvertTo-SecureString ([Convert]::ToBase64String([Security.Cryptography.RandomNumberGenerator]::GetBytes(18)) + 'aA1!') -AsPlainText -Force
$user = New-LocalUser -Name $name -Password $password
try {
  Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $name
  $administrators = @(Get-LocalGroupMember -SID 'S-1-5-32-544' | ForEach-Object { $_.SID.Value })
  Assert ($administrators -notcontains $user.SID.Value) 'the temporary user is an administrator'
  $as = [pscredential]::new("$env:COMPUTERNAME\$name", $password)
  $shared = "$env:PUBLIC\harvest-smoke"
  New-Item -ItemType Directory -Force $shared | Out-Null
  Copy-Item $Installer "$shared\setup.exe"
  Run-Silent "$shared\setup.exe" @('/S') $as
  $home2 = (Get-CimInstance Win32_UserProfile -Filter "SID='$($user.SID.Value)'").LocalPath
  Assert $home2 'the temporary user has no profile'
  $theirs = "$home2\AppData\Local\HARVEST"
  if (-not (Test-Path "$theirs\harvest.exe")) {
    Run-Silent "$env:SystemRoot\System32\cmd.exe" @('/c', "set > `"$shared\environment.txt`"") $as
    Get-Content "$shared\environment.txt" | Select-String '^(USERPROFILE|LOCALAPPDATA|APPDATA|TEMP)=' | Write-Host
    Get-ChildItem C:\Users -Recurse -Force -Filter harvest.exe -ErrorAction SilentlyContinue | ForEach-Object FullName | Write-Host
    Assert $false "the standard user has no program folder under $theirs"
  }
  Run-Silent "$theirs\uninstall.exe" @('/S') $as
  Wait-Until "the standard user's program folder to go" { -not (Test-Path $theirs) }
} finally {
  Remove-LocalUser -Name $name
}
Write-Host 'ok  1 a standard user installed into their own profile and uninstalled'

# 2. The runner's account installs, for itself only.
function Get-Machine {
  @(Get-ChildItem $env:ProgramFiles, ${env:ProgramFiles(x86)} -Name) +
  @(Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall' -Name)
}
Assert (-not (Test-Path $records) -and @(Get-Keys).Count -eq 0) 'this machine already has records or a key'
$before = Get-Machine
Run-Silent $Installer @('/S')
Assert ((Test-Path $exe) -and (Test-Path "$program\uninstall.exe")) 'the program files are not in the local app data folder'
$new = @(Get-Machine | Where-Object { $before -notcontains $_ })
Assert ($new.Count -eq 0) "new in Program Files or the machine's uninstall keys: $new"
Write-Host 'ok  2 installed under LOCALAPPDATA\HARVEST; nothing new in Program Files or HKLM'

# 2b. What Windows shows of it. Publisher, copyright and version are read where they are set (tauri.conf.json,
# the workspace Cargo.toml), so that a change of either is one change.
$config = (Get-Content "$PSScriptRoot\..\src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).bundle
$version = [regex]::Match((Get-Content "$PSScriptRoot\..\..\Cargo.toml" -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
Assert ($config.publisher -and $config.publisher -ne 'github' -and $version) 'tauri.conf.json names no publisher, or Cargo.toml no version'
# The entry is named by the product, not the publisher (installer.nsi of the pinned bundler, UNINSTKEY), so an
# installed copy still updates and uninstalls if the publisher changes; only the key HKCU\Software\<publisher>\HARVEST
# (the installer's language) moves and the old one stays. The test build of update.ps1 is built from this same
# file, so it follows the publisher, and update.mjs does not read it.
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\HARVEST'
$listed = Get-ItemProperty $uninstallKey
Assert ($listed.DisplayName -eq 'HARVEST') "the list of apps names it '$($listed.DisplayName)'"
Assert ($listed.DisplayVersion -eq $version) "the list of apps says version $($listed.DisplayVersion), Cargo.toml $version"
Assert ($listed.Publisher -eq $config.publisher) "the list of apps names the publisher '$($listed.Publisher)', tauri.conf.json '$($config.publisher)'"
Assert ($listed.DisplayIcon -eq "`"$exe`"") "the list of apps takes its icon from $($listed.DisplayIcon)"
Assert ($listed.UninstallString -eq "`"$program\uninstall.exe`"") "the uninstaller is $($listed.UninstallString)"
$made = (Get-Item $exe).VersionInfo
Assert ($made.CompanyName -eq $config.publisher -and $made.ProductName -eq 'HARVEST') "harvest.exe says company '$($made.CompanyName)', product '$($made.ProductName)'"
Assert ((Get-Item $Installer).VersionInfo.LegalCopyright -eq $config.copyright) 'the installer file does not carry the copyright of tauri.conf.json'
$shell = New-Object -ComObject WScript.Shell
function Get-Links($folder) {
  @(Get-ChildItem $folder -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | Where-Object { $shell.CreateShortcut($_.FullName).TargetPath -eq $exe } | ForEach-Object FullName)
}
$startMenu = [Environment]::GetFolderPath('Programs')
$desktop = [Environment]::GetFolderPath('Desktop')
Assert (@(Get-Links $startMenu).Count -eq 1) "the Start menu holds $(@(Get-Links $startMenu).Count) shortcuts to harvest.exe, not one"
Assert (@(Get-Links $desktop).Count -eq 1) "the desktop holds $(@(Get-Links $desktop).Count) shortcuts to harvest.exe, not one"
Assert ((Test-Path "$startMenu\HARVEST.lnk") -and (Test-Path "$desktop\HARVEST.lnk")) 'a shortcut is not named HARVEST'
Write-Host "ok  2 the list of apps says HARVEST $version by $($config.publisher), with its icon; one shortcut in the Start menu and one on the desktop lead to harvest.exe"

# 3. E1 to E15.
if ($Cli) { $env:HARVEST_CLI = (Resolve-Path $Cli).Path }
node "$PSScriptRoot\walk.mjs" $exe

# 4. Removing it leaves the records and their key.
Assert (Test-Path $records) 'there is no records file'
$hash = (Get-FileHash $records).Hash
# @(): PowerShell hands back a lone result as itself, and [0] would be its first letter.
$keys = @(Get-Keys)
Assert ($keys.Count -eq 1) "expected one credential, found $($keys.Count)"
function Assert-Kept($when) {
  Assert ((Test-Path $records) -and (Get-FileHash $records).Hash -eq $hash) "the records file did not survive $when"
  Assert (@(Get-Keys) -contains $keys[0]) "the credential did not survive $when"
}
$documents = "$env:LOCALAPPDATA\HARVEST Records\documents"
$stored = @(Get-ChildItem $documents -Filter *.sealed).Count
# As many as the page listed at the end of E14.
$listed = [int](Get-Content (Join-Path ([IO.Path]::GetTempPath()) 'harvest-smoke-stored.txt') -Raw)
Assert ($listed -gt 20 -and $stored -eq $listed) "E5: the page listed $listed documents, and $stored are stored"
# What he made stays: HARVEST Updates and the exports (where there are any: E11 chooses its own folder), the inbox
# and the backup of backup.mjs.
$documentsFolder = [Environment]::GetFolderPath('MyDocuments')
$stay = @("$env:LOCALAPPDATA\HARVEST Updates", "$documentsFolder\HARVEST Inbox", "$documentsFolder\HARVEST Exports", "$documentsFolder\Smoke, Accountant")
$backupNote = Join-Path ([IO.Path]::GetTempPath()) 'harvest-smoke-backup.txt'
if (Test-Path $backupNote) { $stay += (Get-Content $backupNote -Raw).Trim() }
$stay = @($stay | Where-Object { Test-Path $_ })
Assert (@($stay | Where-Object { $_ -like '*HARVEST Inbox' }).Count -eq 1) 'the inbox is not there before the uninstall'
function Count-Files { $now = @{}; foreach ($folder in $stay) { $now[$folder] = @(Get-ChildItem $folder -Recurse -File -Force).Count }; $now }
$counts = Count-Files
function Assert-Stays($when) {
  foreach ($folder in $stay) {
    Assert (Test-Path $folder) "$(Split-Path $folder -Leaf) did not survive $when"
    Assert (@(Get-ChildItem $folder -Recurse -File -Force).Count -eq $counts[$folder]) "$(Split-Path $folder -Leaf) holds other files after $when"
  }
}
Uninstall @('/S')
Assert-Kept 'uninstall'
Assert-Stays 'uninstall'
Assert (-not (Test-Path $uninstallKey)) 'the list of apps still names it after the uninstall'
Assert (@(Get-Links $startMenu).Count -eq 0 -and @(Get-Links $desktop).Count -eq 0) 'a shortcut to harvest.exe is left after the uninstall'
Assert (@(Get-ChildItem $documents -Filter *.sealed).Count -eq $stored) 'E5: uninstall did not keep the documents'
Write-Host 'ok  4 uninstall removed the program, its entry in the list of apps and both shortcuts; records, credential, inbox, exports and backup remain'

Run-Silent $Installer @('/S')

# A start that cannot work says so in a box: here the web view is looked for where there is none.
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Windows {
  delegate bool Each(IntPtr window, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr extra);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int max);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int max);
  static string Describe(IntPtr window) {
    var name = new StringBuilder(256); var text = new StringBuilder(512);
    GetClassName(window, name, 256); GetWindowText(window, text, 512);
    return name + ": " + text;
  }
  // Every visible window of one process, with the text of what is in it.
  public static string[] Of(int id) {
    var lines = new List<string>();
    EnumWindows((window, _) => {
      uint owner; GetWindowThreadProcessId(window, out owner);
      if (owner == id && IsWindowVisible(window)) {
        lines.Add(Describe(window));
        EnumChildWindows(window, (child, __) => { lines.Add("  " + Describe(child)); return true; }, IntPtr.Zero);
      }
      return true;
    }, IntPtr.Zero);
    return lines.ToArray();
  }
}
'@
$policy = 'HKLM\Software\Policies\Microsoft\Edge\WebView2\BrowserExecutableFolder'
reg add $policy /v harvest.exe /d "$env:TEMP\no-web-view" /f | Out-Null
$broken = Start-Process $exe -PassThru
try {
  $message = 'HARVEST could not start. Restart the computer and try again. If this comes back, call the person who looks after HARVEST. Nothing has been deleted.'
  try {
    Wait-Until 'the message box' { @([Windows]::Of($broken.Id)) -contains "  Static: $message" } 60
  } catch {
    Write-Host "app ended: $($broken.HasExited)"
    [Windows]::Of($broken.Id) | Write-Host
    throw
  }
} finally {
  Stop-Process -Id $broken.Id -Force -ErrorAction SilentlyContinue
  $broken.WaitForExit()
  reg delete $policy /v harvest.exe /f | Out-Null
}
Assert-Kept 'a failed start'
Write-Host 'ok  a start that fails shows the fixed message'

$once = Start-Process $exe -PassThru
Wait-Until 'the window and the web view folder' { $once.Refresh(); $once.MainWindowHandle -ne 0 -and (Test-Path "$identifier\EBWebView") }
Start-Sleep -Seconds 5
[void]$once.CloseMainWindow()
Assert ($once.WaitForExit(30000)) 'the app did not close'
Wait-Until 'the web view to end' { @(Get-WebViews).Count -eq 0 }
Assert (Test-Path $identifier) 'the identifier folder is missing'
# The records may have been written to; what has to last is what is there now.
$hash = (Get-FileHash $records).Hash
# The started program may have worked in them since: what must last is what is there now.
$counts = Count-Files
Uninstall @('/S', '/DELETEAPPDATA')
Wait-Until 'the identifier folder to go' { -not (Test-Path $identifier) } 30
Assert-Kept 'uninstall with /DELETEAPPDATA'
Assert-Stays 'uninstall with /DELETEAPPDATA'
Write-Host 'ok  4 /DELETEAPPDATA removed the web view folder; records and credential remain'

# 5. What it connected to, over the whole test.
Stop-Watcher $false
Write-Host "ok  5 harvest.exe and its web view connected to nothing the rule does not allow (docs/measurements/network.md); the listener on ports 80 and 443 got $($port80Result.connections) connections, $($port80Result.empty) of them without a byte and $($port80Result.hellos) with a TLS handshake only; no byte on port 80"
