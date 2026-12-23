. "$PSScriptRoot\lib.ps1"
Reset-Machine
[void](Run-Setup $old)
$folder = "$env:LOCALAPPDATA\spike hold\HARVEST Updates"
New-Item -ItemType Directory -Force "$folder\control" | Out-Null
$held = "$folder\HARVEST 0.0.2.exe"
$loose = "$folder\control\HARVEST 0.0.2.exe"
Copy-Item $new $held
Copy-Item $new $loose

'control: the same start and the same attempts, with nobody holding the file:'
$out = "$env:RUNNER_TEMP\control.txt"
$holder = Start-Process $probe -ArgumentList 'unheld', "`"$loose`"", '1', '/P', '/UPDATE' -PassThru -RedirectStandardOutput $out
$holder.WaitForExit()
$control = Get-Content $out -Raw
$control
[void](Wait-For { @(Get-Setups).Count -eq 0 } 60)
Reset-Machine
[void](Run-Setup $old)
New-Item -ItemType Directory -Force $folder | Out-Null

'held with share_mode(FILE_SHARE_READ):'
$out = "$env:RUNNER_TEMP\hold.txt"
$holder = Start-Process $probe -ArgumentList 'hold', "`"$held`"", '40', '/P', '/UPDATE', '/R' -PassThru -RedirectStandardOutput $out
$installed = Wait-For { (Get-Installed).Display -eq '0.0.2' -and @(Get-Setups).Count -eq 0 } 30
$appeared = Wait-For { @(Get-Process harvest -ErrorAction SilentlyContinue).Count -gt 0 } 10
Stop-App
# The installer has ended, so only the hold is left to refuse these.
$holdingStill = -not $holder.HasExited
$others = [ordered]@{
  write = { [IO.File]::Open($held, 'Open', 'Write', 'ReadWrite').Dispose() }
  rename = { Rename-Item $held 'moved.exe'; Rename-Item "$folder\moved.exe" 'HARVEST 0.0.2.exe' }
  delete = { Remove-Item $held -Force }
}
$other = foreach ($name in $others.Keys) { try { & $others[$name]; "${name}: DONE" } catch { "${name}: refused" } }
"from another process, after the installer ended and while still held: $($other -join ', ')"
$holder.WaitForExit()
'from the program that holds it, right after the start:'
$own = Get-Content $out -Raw
$own
$allRefused = ([regex]::Matches($own, ': refused')).Count -eq 4 -and @($other | Where-Object { $_ -match 'refused' }).Count -eq 3
$controlDid = ([regex]::Matches($control, '([a-z ]+): DONE') | ForEach-Object { $_.Groups[1].Value.Trim() }) -join '+'
Result '2' ($own -match 'started: pid' -and $installed -and $holdingStill -and $allRefused) "started while held=$($own -match 'started: pid'), installed 0.0.2 while held=$($installed -and $holdingStill), app restarted=$appeared, all write/rename/delete refused=$allRefused; unheld running installer allowed: '$controlDid'"
Stop-App
exit [int][bool]$failed
