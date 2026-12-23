# The installer is killed while it writes the program file.
. "$PSScriptRoot\wizard.ps1"
Add-Type -TypeDefinition @'
using System; using System.Diagnostics; using System.IO;
public static class Cut {
  // Spins until the file has changed and holds at least `atLeast` bytes, then kills.
  public static long Kill(Process installer, string path, long atLeast) {
    var file = new FileInfo(path); long length = file.Length; var written = file.LastWriteTimeUtc; var clock = Stopwatch.StartNew();
    while (!installer.HasExited && clock.Elapsed.TotalSeconds < 60) {
      file.Refresh();
      if (!file.Exists) continue;
      try {
        if ((file.Length != length || file.LastWriteTimeUtc != written) && file.Length >= atLeast) { installer.Kill(); installer.WaitForExit(); file.Refresh(); return file.Length; }
      } catch (IOException) { }
    }
    return -1;
  }
}
'@
Reset-Machine
[void](Run-Setup $new); $full2 = Get-Installed
[void](Run-Setup $old); $full1 = Get-Installed
"program file: 0.0.1 is $($full1.Length) bytes, 0.0.2 is $($full2.Length) bytes"
New-Records

function Cut-Update($atLeast) {
  Stop-App
  [void](Run-Setup $old)
  $script:before = Get-Kept
  $run = Start-Process $new -ArgumentList '/P', '/UPDATE', '/R' -PassThru
  $at = [Cut]::Kill($run, $exe, $atLeast)
  $now = Get-Installed
  $state = if ($at -lt 0) { 'MISSED' } elseif ($now.Hash -eq $full2.Hash) { 'whole new' } elseif ($now.Hash -eq $full1.Hash) { 'whole old' } else { 'broken' }
  try {
    $p = Start-Process $exe -PassThru; Start-Sleep -Seconds 4
    $starts = if ($p.HasExited) { "ends at once with $($p.ExitCode)" } else { "runs, window '$((Get-Process -Id $p.Id).MainWindowTitle)'" }
  } catch { $starts = "cannot start: $($_.Exception.Message -replace '\r?\n', ' ')" }
  Stop-App
  "cut at >= $atLeast bytes: file has $($now.Length) of $($full2.Length) ($state); registry says $($now.Display); uninstall.exe present=$($now.Uninstaller); $(Compare-Kept $script:before); program $starts" | Out-Host
  [pscustomobject]@{ State = $state; Text = "file $($now.Length) of $($full2.Length) bytes ($state), registry $($now.Display), program $starts" }
}
function Repaired($id, $cut, $full, $how) {
  Stop-App
  $now = Get-Installed
  $kept = Compare-Kept $script:before
  $heading = Get-Heading
  Result $id ($cut.State -eq 'broken' -and $now.Hash -eq $full.Hash -and $kept -cnotmatch 'RECORDS|CREDENTIAL' -and $heading -like 'Overview*') "after the cut: $($cut.Text). Then ${how}: whole $($now.Display)=$($now.Hash -eq $full.Hash), $kept, opens at '$heading'"
}

foreach ($case in @(
    @{ id = 'K1'; atLeast = 0; how = 'the new installer by hand'; setup = $new; full = $full2; choose = 'Do not uninstall' }
    @{ id = 'K2'; atLeast = [long]($full2.Length / 2); how = 'the old installer by hand'; setup = $old; full = $full1; choose = 'Do not uninstall' }
    @{ id = 'K3'; atLeast = [long]($full2.Length / 2); how = 'the new installer by hand, preselected'; setup = $new; full = $full2; choose = '' }
    @{ id = 'K4'; atLeast = 0; how = 'the new installer with /P /UPDATE'; setup = $new; full = $full2; choose = $null }
  )) {
  try {
    $cut = Cut-Update $case.atLeast
    if ($null -eq $case.choose) { [void](Run-Setup $case.setup @('/P', '/UPDATE')) } else { Drive $case.setup $case.choose }
    Repaired $case.id $cut $case.full $case.how
  } catch { Result $case.id $false "$($case.how): $_" }
}
exit [int][bool]$failed
