# Watches what the running HARVEST connects to, once a second, until the file `stop` appears in -Out.
# Started and stopped by windows.ps1 (also when the test fails). What it can and cannot see: docs/measurements/network.md.
# Writes -Out\network-report.txt, and ends with exit code 1 if there is one FAULT line in it.
# -Updates: the build has updates on, so harvest.exe may reach GitHub's names (and only after its first window).
# -Folder: where the program is installed; only a harvest.exe from there starts the watch.
# -SelfTest: runs the rule that picks the processes, on invented lists, with no Windows call; windows.ps1 runs it first.
param([string]$Out, [string]$Folder = "$env:LOCALAPPDATA\HARVEST", [switch]$Updates, [switch]$SelfTest)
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
# A range of addresses that is allowed whatever the DNS cache says (an address without a name is a FAULT otherwise).
# Add an entry only with its reason and its source. Every use of one is printed, with the name if there was one.
$KnownAddresses = @(
  @{
    Range = '150.171.0.0/16'; Class = 'webview'; Ports = @(443)
    Why = 'Microsoft Corporation (NetName MSFT, a direct allocation). Seen: the web view''s network service at 150.171.22.17:443 with no name in the DNS client cache, and the same range for crl.microsoft.com (150.171.109.145) in the same log. Source: the ARIN register, https://rdap.arin.net/registry/ip/150.171.22.17 (checked 2026-12-25; RIPEstat shows the same record). Microsoft''s own published lists (the Microsoft 365 endpoints list) do not hold this address'
  }
  @{
    Range = '52.122.0.0/15'; Class = 'webview'; Ports = @(443)
    Why = 'Microsoft Corporation (NetName MSFT, 52.120.0.0 to 52.123.255.255, a direct allocation: https://rdap.arin.net/registry/ip/52.123.251.194), and this part is in the list Microsoft publishes of its own services (https://endpoints.office.com/endpoints/worldwide, entries 11 and 12), so no address a customer can rent. Seen: 52.123.251.194:443 for one second at a start, no name in the DNS client cache (run 51851614210). Checked 2026-12-25. Not the whole allocation: only what that list holds'
  }
)

$stop = "$Out\stop"
$ready = "$Out\ready"
$reportFile = "$Out\network-report.txt"

$processes = @{}   # process id -> what it is, first and last time seen
$sightings = @{}   # process id|protocol|address|port -> one connection (or UDP endpoint), first and last time seen
$names = @{}       # address -> the names the DNS cache gave it
$aliases = @{}     # name -> the names that point at it (CNAME)
$state = @{ listenBefore = @(); listenAfter = @(); samples = 0; app = 0; webview = 0; failures = 0; firstFailure = ''; screen = $null; dns = '' }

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

# Which processes are HARVEST's: the rule that decides what is watched, with no Windows call in it (-SelfTest).
# A process is (id, creation time), never the id alone: Windows uses an id again after its process ended, and old
# programs then name it as their parent. So a child counts only if it was created at or after its parent.
# The roots are the harvest.exe of the install folder. The web view's processes whose folder is HARVEST's count too, as
# they can outlive their parent; the web views of other programs and the test's own node.exe and pwsh.exe do not.
function Get-Tree($all, $folder) {
  $tree = @{}
  foreach ($p in $all) {
    if ($p.Name -eq 'harvest.exe' -and "$($p.ExecutablePath)" -like "$folder\*") { $tree[[int]$p.ProcessId] = $p }
  }
  $grew = $true
  while ($grew) {
    $grew = $false
    foreach ($p in $all) {
      $id = [int]$p.ProcessId
      if ($tree.ContainsKey($id)) { continue }
      $parent = [int]$p.ParentProcessId
      if ($tree.ContainsKey($parent) -and $tree[$parent].CreationDate -le $p.CreationDate) { $tree[$id] = $p; $grew = $true }
    }
  }
  foreach ($p in $all) {
    if ($p.Name -eq 'msedgewebview2.exe' -and $p.CommandLine -like '*io.github.tttsnb.harvest*') { $tree[[int]$p.ProcessId] = $p }
  }
  $mine = @{}
  foreach ($id in $tree.Keys) {
    $p = $tree[$id]
    $class = 'app'
    if ($p.Name -eq 'msedgewebview2.exe') { $class = 'webview' }
    $mine[$id] = [pscustomobject]@{ Pid = $id; Class = $class; Program = $p.Name; Role = (Get-Role $p); Key = "$id@$($p.CreationDate.Ticks)" }
  }
  return $mine
}

function Add-Sighting($process, $protocol, $address, $port, $now, $tcpState) {
  $key = "$($process.Key)|$protocol|$address|$port"
  if (-not $sightings.ContainsKey($key)) {
    $sightings[$key] = [pscustomobject]@{
      Pid = $process.Pid; Class = $process.Class; Program = $process.Program; Role = $process.Role
      Protocol = $protocol; Address = $address; Port = $port; First = $now; Last = $now; States = @{}
    }
  }
  $sightings[$key].Last = $now
  $sightings[$key].States[$tcpState] = $true
}

function ConvertTo-Number($address) {
  $parsed = $null
  if (-not [System.Net.IPAddress]::TryParse($address, [ref]$parsed)) { return -1 }
  if ($parsed.AddressFamily -ne [System.Net.Sockets.AddressFamily]::InterNetwork) { return -1 }
  $b = $parsed.GetAddressBytes()
  return ([long]$b[0] * 16777216) + ([long]$b[1] * 65536) + ([long]$b[2] * 256) + [long]$b[3]
}

# IPv4 only; an IPv6 address is never in a range.
function Test-Cidr($address, $cidr) {
  $parts = $cidr -split '/'
  $a = ConvertTo-Number $address
  $n = ConvertTo-Number $parts[0]
  if ($a -lt 0 -or $n -lt 0) { return $false }
  $size = [math]::Pow(2, 32 - [int]$parts[1])
  return ([math]::Floor($a / $size) -eq [math]::Floor($n / $size))
}

function Get-Listeners80 {
  $found = @()
  try {
    foreach ($c in @(Get-NetTCPConnection -State Listen -LocalPort 80 -ErrorAction SilentlyContinue)) {
      $owner = Get-Process -Id ([int]$c.OwningProcess) -ErrorAction SilentlyContinue
      $found += "$($c.LocalAddress):80 pid $($c.OwningProcess) $(if ($owner) { $owner.ProcessName } else { '(gone)' })"
    }
  } catch { $found += "could not be read: $_" }
  return $found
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
  $mine = Get-Tree @(Get-CimInstance Win32_Process) $Folder
  foreach ($process in $mine.Values) {
    if ($process.Class -eq 'webview') { $state.webview++ } else { $state.app++ }
    if ($processes.ContainsKey($process.Key)) { $processes[$process.Key].Last = $now }
    else { $processes[$process.Key] = [pscustomobject]@{ Pid = $process.Pid; Program = $process.Program; Role = $process.Role; First = $now; Last = $now } }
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
    Add-Sighting $mine[$id] 'tcp' $remote ([int]$c.RemotePort) $now "$($c.State)"
  }
  # A UDP endpoint has no remote address to read: what is noted is the local one.
  foreach ($u in @(Get-NetUDPEndpoint)) {
    $id = [int]$u.OwningProcess
    if (-not $mine.ContainsKey($id)) { continue }
    Add-Sighting $mine[$id] 'udp' (Get-Address $u.LocalAddress) ([int]$u.LocalPort) $now 'endpoint'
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
  $byAddress = @()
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
    $lines += ('  {0,-6} {1,-18} {2,-26} {3}:{4}  {5}  {6}  first {7} last {8}' -f $s.Pid, $s.Program, $s.Role, $s.Address, $s.Port, $label, (($s.States.Keys | Sort-Object) -join '/'), (Format-Time $s.First), (Format-Time $s.Last))

    $where = "$($s.Program) ($($s.Role), pid $($s.Pid)) to $($s.Address):$($s.Port) [$label], first $(Format-Time $s.First) UTC"
    $known = @($KnownAddresses | Where-Object { $_.Class -eq $s.Class -and $_.Ports -contains $s.Port -and (Test-Cidr $s.Address $_.Range) })
    if ($known.Count -gt 0) {
      $byAddress += "${where}: only by the range $($known[0].Range)"
      continue
    }
    if ($s.Class -eq 'app' -and -not $Updates) {
      $faults += "harvest.exe connected, and a build with updates off connects to nothing: $where"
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
  $lines += 'Allowed only because its address is in $KnownAddresses of the script, whatever its name (a name in the DNS cache would make the entry unnecessary):'
  if ($byAddress.Count -eq 0) { $lines += '  none' }
  foreach ($b in $byAddress) { $lines += "  $b" }
  $lines += ''
  $lines += 'UDP endpoints outside loopback (the remote cannot be read; the address is the local one):'
  if ($udp.Count -eq 0) { $lines += '  none' }
  foreach ($s in $udp) {
    $lines += ('  {0,-6} {1,-18} {2,-26} local {3}:{4}  first {5} last {6}' -f $s.Pid, $s.Program, $s.Role, $s.Address, $s.Port, (Format-Time $s.First), (Format-Time $s.Last))
    if ($s.Class -eq 'app') { $faults += "harvest.exe holds a UDP endpoint: $($s.Program) pid $($s.Pid) on $($s.Address):$($s.Port), first $(Format-Time $s.First) UTC" }
  }
  $lines += ''
  $lines += 'Loopback, apart (the test''s own debugging port, and the page''s own address ::1:80):'
  $apart = @($loopback) + @($udpLoopback)
  foreach ($s in @($apart | Sort-Object Pid, Port)) {
    $lines += ('  {0,-6} {1,-18} {2,-26} {3} {4}:{5}  {6}  first {7} last {8}' -f $s.Pid, $s.Program, $s.Role, $s.Protocol, $s.Address, $s.Port, (($s.States.Keys | Sort-Object) -join '/'), (Format-Time $s.First), (Format-Time $s.Last))
  }
  # The web view opens a connection to ::1:80, the address of its own page (docs/measurements/network.md): who could answer.
  $lines += ''
  $lines += "Listening on loopback port 80, before the watch: $(if ($state.listenBefore.Count -gt 0) { $state.listenBefore -join '; ' } else { 'nothing' })"
  $lines += "Listening on port 80, after the watch: $(if ($state.listenAfter.Count -gt 0) { $state.listenAfter -join '; ' } else { 'nothing' })"
  $lines += ''
  foreach ($f in $faults) { $lines += "FAULT: $f" }
  if ($faults.Count -eq 0) { $lines += 'RESULT: no FAULT. Only what was seen above, once a second; see docs/measurements/network.md for what it cannot see.' }
  else { $lines += "RESULT: $($faults.Count) FAULT(s)." }
  return @{ Lines = $lines; Faults = $faults.Count }
}

# The rule that picks the processes, on invented lists. A reused id: the machine's old programs name the id of the
# harvest.exe of now as their parent, and they were created before it.
function Test-Rules {
  $failed = @()
  $folder = 'C:\Users\x\AppData\Local\HARVEST'
  $t0 = [DateTime]'2026-01-01T10:00:00'
  $own = '--user-data-dir=C:\Users\x\AppData\Local\io.github.tttsnb.harvest\EBWebView'
  function Fake($id, $parent, $name, $seconds, $path, $line) {
    return [pscustomobject]@{ ProcessId = $id; ParentProcessId = $parent; Name = $name; CreationDate = $t0.AddSeconds($seconds); ExecutablePath = $path; CommandLine = $line }
  }
  $list = @(
    (Fake 40 1 'pwsh.exe' 40 'C:\pwsh.exe' 'pwsh.exe windows.ps1'),
    (Fake 50 40 'node.exe' 50 'C:\node.exe' 'node walk.mjs'),
    (Fake 100 50 'harvest.exe' 60 "$folder\harvest.exe" 'harvest.exe'),
    (Fake 200 100 'msedgewebview2.exe' 61 'C:\wv\msedgewebview2.exe' "msedgewebview2.exe $own --embedded-browser-webview=1"),
    (Fake 300 200 'msedgewebview2.exe' 62 'C:\wv\msedgewebview2.exe' "msedgewebview2.exe --type=renderer $own"),
    (Fake 301 200 'msedgewebview2.exe' 62 'C:\wv\msedgewebview2.exe' "msedgewebview2.exe --type=utility --utility-sub-type=network.mojom.NetworkService $own"),
    (Fake 302 301 'msedgewebview2.exe' 63 'C:\wv\msedgewebview2.exe' "msedgewebview2.exe --type=utility $own"),
    (Fake 400 100 'svchost.exe' (-3600) 'C:\Windows\svchost.exe' 'svchost.exe -k x'),
    (Fake 410 400 'lsass.exe' (-3590) 'C:\Windows\lsass.exe' 'lsass.exe'),
    (Fake 420 100 'Runner.Worker.exe' (-100) 'C:\r\Runner.Worker.exe' 'Runner.Worker.exe'),
    (Fake 430 100 'node.exe' (-5) 'C:\node.exe' 'node.exe other.js'),
    (Fake 500 99999 'msedgewebview2.exe' 30 'C:\wv\msedgewebview2.exe' "msedgewebview2.exe --type=gpu-process $own"),
    (Fake 700 900 'msedgewebview2.exe' 10 'C:\wv\msedgewebview2.exe' 'msedgewebview2.exe --user-data-dir=C:\Users\x\AppData\Local\other.app\EBWebView'),
    (Fake 900 1 'other.exe' 5 'C:\other.exe' 'other.exe'),
    (Fake 800 1 'harvest.exe' 5 'C:\build\target\release\harvest.exe' 'harvest.exe'),
    (Fake 810 800 'msedgewebview2.exe' 6 'C:\wv\msedgewebview2.exe' 'msedgewebview2.exe --user-data-dir=C:\build\wv\EBWebView')
  )
  $tree = Get-Tree $list $folder
  $got = (@($tree.Keys | Sort-Object) -join ',')
  $want = '100,200,300,301,302,500'
  if ($got -ne $want) { $failed += "the tree is [$got], not [$want]" }
  if ($tree.ContainsKey(100) -and $tree[100].Class -ne 'app') { $failed += 'harvest.exe is not of the class app' }
  if ($tree.ContainsKey(301) -and $tree[301].Role -ne 'utility/network.mojom.NetworkService') { $failed += "the role of the network service is $($tree[301].Role)" }
  if ($tree.ContainsKey(200) -and $tree[200].Role -ne 'browser') { $failed += "the role of the browser is $($tree[200].Role)" }
  if ($tree.ContainsKey(302) -and $tree[302].Class -ne 'webview') { $failed += 'a grandchild web view process is not of the class webview' }
  if ($tree.Count -gt 0 -and $tree[100].Key -eq (Get-Tree @((Fake 100 50 'harvest.exe' 61 "$folder\harvest.exe" 'harvest.exe')) $folder)[100].Key) { $failed += 'one id with two creation times has one key' }
  if ((Get-Tree @() $folder).Count -ne 0) { $failed += 'an empty list has a tree' }
  foreach ($case in @(@('150.171.22.17', '150.171.0.0/16', $true), @('150.172.0.1', '150.171.0.0/16', $false), @('150.170.255.255', '150.171.0.0/16', $false),
      @('::1', '150.171.0.0/16', $false), @('10.0.0.1', '10.0.0.1/32', $true), @('10.0.0.2', '10.0.0.1/32', $false), @('a name', '10.0.0.0/8', $false))) {
    if ((Test-Cidr $case[0] $case[1]) -ne $case[2]) { $failed += "$($case[0]) in $($case[1]) is not $($case[2])" }
  }
  if (-not (Test-Loopback '::1') -or -not (Test-Loopback '127.0.0.1') -or (Test-Loopback '150.171.22.17')) { $failed += 'loopback is not told apart' }
  foreach ($f in $failed) { Write-Host "SELF-TEST FAILED: $f" }
  return $failed.Count
}

if ($SelfTest) {
  $bad = Test-Rules
  if ($bad -eq 0) { Write-Host 'ok  network.ps1 self-test' }
  exit ([int]($bad -gt 0))
}
if (-not $Out) { throw 'network.ps1: -Out is needed' }

New-Item -ItemType Directory -Force $Out | Out-Null
$state.start = [DateTime]::UtcNow
$state.listenBefore = @(Get-Listeners80)
$crashed = ''
try {
  Invoke-Sample
  Set-Content -Path $ready -Value 'ready'
  # A name is in the DNS cache for a while only, and a web view asks at its start: four samples a second, for 20 s
  # after a new process of HARVEST's appears.
  $known = $processes.Count
  $fastUntil = [DateTime]::UtcNow.AddSeconds(20)
  while (-not (Test-Path $stop)) {
    if ([DateTime]::UtcNow -lt $fastUntil) { Start-Sleep -Milliseconds 250 } else { Start-Sleep -Seconds 1 }
    Invoke-Sample
    if ($processes.Count -gt $known) { $known = $processes.Count; $fastUntil = [DateTime]::UtcNow.AddSeconds(20) }
  }
  Invoke-Sample
} catch {
  $crashed = "$_"
}
$state.listenAfter = @(Get-Listeners80)
$report = Get-Report $crashed
Set-Content -Path $reportFile -Value $report.Lines
if ($report.Faults -gt 0) { exit 1 }
exit 0
