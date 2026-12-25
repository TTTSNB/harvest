# E16 (report.mjs): puts a stand-in program in the place of the one that opens `mailto:` for this user, and takes
# it away again with whatever was there before. It never touches the machine's own keys (HKLM).
#   mailto.ps1 register -Program '"node.exe" "mail.mjs" "folder" "%1"' -Keep <file>
#   mailto.ps1 restore -Keep <file>
# `register` is refused (exit 3) where he has chosen a program for `mailto:`: Windows keeps that choice behind a
# hash, which this does not forge. Called again without a `restore`, it first puts back what the last call found.
param([Parameter(Mandatory, Position = 0)][ValidateSet('register', 'restore')][string]$Do, [string]$Program, [Parameter(Mandatory)][string]$Keep)
$ErrorActionPreference = 'Stop'
$path = 'Software\Classes\mailto'
$choice = 'HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\mailto\UserChoice'
$marker = "$Keep.state"

function Restore {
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
$class.Close()
Write-Output $(if ((Get-Content $marker).Trim() -eq 'had') { 'registered; what was there is kept' } else { 'registered; nothing was there before' })
