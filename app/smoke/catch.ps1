# E17 (startover.mjs): ends harvest.exe at a chosen moment of the exchange of records (docs/specs/W3-help.md 4.3),
# looking only at the NAMES of the files in the records folder, which hold nothing of his. The released program is
# not changed and has no hook; this watches the folder in a tight loop and ends the program the moment it sees it.
#   catch.ps1 -Folder <records folder> -Moment building   a file `again.<mark>.new` is there: step 2, the other set is built
#   catch.ps1 -Folder <records folder> -Moment between    `records.harvest.next` is there and `records.harvest` is not: between 3 and 4
# For "between" the other set is held open without the right to be renamed as soon as it shows, so that step 4 cannot
# go on while this looks at step 3 finishing. It lets go when the program has ended.
# Prints one line, "hit: ..." (exit 0) or "missed: ..." (exit 2); the caller looks at the folder itself afterwards.
param([Parameter(Mandatory)][string]$Folder, [Parameter(Mandatory)][ValidateSet('building', 'between')][string]$Moment, [int]$Seconds = 170)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.IO;
using System.Threading;
public static class Catcher {
  static void End() { foreach (var p in Process.GetProcessesByName("harvest")) { try { p.Kill(); p.WaitForExit(5000); } catch { } } }
  public static string Run(string folder, bool between, int seconds) {
    var end = DateTime.UtcNow.AddSeconds(seconds);
    string next = Path.Combine(folder, "records.harvest.next"), db = Path.Combine(folder, "records.harvest");
    FileStream held = null;
    bool seen = false;
    try {
      while (DateTime.UtcNow < end) {
        if (!between) {
          if (Directory.GetFiles(folder, "again.*.new").Length > 0) { End(); return "hit: ended while the other set was being built"; }
        } else if (File.Exists(next)) {
          seen = true;
          if (held == null) {
            try { held = new FileStream(next, FileMode.Open, FileAccess.Read, FileShare.Read); }
            catch (IOException) { /* in use for a moment, or just renamed away: asked again */ }
            catch (UnauthorizedAccessException) { }
          }
          if (held != null && !File.Exists(db)) { End(); return "hit: ended with the other set held, the old records set aside, and no records.harvest"; }
        } else if (seen) {
          return "missed: the other set got the name records.harvest before it could be held";
        }
        Thread.SpinWait(50);
      }
      return "missed: the moment did not come in " + seconds + " s";
    } finally {
      if (held != null) held.Dispose();
    }
  }
}
'@
$said = [Catcher]::Run($Folder, $Moment -eq 'between', $Seconds)
Write-Output $said
if ($said.StartsWith('hit')) { exit 0 } else { exit 2 }
