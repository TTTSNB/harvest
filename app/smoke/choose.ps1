# Chooses a folder in the system's own window "Select Folder" that the app has opened: the path is typed
# into its field and its button is pressed, through UI Automation. The folder must be there.
# A failure says what the window held (names and kinds of its parts, never a file's content).
param([Parameter(Mandatory)][string]$Path, [int]$Seconds = 30)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$element = [System.Windows.Automation.AutomationElement]
$type = [System.Windows.Automation.ControlType]
$property = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]

# The system's folder window is owned by the app's window, and UI Automation hangs an owned window under
# its owner, not under the root: it is found by its handle instead.
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Handles {
  delegate bool Each(IntPtr window, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr extra);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int max);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int max);
  // Every visible top-level window of these processes: handle, class, title.
  public static List<string[]> Of(int[] ids) {
    var found = new List<string[]>();
    EnumWindows((window, _) => {
      uint owner; GetWindowThreadProcessId(window, out owner);
      if (Array.IndexOf(ids, (int)owner) >= 0 && IsWindowVisible(window)) {
        var name = new StringBuilder(256); var text = new StringBuilder(512);
        GetClassName(window, name, 256); GetWindowText(window, text, 512);
        found.Add(new[] { window.ToInt64().ToString(), name.ToString(), text.ToString() });
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
'@

function Visible { @([Handles]::Of(@(Get-Process harvest -ErrorAction SilentlyContinue | ForEach-Object Id))) }

function Find-Window {
  $found = Visible | Where-Object { $_[1] -eq '#32770' } | Select-Object -First 1
  if ($found) { $element::FromHandle([IntPtr][int64]$found[0]) }
}

# What the window holds, for a failure: the parts of the folder list (list items and what is inside them) are
# left out, and both ends of what is left are shown, since the files of the folder come first.
function Describe($window) {
  $all = $window.FindAll($scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
  $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
  $lines = New-Object System.Collections.Generic.List[string]
  foreach ($part in $all) {
    $kind = $part.Current.ControlType.ProgrammaticName
    if ($kind -eq 'ControlType.ListItem') { continue }
    $up = $walker.GetParent($part)
    $inItem = $false
    while ($up -and $up.Current.ControlType.ProgrammaticName -ne 'ControlType.Window') {
      if ($up.Current.ControlType.ProgrammaticName -eq 'ControlType.ListItem') { $inItem = $true; break }
      $up = $walker.GetParent($up)
    }
    if ($inItem) { continue }
    $lines.Add("  $kind id '$($part.Current.AutomationId)' name '$($part.Current.Name)' class $($part.Current.ClassName)")
  }
  $shown = if ($lines.Count -le 80) { @($lines) } else { @($lines | Select-Object -First 40) + "  ... ($($lines.Count - 80) more)" + @($lines | Select-Object -Last 40) }
  $shown -join "`n"
}

$end = (Get-Date).AddSeconds($Seconds)
$window = $null
while (-not $window -and (Get-Date) -lt $end) {
  $window = Find-Window
  if (-not $window) { Start-Sleep -Milliseconds 250 }
}
if (-not $window) {
  $all = (Visible | ForEach-Object { "  class '$($_[1])' title '$($_[2])'" }) -join "`n"
  throw "choose: no window of class #32770 in $Seconds s. The visible windows of harvest processes are:`n$all"
}
Write-Host "choose: the window is '$($window.Current.Name)'"

# The field of the folder chooser: the edit with automation id 1152 ("Folder:"); else any edit or combo box
# called Folder.
$field = $window.FindFirst($scope::Descendants, [System.Windows.Automation.PropertyCondition]::new($property::AutomationIdProperty, '1152'))
if (-not $field) {
  $boxes = $window.FindAll($scope::Descendants, [System.Windows.Automation.OrCondition]::new(
    [System.Windows.Automation.PropertyCondition]::new($property::ControlTypeProperty, $type::Edit),
    [System.Windows.Automation.PropertyCondition]::new($property::ControlTypeProperty, $type::ComboBox)))
  $field = @($boxes | Where-Object { $_.Current.Name -like 'Folder*' }) | Select-Object -First 1
}
if (-not $field) { throw "choose: no field for the folder (id 1152, or called Folder) in the window. It holds:`n$(Describe $window)" }
$field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($Path)

# The button "Select Folder" is the one with automation id 1 (the default button of the dialog).
$select = $window.FindFirst($scope::Descendants, [System.Windows.Automation.PropertyCondition]::new($property::AutomationIdProperty, '1'))
if (-not $select) {
  $buttons = $window.FindAll($scope::Descendants, [System.Windows.Automation.PropertyCondition]::new($property::ControlTypeProperty, $type::Button))
  $select = @($buttons | Where-Object { $_.Current.Name -in 'Select Folder', 'Select folder' }) | Select-Object -First 1
}
if (-not $select) { throw "choose: no button Select Folder (id 1) in the window. It holds:`n$(Describe $window)" }
$select.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()

$gone = (Get-Date).AddSeconds(15)
while ((Find-Window) -and (Get-Date) -lt $gone) { Start-Sleep -Milliseconds 250 }
if (Find-Window) { throw "choose: the window is still there 15 s after Select Folder. It holds:`n$(Describe (Find-Window))" }
Write-Host 'choose: done'
