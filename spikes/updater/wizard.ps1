# Drives the installer's real window, without /P, and writes down every page.
. "$PSScriptRoot\lib.ps1"
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Ui {
  delegate bool Each(IntPtr window, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr extra);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int max);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr w, StringBuilder l, uint flags, uint ms, out IntPtr result);
  [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")] static extern IntPtr Ask(IntPtr window, uint message, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr result);
  [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr window);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr window, int index);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);

  public class Control { public long Handle; public string Kind; public string Text; public int Id; public bool Enabled; public bool Checked; public bool Top; }

  static Control Read(IntPtr window, bool top) {
    var name = new StringBuilder(256); var text = new StringBuilder(2048); IntPtr got;
    GetClassName(window, name, 256);
    SendMessageTimeout(window, 0x000D, (IntPtr)2048, text, 2, 1000, out got);
    var control = new Control { Handle = window.ToInt64(), Kind = name.ToString(), Text = text.ToString(), Id = GetDlgCtrlID(window), Enabled = IsWindowEnabled(window), Top = top };
    if (control.Kind == "Button") {
      int style = GetWindowLong(window, -16) & 0xF;
      if (style == 4 || style == 9) control.Kind = "radio";
      else if (style == 2 || style == 3) control.Kind = "checkbox";
      else if (style == 7) control.Kind = "group";
      if (control.Kind == "radio" || control.Kind == "checkbox") { Ask(window, 0x00F0, IntPtr.Zero, IntPtr.Zero, 2, 1000, out got); control.Checked = got.ToInt64() == 1; }
    }
    return control;
  }
  public static Control[] Of(int[] ids) {
    var all = new List<Control>(); var wanted = new HashSet<int>(ids);
    EnumWindows((window, _) => {
      uint owner; GetWindowThreadProcessId(window, out owner);
      if (wanted.Contains((int)owner) && IsWindowVisible(window)) {
        all.Add(Read(window, true));
        EnumChildWindows(window, (child, __) => { if (IsWindowVisible(child)) all.Add(Read(child, false)); return true; }, IntPtr.Zero);
      }
      return true;
    }, IntPtr.Zero);
    return all.ToArray();
  }
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
  public static void Click(long window) { PostMessage((IntPtr)window, 0x00F5, IntPtr.Zero, IntPtr.Zero); }
  // What the dialog is told when its button is pressed; works where BM_CLICK is lost.
  public static void Command(long dialog, long button, int id) { SetForegroundWindow((IntPtr)dialog); PostMessage((IntPtr)dialog, 0x0111, (IntPtr)id, (IntPtr)button); }
}
'@

function Get-Tree($root) {
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name
  $ids = @($root)
  do { $more = @($all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId -and $_.Name -ne 'harvest.exe' } | ForEach-Object ProcessId); $ids += $more } while ($more.Count)
  [int[]]$ids
}
function Get-Text($control) { ($control.Text -replace '&(?!&)', '' -replace '\r?\n', ' ').Trim() }

# $choose: the radio button to pick where it is offered; empty takes what is preselected.
function Drive($setup, $choose) {
  "--- wizard: $(Split-Path $setup -Leaf) over installed $((Get-Installed).Display), choosing '$(if ($choose) { $choose } else { '(what is preselected)' })'" | Out-Host
  $run = Start-Process $setup -PassThru
  $null = $run.Handle
  $last = ''; $printed = ''; $tries = 0; $since = Get-Date; $end = (Get-Date).AddSeconds(120); $page = 0
  while (-not $run.HasExited) {
    if ((Get-Date) -gt $end) { Get-Setups | Stop-Process -Force; throw "the wizard did not end; last page:`n$last" }
    Start-Sleep -Milliseconds 400
    $controls = @([Ui]::Of((Get-Tree $run.Id)))
    if (-not $controls.Count) { continue }
    $key = ($controls | Where-Object { $_.Kind -in 'Button', 'radio', 'checkbox', '#32770' } | ForEach-Object { "$($_.Kind)|$(Get-Text $_)|$($_.Enabled)|$($_.Checked)" }) -join ';'
    if ($key -ne $last) { $last = $key; $since = Get-Date; continue }
    if (((Get-Date) - $since).TotalMilliseconds -lt 1200) { continue }
    if ($key -ne $printed) {
      $printed = $key; $page++; $tries = 0
      "page ${page}:" | Out-Host
      foreach ($c in $controls) {
        $text = Get-Text $c
        if (-not $text) { continue }
        $state = if ($c.Kind -in 'radio', 'checkbox') { if ($c.Checked) { ' (selected)' } else { ' (not selected)' } } else { '' }
        if (-not $c.Enabled) { $state += ' (greyed)' }
        "    $(if ($c.Top) { 'window title' } else { $c.Kind }): $text$state" | Out-Host
      }
    }
    $wanted = $controls | Where-Object { $_.Kind -eq 'radio' -and (Get-Text $_) -eq $choose -and -not $_.Checked } | Select-Object -First 1
    if ($wanted) { "    -> select '$choose'" | Out-Host; [Ui]::Click($wanted.Handle); $last = ''; continue }
    $launch = $controls | Where-Object { $_.Kind -eq 'checkbox' -and (Get-Text $_) -like 'Run *' -and $_.Checked } | Select-Object -First 1
    if ($launch) { "    -> clear 'Run HARVEST' (this trial opens the app itself)" | Out-Host; [Ui]::Click($launch.Handle); $last = ''; continue }
    $buttons = @($controls | Where-Object { $_.Kind -eq 'Button' -and $_.Enabled })
    $next = $buttons | Where-Object { $_.Id -eq 1 } | Select-Object -First 1
    if (-not $next) { $next = $buttons | Where-Object { $_.Id -ne 2 -and $_.Id -ne 3 } | Select-Object -First 1 }
    if ($next) {
      $tries++
      if ($tries -gt 6) { Get-Setups | Stop-Process -Force; throw "'$(Get-Text $next)' does nothing on page $page" }
      $top = $controls | Where-Object Top | Select-Object -First 1
      if ($tries % 2) { "    -> press '$(Get-Text $next)' (click)" | Out-Host; [Ui]::Click($next.Handle) }
      else { "    -> press '$(Get-Text $next)' (dialog command)" | Out-Host; [Ui]::Command($top.Handle, $next.Handle, $next.Id) }
      $last = ''
    }
  }
  "--- wizard ended with $($run.ExitCode); installed $((Get-Installed).Display)" | Out-Host
}
