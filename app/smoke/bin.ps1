# The Recycle Bin of the user who runs this, one name to a line, as a person sees it. With -Restore NAME
# that one file is put back where it came from. A failure says what was missing, never a file's content.
param([string]$Restore)
$ErrorActionPreference = 'Stop'
$bin = (New-Object -ComObject Shell.Application).NameSpace(10)
foreach ($item in @($bin.Items())) {
  # The name may or may not carry the extension, whatever the folder options say: the path always does.
  $extension = [IO.Path]::GetExtension($item.Path)
  $name = $item.Name
  if ($extension -and -not $name.EndsWith($extension, [StringComparison]::OrdinalIgnoreCase)) { $name = "$name$extension" }
  if (-not $Restore) { Write-Output $name; continue }
  if ($name -ne $Restore) { continue }
  $verb = @($item.Verbs()) | Where-Object { $_.Name.Replace('&', '') -match 'Restore|Undelete' } | Select-Object -First 1
  if (-not $verb) { throw 'bin: the item has no verb to restore it' }
  $verb.DoIt()
  Write-Host 'bin: restored'
  return
}
if ($Restore) { throw 'bin: that file is not in the Recycle Bin' }
