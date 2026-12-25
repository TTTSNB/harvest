# Watches what the running HARVEST connects to, once a second, until the file `stop` appears in -Out.
# Started and stopped by windows.ps1 (also when the test fails). What it can and cannot see: docs/measurements/network.md.
# Writes -Out\network-report.txt, and ends with exit code 1 if there is one FAULT line in it.
# -Updates: the build has updates on, so harvest.exe may reach GitHub's names (and only after its first window).
param([Parameter(Mandatory)][string]$Out, [switch]$Updates)
$ErrorActionPreference = 'Stop'

# Names the program may reach. A name is matched as the name itself or anything below it.
# Each entry says why: a name that is not here is a FAULT, and the entry is added only with its reason.
$GitHub = @(
  @{ Name = 'github.com'; Why = 'the list of releases (crates/update/src/fetch.rs, GITHUB.hosts)' }
  @{ Name = 'githubusercontent.com'; Why = 'the installer a release points to (the same list; GitHub names the host by redirect)' }
)
$Microsoft = @(
  @{ Name = 'microsoft.com'; Why = 'the web view: edge.microsoft.com, msedge.api.cdp.microsoft.com, *.smartscreen.microsoft.com, *.dl.delivery.mp.microsoft.com, Windows diagnostics (Microsoft: Allowlist for Microsoft Edge endpoints)' }
  @{ Name = 'skype.com'; Why = 'config.edge.skype.com, the experimentation and configuration service that Microsoft lists for Edge' }
  @{ Name = 'msedge.net'; Why = 'Microsoft Edge services reached by name' }
)
# Names that Microsoft's and GitHub's names point to (a CNAME) and that carry no meaning alone. Without them, an address
# that the DNS cache names only by its last link would be a FAULT.
$Carriers = @(
  @{ Name = 'akamaiedge.net'; Why = 'a content network that Microsoft names point to' }
  @{ Name = 'akadns.net'; Why = 'a content network that Microsoft names point to' }
  @{ Name = 'edgesuite.net'; Why = 'a content network that Microsoft names point to' }
  @{ Name = 'azureedge.net'; Why = 'Microsoft'' own content network' }
  @{ Name = 'azurefd.net'; Why = 'Microsoft'' own front door' }
  @{ Name = 'trafficmanager.net'; Why = 'Microsoft'' own name routing' }
  @{ Name = 'a-msedge.net'; Why = 'Microsoft Edge content' }
  @{ Name = 'windows.net'; Why = 'Microsoft'' storage and services behind release downloads' }
)
# An address that has no name in the DNS cache and is allowed anyway. Empty: add an entry only with its reason, e.g.
#   @{ Address = '203.0.113.5'; Class = 'webview'; Why = 'what it is, and where it is written' }
$KnownAddresses = @()

$stop = Join-Path $Out 'stop'
$ready = Join-Path $Out 'ready'
$reportFile = Join-Path $Out 'network-report.txt'

$processes = @{}   # process id -> what it is, first and last time seen
$sightings = @{}   # process id|protocol|address|port -> one connection (or UDP endpoint), first and last time seen
$names = @{}       # address -> the names the DNS cache gave it
$aliases = @{}     # name -> the names that point at it (CNAME)
$state = @{ samples = 0; app = 0; webview = 0; failures = 0; firstFailure = ''; screen = $null; dns = '' }

function Add-To($table, $key, $value) {
  if (-not $table.ContainsKey($key)) { $table[$key] = @{} }
  $table[$key][$value] = $true
}

function Get-Address($text) {
  $clean = ("$text" -split '%')[0]
  $parsed = $null
  if ([System.Net.IPAddress]::TryParse($clean, [ref]$parsed)) { return $parsed.ToString() }
  return $clean
}

function Test-Loopback($address) {
  return ($address -eq '::1' -or $address -like '127.*' -or $address -like '::ffff:127.*')
}

function Test-Under($name, $list) {
  foreach ($entry in $list) {
    if ($name -eq $entry.Name -or $name.EndsWith('.' + $entry.Name)) { return $true }
  }
  return $false
}

function Get-Role($p) {
  if ($p.Name -eq 'harvest.exe') { return 'app' }
  if ($p.Name -ne 'msedgewebview2.exe') { return 'child of harvest.exe' }
  $line = "$($p.CommandLine)"
  $role = 'browser'
  $type = [regex]::Match($line, '--type=([\w-]+)')
  if ($type.Success) { $role = $type.Groups[1].Value }
  $sub = [regex]::Match($line, '--utility-sub-type=([\w.]+)')
  if ($sub.Success) { $role = $role + '/' + $sub.Groups[1].Value }
  return $role
}

# harvest.exe, everything below it, and the processes of the web view whose folder is HARVEST's. Not the other
# WebView2 programs of the machine.
function Get-Mine($all) {
  $ids = @{}
  foreach ($p in $all) {
    if ($p.Name -eq 'harvest.exe') { $ids[[int]$p.ProcessId] = $true }
  }
  $grew = $true
  while ($grew) {
    $grew = $false
    foreach ($p in $all) {
      $id = [int]$p.ProcessId
      if ((-not $ids.ContainsKey($id)) -and $ids.ContainsKey([int]$p.ParentProcessId)) { $ids[$id] = $true; $grew = $true }
    }
  }
  foreach ($p in $all) {
    if ($p.Name -eq 'msedgewebview2.exe' -and $p.CommandLine -like '*io.github.tttsnb.harvest*') { $ids[[int]$p.ProcessId] = $true }
  }
  $mine = @{}
  foreach ($p in $all) {
    $id = [int]$p.ProcessId
    if (-not $ids.ContainsKey($id)) { continue }
    $class = 'app'
    if ($p.Name -eq 'msedgewebview2.exe') { $class = 'webview' }
    $mine[$id] = [pscustomobject]@{ Pid = $id; Class = $class; Program = $p.Name; Role = (Get-Role $p) }
  }
  return $mine
}

function Add-Sighting($process, $protocol, $address, $port, $now) {
  $key = "$($process.Pid)|$protocol|$address|$port"
  if ($sightings.ContainsKey($key)) { $sightings[$key].Last = $now; return }
  $sightings[$key] = [pscustomobject]@{
    Pid = $process.Pid; Class = $process.Class; Program = $process.Program; Role = $process.Role
    Protocol = $protocol; Address = $address; Port = $port; First = $now; Last = $now
  }
}

function Read-Dns {
  foreach ($r in @(Get-DnsClientCache)) {
    $kind = "$($r.Type)"
    $entry = ("$($r.Entry)").TrimEnd('.').ToLower()
    $data = ("$($r.Data)").TrimEnd('.')
    if ($kind -eq 'A' -or $kind -eq 'AAAA' -or $kind -eq '1' -or $kind -eq '28') { Add-To $names (Get-Address $data) $entry }
    elseif ($kind -eq 'CNAME' -or $kind -eq '5') { Add-To $aliases $data.ToLower() $entry }
  }
}

# The names of an address: those of the cache, and the names that point at them.
function Get-Names($address) {
  $found = @{}
  if ($names.ContainsKey($address)) { foreach ($n in $names[$address].Keys) { $found[$n] = $true } }
  for ($round = 0; $round -lt 5; $round++) {
    foreach ($n in @($found.Keys)) {
      if ($aliases.ContainsKey($n)) { foreach ($a in $aliases[$n].Keys) { $found[$a] = $true } }
    }
  }
  return @($found.Keys | Sort-Object)
}

function Sample {
  $now = [DateTime]::UtcNow
  $state.samples++
  $mine = Get-Mine @(Get-CimInstance Win32_Process)
  foreach ($process in $mine.Values) {
    if ($process.Class -eq 'webview') { $state.webview++ } else { $state.app++ }
    if ($processes.ContainsKey($process.Pid)) { $processes[$process.Pid].Last = $now }
    else { $processes[$process.Pid] = [pscustomobject]@{ Pid = $process.Pid; Program = $process.Program; Role = $process.Role; First = $now; Last = $now } }
    # The first window of harvest.exe stands for "the first screen": it is shown before the page is drawn, so this is the strict side.
    if ($process.Program -eq 'harvest.exe' -and $null -eq $state.screen) {
      $live = Get-Process -Id $process.Pid -ErrorAction SilentlyContinue
      if ($live -and $live.MainWindowHandle -ne 0) { $state.screen = $now }
    }
  }
  try { Read-Dns } catch { $state.dns = "$_" }
  foreach ($c in @(Get-NetTCPConnection)) {
    $id = [int]$c.OwningProcess
    if (-not $mine.ContainsKey($id)) { continue }
    if ("$($c.State)" -eq 'Listen' -or "$($c.State)" -eq 'Bound') { continue }
    $remote = Get-Address $c.RemoteAddress
    if ($remote -eq '0.0.0.0' -or $remote -eq '::') { continue }
    Add-Sighting $mine[$id] 'tcp' $remote ([int]$c.RemotePort) $now
  }
  # A UDP endpoint has no remote address to read: what is noted is the local one.
  foreach ($u in @(Get-NetUDPEndpoint)) {
    $id = [int]$u.OwningProcess
    if (-not $mine.ContainsKey($id)) { continue }
    Add-Sighting $mine[$id] 'udp' (Get-Address $u.LocalAddress) ([int]$u.LocalPort) $now
  }
}

# A sample that fails is counted and the watch goes on; the count is a FAULT at the end.
function Invoke-Sample {
  try { Sample } catch {
    $state.failures++
    if (-not $state.firstFailure) { $state.firstFailure = "$_" }
  }
}

function Format-Time($time) { return $time.ToString('HH:mm:ss') }

function Get-Report($crashed) {
  $faults = @()
  $lines = @()
  if ($crashed) { $faults += "the watcher ended early: $crashed" }
  if ($state.samples -lt 3) { $faults += "the watcher sampled $($state.samples) times only" }
  if ($state.failures -gt 0) { $faults += "$($state.failures) samples failed, the first with: $($state.firstFailure)" }
  if ($state.app -eq 0) { $faults += 'the watcher saw no harvest.exe at all' }
  if ($state.webview -eq 0) { $faults += 'the watcher saw no process of the web view at all' }

  $loopback = @($sightings.Values | Where-Object { $_.Protocol -eq 'tcp' -and (Test-Loopback $_.Address) })
  $outside = @($sightings.Values | Where-Object { $_.Protocol -eq 'tcp' -and -not (Test-Loopback $_.Address) } | Sort-Object First)
  $udp = @($sightings.Values | Where-Object { $_.Protocol -eq 'udp' -and -not (Test-Loopback $_.Address) } | Sort-Object First)
  $udpLoopback = @($sightings.Values | Where-Object { $_.Protocol -eq 'udp' -and (Test-Loopback $_.Address) })
  # The test drives the page through a debugging port on loopback: if the watcher sees none of that, it sees no sockets.
  if ($loopback.Count -eq 0) { $faults += 'the watcher saw no connection on loopback, where the test itself drives the page: it cannot see sockets' }

  $lines += "Watched from $(Format-Time $state.start) to $(Format-Time ([DateTime]::UtcNow)) UTC, $($state.samples) samples, updates $(if ($Updates) { 'ON' } else { 'OFF' })."
  if ($state.dns) { $lines += "NOTE: the DNS cache could not be read: $($state.dns)" }
  if ($state.screen) { $lines += "First window of harvest.exe: $(Format-Time $state.screen) UTC." } else { $lines += 'First window of harvest.exe: not seen.' }
  $lines += ''
  $lines += 'Processes seen (pid, program, role, first, last):'
  foreach ($p in ($processes.Values | Sort-Object First, Pid)) {
    $lines += ('  {0,-6} {1,-20} {2,-34} {3} {4}' -f $p.Pid, $p.Program, $p.Role, (Format-Time $p.First), (Format-Time $p.Last))
  }
  $lines += ''
  $lines += 'Outside the machine (TCP):'
  if ($outside.Count -eq 0) { $lines += '  none' }
  foreach ($s in $outside) {
    $found = @(Get-Names $s.Address)
    $label = '(no name)'
    if ($found.Count -gt 0) { $label = $found -join ', ' }
    $lines += ('  {0,-6} {1,-18} {2,-26} {3}:{4}  {5}  first {6} last {7}' -f $s.Pid, $s.Program, $s.Role, $s.Address, $s.Port, $label, (Format-Time $s.First), (Format-Time $s.Last))

    $where = "$($s.Program) ($($s.Role), pid $($s.Pid)) to $($s.Address):$($s.Port) [$label], first $(Format-Time $s.First) UTC"
    $known = @($KnownAddresses | Where-Object { $_.Address -eq $s.Address -and $_.Class -eq $s.Class })
    if ($known.Count -gt 0) { continue }
    if ($s.Class -eq 'app' -and -not $Updates) {
      $faults += "harvest.exe connected, and the ordinary build connects to nothing: $where"
      continue
    }
    $allowed = $GitHub
    $ports = @(443)
    if ($s.Class -eq 'webview') { $allowed = $Microsoft; $ports = @(80, 443) }
    $good = 0
    $bad = @()
    foreach ($n in $found) {
      if (Test-Under $n $allowed) { $good++ }
      elseif (-not (Test-Under $n $Carriers)) { $bad += $n }
    }
    if ($found.Count -eq 0) { $faults += "an address without a name, and not in the list of the script: $where" }
    elseif ($good -eq 0) { $faults += "a name that is not on the list: $where" }
    elseif ($bad.Count -gt 0) { $faults += "the address also carries the names $($bad -join ', ') that are not on the list: $where" }
    if ($ports -notcontains $s.Port) { $faults += "a port that is not expected ($($ports -join ' or ')): $where" }
    if ($s.Class -eq 'app' -and ($null -eq $state.screen -or $s.First -lt $state.screen)) { $faults += "harvest.exe connected before its first window: $where" }
  }
  $lines += ''
  $lines += 'UDP endpoints outside loopback (the remote cannot be read; the address is the local one):'
  if ($udp.Count -eq 0) { $lines += '  none' }
  foreach ($s in $udp) {
    $lines += ('  {0,-6} {1,-18} {2,-26} local {3}:{4}  first {5} last {6}' -f $s.Pid, $s.Program, $s.Role, $s.Address, $s.Port, (Format-Time $s.First), (Format-Time $s.Last))
    if ($s.Class -eq 'app') { $faults += "harvest.exe holds a UDP endpoint: $($s.Program) pid $($s.Pid) on $($s.Address):$($s.Port), first $(Format-Time $s.First) UTC" }
  }
  $lines += ''
  $lines += 'Loopback, apart (the test'' own debugging port and the like):'
  $apart = @($loopback) + @($udpLoopback)
  foreach ($s in @($apart | Sort-Object Pid, Port)) {
    $lines += ('  {0,-6} {1,-18} {2,-26} {3} {4}:{5}  first {6} last {7}' -f $s.Pid, $s.Program, $s.Role, $s.Protocol, $s.Address, $s.Port, (Format-Time $s.First), (Format-Time $s.Last))
  }
  $lines += ''
  foreach ($f in $faults) { $lines += "FAULT: $f" }
  if ($faults.Count -eq 0) { $lines += 'RESULT: no FAULT. Only what was seen above, once a second; see docs/measurements/network.md for what it cannot see.' }
  else { $lines += "RESULT: $($faults.Count) FAULT(s)." }
  return @{ Lines = $lines; Faults = $faults.Count }
}

New-Item -ItemType Directory -Force $Out | Out-Null
$state.start = [DateTime]::UtcNow
$crashed = ''
try {
  Invoke-Sample
  Set-Content -Path $ready -Value 'ready'
  while (-not (Test-Path $stop)) {
    Start-Sleep -Seconds 1
    Invoke-Sample
  }
  Invoke-Sample
} catch {
  $crashed = "$_"
}
$report = Get-Report $crashed
Set-Content -Path $reportFile -Value $report.Lines
if ($report.Faults -gt 0) { exit 1 }
exit 0
