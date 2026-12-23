. "$PSScriptRoot\lib.ps1"
Reset-Machine
[void](Run-Setup $old)
"installed: $((Get-Installed).Display); explorer processes: $(@(Get-Process explorer -ErrorAction SilentlyContinue).Count); elevated: $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
$parent = Start-Process $probe -ArgumentList 'launch', "`"$new`"", '/P', '/UPDATE', '/R' -PassThru -NoNewWindow
$parent.WaitForExit()
$alive = @(Get-Setups).Count
"the starting program has ended; installer processes now: $alive"
$ended = Wait-For { @(Get-Setups).Count -eq 0 } 90
$installed = (Get-Installed).Display
$started = Wait-For { @(Get-Process harvest -ErrorAction SilentlyContinue).Count -gt 0 } 30
if ($started) { Get-CimInstance Win32_Process -Filter "Name='harvest.exe'" | ForEach-Object { "app pid $($_.ProcessId), parent $($_.ParentProcessId), session $($_.SessionId): $($_.CommandLine)" } }
Result '1' ($alive -gt 0 -and $ended -and $installed -eq '0.0.2' -and $started) "installer alive after its parent ended=$($alive -gt 0), finished=$ended, installed=$installed, app started by /R=$started"
Stop-App
exit [int][bool]$failed
