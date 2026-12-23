. "$PSScriptRoot\wizard.ps1"
Reset-Machine
[void](Run-Setup $new)
New-Records
$before = Get-Kept
$cases = @(
  @{ id = 'W1'; from = $new; run = $old; choose = 'Do not uninstall'; what = 'older over newer, do not uninstall' }
  @{ id = 'W2'; from = $old; run = $old; choose = ''; what = 'same version again' }
  @{ id = 'W3'; from = $new; run = $old; choose = ''; what = 'older over newer, preselected' }
  @{ id = 'W4'; from = $old; run = $new; choose = ''; what = 'newer over older, preselected' }
  @{ id = 'W5'; from = $old; run = $new; choose = 'Do not uninstall'; what = 'newer over older, do not uninstall' }
)
foreach ($case in $cases) {
  try {
    Stop-App
    [void](Run-Setup $case.from)
    $expect = if ($case.run -eq $old) { '0.0.1' } else { '0.0.2' }
    Drive $case.run $case.choose
    Stop-App
    $now = Get-Installed
    $kept = Compare-Kept $before
    $heading = Get-Heading
    # Opening may write to the records; what has to last from here is what is there now.
    $before = Get-Kept
    Result $case.id ($now.Display -eq $expect -and $now.File -eq $expect -and $kept -cnotmatch 'RECORDS|CREDENTIAL' -and $heading -like 'Overview*') "$($case.what): installed $($now.Display), $kept, opens at '$heading'"
  } catch { Result $case.id $false "$($case.what): $_" }
}
exit [int][bool]$failed
