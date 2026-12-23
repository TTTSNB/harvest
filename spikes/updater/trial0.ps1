param([Parameter(Mandatory)][ValidateSet('0a', '0b')]$Trial)
. "$PSScriptRoot\lib.ps1"
if ($Trial -eq '0a') {
  $names = 'attohttpc curl curl-sys h2 h3 hyper isahc minreq native-tls openssl openssl-sys oxhttp quinn reqwest rustls schannel surf tauri-plugin-http tauri-plugin-updater tungstenite ureq' -split ' '
  $tree = cargo tree --locked --manifest-path "$PSScriptRoot\Cargo.toml" -e normal --prefix none --target x86_64-pc-windows-msvc
  $network = ($tree | ForEach-Object { ($_ -split ' ')[0] } | Where-Object { $names -contains $_ } | Sort-Object -Unique) -join ' '
  Result '0a' ((Test-Path $probe) -and $network -eq 'native-tls schannel ureq') "built: $(Test-Path $probe); network crates: $network"
  exit [int][bool]$failed
}
$tag = 'https://github.com/cli/cli/releases/download/v2.108.0'
$latest = 'https://github.com/cli/cli/releases/latest/download'
$files = @(
  @{ url = "$tag/gh_2.108.0_checksums.txt"; size = 1971; sha = '4fd0bf8b248d6a2c9f8a2701af24241e577d0995c5bba6cdcc2e4cf81ed13cac' }
  @{ url = "$latest/gh_2.108.0_checksums.txt"; size = 1971; sha = '4fd0bf8b248d6a2c9f8a2701af24241e577d0995c5bba6cdcc2e4cf81ed13cac' }
  @{ url = "$tag/gh_2.108.0_windows_amd64.msi"; size = 15667200; sha = '1b2c948f86d2735862ba60198e206139b8e1ddfe26e88f14d8278da8495dfa5c' }
)
$seen = @()
foreach ($file in $files) {
  $name = $file.url -replace '^.*/releases/', ''
  Write-Host "exact limit: $name"
  $out = & $probe fetch $file.url $file.size "$env:RUNNER_TEMP\got" | Out-String; $code = $LASTEXITCODE
  Write-Host $out
  $right = $code -eq 0 -and (Get-FileHash "$env:RUNNER_TEMP\got").Hash -eq $file.sha
  Write-Host "one byte too small: $name"
  $out = & $probe fetch $file.url ($file.size - 1) "$env:RUNNER_TEMP\got2" | Out-String
  Write-Host $out
  $stopped = $LASTEXITCODE -ne 0 -and $out -match 'too big'
  $seen += "${name}: bytes right=$right, short limit stops=$stopped"
  if (-not ($right -and $stopped)) { $bad = $true }
}
$refused = @()
foreach ($url in 'http://github.com/cli/cli', 'https://github.com.example.com/x', 'https://examplegithubusercontent.com/x', 'https://github.com:8443/x', 'https://127.0.0.1/x') {
  $out = & $probe fetch $url 10 "$env:RUNNER_TEMP\got3" | Out-String
  Write-Host "$url -> $($out.Trim())"
  if ($LASTEXITCODE -eq 0 -or $out -notmatch 'wrong address') { $bad = $true } else { $refused += $url }
}
$global:LASTEXITCODE = 0
Result '0b' (-not $bad) "$($seen -join '; '); $($refused.Count) of 5 wrong addresses refused before connecting"
exit [int][bool]$failed
