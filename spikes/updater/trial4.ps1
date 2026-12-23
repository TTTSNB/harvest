# 0.0.1 over 0.0.2 with /P /UPDATE, the app's own way back.
. "$PSScriptRoot\lib.ps1"
Reset-Machine
[void](Run-Setup $new)
New-Records
$before = Get-Kept
$before | Format-List | Out-Host
$code = Run-Setup $old @('/P', '/UPDATE')
$now = Get-Installed
$kept = Compare-Kept $before
$heading = Get-Heading
"after: $($now.Display) / file $($now.File); heading: $heading"
Result '4' ($code -eq 0 -and $now.Display -eq '0.0.1' -and $now.File -eq '0.0.1' -and $kept -eq 'records same, credential same, shortcuts same' -and $heading -like 'Overview*') "exit $code, installed $($now.Display), $kept, opens at '$heading'"
exit [int][bool]$failed
