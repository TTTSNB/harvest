# The smoke test of the built installer, on a hosted Windows runner. Any failure stops the job.
# It installs and removes HARVEST and adds a user: run it on a machine that is thrown away.
# -Cli is `harvest-cli.exe`, for E12 (the totals of the workbook).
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
Uninstall @('/S')
Assert-Kept 'uninstall'
Assert (@(Get-ChildItem $documents -Filter *.sealed).Count -eq $stored) 'E5: uninstall did not keep the documents'
Write-Host 'ok  4 uninstall removed the program; records and credential remain'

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
  $message = 'HARVEST could not start. Restart the computer and try again. Nothing has been deleted.'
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
Uninstall @('/S', '/DELETEAPPDATA')
Wait-Until 'the identifier folder to go' { -not (Test-Path $identifier) } 30
Assert-Kept 'uninstall with /DELETEAPPDATA'
Write-Host 'ok  4 /DELETEAPPDATA removed the web view folder; records and credential remain'
