# Chooses a folder in the system's own window "Select Folder" that the app has opened: the path is set in
# its field and its button is pressed, with the window messages every version of that window answers. (UI
# Automation finds the field on the hosted runners, but cannot set it.) The folder must be there.
# A failure says which windows and controls there were: class, number and title, never a file's name.
param([Parameter(Mandatory)][string]$Path, [int]$Seconds = 30)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  delegate bool Each(IntPtr window, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr extra);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr window);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int max);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int max);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, string l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, StringBuilder l);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
  public class Part { public IntPtr Handle; public string Class; public string Title; public int Id; }
  static Part Look(IntPtr window) {
    var name = new StringBuilder(256); var text = new StringBuilder(512);
    GetClassName(window, name, 256); GetWindowText(window, text, 512);
    return new Part { Handle = window, Class = name.ToString(), Title = text.ToString(), Id = GetDlgCtrlID(window) };
  }
  // Every visible top-level window of these processes, also one that another window owns.
  public static List<Part> Of(int[] ids) {
    var found = new List<Part>();
    EnumWindows((window, _) => {
      uint owner; GetWindowThreadProcessId(window, out owner);
      if (Array.IndexOf(ids, (int)owner) >= 0 && IsWindowVisible(window)) found.Add(Look(window));
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static List<Part> Inside(IntPtr parent) {
    var found = new List<Part>();
    EnumChildWindows(parent, (window, _) => { found.Add(Look(window)); return true; }, IntPtr.Zero);
    return found;
  }
  public static void Write(IntPtr field, string text) { SendMessage(field, 0x000C, IntPtr.Zero, text); }
  public static string Read(IntPtr field) { var text = new StringBuilder(2048); SendMessage(field, 0x000D, (IntPtr)2048, text); return text.ToString(); }
  // Posted: the answer to the press comes only when the window has closed.
  public static void Press(IntPtr button) { PostMessage(button, 0x00F5, IntPtr.Zero, IntPtr.Zero); }
}
'@

function Visible { [Win]::Of(@(Get-Process harvest -ErrorAction SilentlyContinue | ForEach-Object Id)) }
function Find-Window { Visible | Where-Object { $_.Class -eq '#32770' } | Select-Object -First 1 }
function Describe($window) {
  ([Win]::Inside($window.Handle) | ForEach-Object { "  number $($_.Id) class '$($_.Class)'" } | Select-Object -Unique -First 80) -join "`n"
}

$end = (Get-Date).AddSeconds($Seconds)
$field = $select = $null
# The window is there a moment before its controls are.
while (-not ($field -and $select) -and (Get-Date) -lt $end) {
  $window = Find-Window
  if ($window) {
    $parts = [Win]::Inside($window.Handle)
    $field = $parts | Where-Object { $_.Class -eq 'Edit' -and $_.Id -eq 1152 } | Select-Object -First 1
    $select = $parts | Where-Object { $_.Class -eq 'Button' -and $_.Id -eq 1 } | Select-Object -First 1
  }
  if (-not ($field -and $select)) { Start-Sleep -Milliseconds 250 }
}
if (-not $window) {
  $all = (Visible | ForEach-Object { "  class '$($_.Class)' title '$($_.Title)'" }) -join "`n"
  throw "choose: no window of class #32770 in $Seconds s. The visible windows of harvest processes are:`n$all"
}
if (-not ($field -and $select)) { throw "choose: no field 1152 or no button 1 in the window. It holds:`n$(Describe $window)" }

[Win]::Write($field.Handle, $Path)
if ([Win]::Read($field.Handle) -ne $Path) { throw 'choose: the field did not take the path' }
[Win]::Press($select.Handle)

$gone = (Get-Date).AddSeconds(15)
while ((Find-Window) -and (Get-Date) -lt $gone) { Start-Sleep -Milliseconds 250 }
if (Find-Window) { throw "choose: the window is still there 15 s after Select Folder. It holds:`n$(Describe (Find-Window))" }
Write-Host 'choose: done'
