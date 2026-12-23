#!/usr/bin/env bash
# Which network crates the Windows build may hold (docs/specs/W1-updater.md section 4).
# This is the one place; other specs point here.
set -euo pipefail
cd "$(dirname "$0")/.."

names='attohttpc|curl|curl-sys|h2|h3|hyper|isahc|minreq|native-tls|openssl|openssl-sys|oxhttp|quinn|reqwest|rustls|schannel|surf|tauri-plugin-http|tauri-plugin-updater|tungstenite|ureq'
failed=0

check() { # <package> <exactly these, sorted, space between>
  local tree found
  # On its own line, so that a cargo that fails stops the script.
  tree=$(cargo tree --locked -p "$1" -e normal --prefix none --target x86_64-pc-windows-msvc)
  found=$(printf '%s\n' "$tree" | tr -d '\r' | awk '{print $1}' | { grep -xE "$names" || true; } | sort -u | paste -sd ' ' -)
  if [ "$found" = "$2" ]; then
    echo "$1: ${found:-no network crate}"
  else
    echo "$1: found '${found}', allowed exactly '$2'" >&2
    failed=1
  fi
}

check harvest-core ''
# The app gets 'native-tls schannel ureq' when it takes in harvest-update (Part B changes this line).
check harvest-app ''
# Also proves that the list above finds what is there.
check harvest-update 'native-tls schannel ureq'
exit "$failed"
