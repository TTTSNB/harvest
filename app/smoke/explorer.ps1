# The folders that Explorer's windows show, one JSON object to a line: the path (as the shell gives it)
# and the address of the window. With -Close, the windows of that folder are closed after they are read.
param([string]$Close)
$ErrorActionPreference = 'Stop'
$shell = New-Object -ComObject Shell.Application
foreach ($window in @($shell.Windows())) {
  $path = $null
  $url = $null
  try { $path = $window.Document.Folder.Self.Path } catch { }
  try { $url = $window.LocationURL } catch { }
  [pscustomobject]@{ path = $path; url = $url } | ConvertTo-Json -Compress
  if ($Close -and $path -and ($path -eq $Close)) { $window.Quit() }
}
