# E16 (report.mjs): puts a stand-in program in the place of the one that opens `mailto:` for this user, and takes
# it away again with whatever was there before. It never touches the machine's own keys (HKLM).
#   mailto.ps1 register -Program '"node.exe" "mail.mjs" "folder" "%1"' -Keep <file>
#   mailto.ps1 restore -Keep <file>
#   mailto.ps1 probe        opens a `mailto:` link of its own, so that a fault of the registration is told from one of HARVEST
#   mailto.ps1 look         says what stands registered, and which programs of the shell are running; no content, no names of his
# What is registered is complete, as the "Default apps" page of Windows wants a program to be: a ProgID with an open
# command, an application with Capabilities that name it for `mailto`, its entry in RegisteredApplications, and the
# protocol class `mailto` itself with the ProgID among its `OpenWithProgids`. All of it is taken away again.
# `register` is refused (exit 3) where he has chosen a program for `mailto:`: Windows keeps that choice behind a
# hash, which this does not forge. Called again without a `restore`, it first puts back what the last call found.
param([Parameter(Mandatory, Position = 0)][ValidateSet('register', 'restore', 'probe', 'look')][string]$Do, [string]$Program, [string]$Keep)
$ErrorActionPreference = 'Stop'
$path = 'Software\Classes\mailto'
$choice = 'HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\mailto\UserChoice'
$marker = "$Keep.state"
$progid = 'HarvestSmokeMail'
$application = 'Software\HarvestSmoke'
$registered = 'Software\RegisteredApplications'
$user = [Microsoft.Win32.Registry]::CurrentUser

function Take-Away {
  $user.DeleteSubKeyTree("Software\Classes\$progid", $false)
  $user.DeleteSubKeyTree($application, $false)
  $key = $user.OpenSubKey($registered, $true)
  if ($key) { $key.DeleteValue($progid, $false); $key.Close() }
}

if ($Do -eq 'probe') {
  Start-Process 'mailto:probe@example.org?subject=probe'
  Write-Output 'asked Windows to open mailto:probe@example.org'
  exit 0
}
if ($Do -eq 'look') {
  $command = $user.OpenSubKey('Software\Classes\mailto\shell\open\command')
  Write-Output ('mailto command: ' + $(if ($command) { $command.GetValue('') } else { 'none' }))
  Write-Output ('progid command: ' + $(if ($k = $user.OpenSubKey("Software\Classes\$progid\shell\open\command")) { $k.GetValue('') } else { 'none' }))
  Write-Output ('RegisteredApplications: ' + $(if ($k = $user.OpenSubKey($registered)) { $k.GetValue($progid) } else { 'none' }))
  Write-Output ('UserChoice: ' + $(if (Test-Path $choice) { (Get-ItemProperty $choice).ProgId } else { 'none' }))
  Write-Output ('shell programs running: ' + ((Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -in 'OpenWith', 'node', 'rundll32', 'explorer' } | ForEach-Object { "$($_.ProcessName) '$($_.MainWindowTitle)'" }) -join '; '))
  exit 0
}

function Restore {
  Take-Away
  if (-not (Test-Path $marker)) { Write-Output 'nothing to put back'; return }
  [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($path, $false)
  $had = (Get-Content -Raw $marker).Trim() -eq 'had'
  if ($had) {
    reg import $Keep | Out-Null
    # What stands there now is what was exported.
    $now = "$Keep.now"
    reg export 'HKCU\Software\Classes\mailto' $now /y | Out-Null
    $same = (Get-Content -Raw $now) -eq (Get-Content -Raw $Keep)
    Remove-Item $now -Force
    if (-not $same) { throw 'what stands in the key now is not what was there before' }
  } elseif (Test-Path "HKCU:\$path") { throw 'the key of the stand-in is still there' }
  Remove-Item $marker, $Keep -Force -ErrorAction SilentlyContinue
  Write-Output $(if ($had) { 'put back what was there' } else { 'took it away; nothing was there before' })
}

if ($Do -eq 'restore') { Restore; exit 0 }

if (Test-Path $choice) {
  $program = (Get-ItemProperty $choice).ProgId
  Write-Output "chosen: $program"
  exit 3
}
Restore | Out-Null
if (Test-Path "HKCU:\$path") {
  reg export 'HKCU\Software\Classes\mailto' $Keep /y | Out-Null
  Set-Content $marker 'had'
} else {
  Set-Content $marker 'none'
}
[Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($path, $false)
$class = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($path)
$class.SetValue('', 'URL:MailTo')
$class.SetValue('URL Protocol', '')
$class.CreateSubKey('shell\open\command').SetValue('', $Program)
$class.CreateSubKey('OpenWithProgids').SetValue($progid, '', 'String')
$class.Close()
$own = $user.CreateSubKey("Software\Classes\$progid")
$own.SetValue('', 'URL:MailTo (smoke test)')
$own.SetValue('URL Protocol', '')
$own.CreateSubKey('shell\open\command').SetValue('', $Program)
$own.Close()
$capabilities = $user.CreateSubKey("$application\Capabilities")
$capabilities.SetValue('ApplicationName', 'Smoke mail')
$capabilities.SetValue('ApplicationDescription', 'The stand-in for a mail program of the HARVEST smoke test')
$capabilities.CreateSubKey('URLAssociations').SetValue('mailto', $progid)
$capabilities.Close()
$user.CreateSubKey($registered).SetValue($progid, "$application\Capabilities")
Write-Output $(if ((Get-Content $marker).Trim() -eq 'had') { 'registered; what was there is kept' } else { 'registered; nothing was there before' })
