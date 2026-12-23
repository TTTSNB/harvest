#!/usr/bin/env bash
# `build.sh <none|tesseract|paddle>`: a clean release build with only that engine, timed.
# A build that fails is recorded and still exits 0. BUILD_NOTE, if set, is kept with the result.
# What an earlier run left is moved aside, not deleted: the build is as clean, and the old
# directories (under the ignored target/ and cache/) can be removed by hand.
set -u
cd "$(dirname "$0")/.." || exit 1

name=${1:-}
case "$name" in
  none) features=() ;;
  tesseract | paddle) features=(--features "$name") ;;
  *) echo "usage: build.sh <none|tesseract|paddle>" >&2; exit 2 ;;
esac
case "$(uname -s)" in
  Darwin) system=mac; exe="target/$name/release/ocr" ;;
  MINGW* | MSYS* | CYGWIN*) system=windows; exe="target/$name/release/ocr.exe" ;;
  *) system=linux; exe="target/$name/release/ocr" ;;
esac

start=$(date +%s)
aside() {
  if [ -e "$1" ]; then mv "$1" "$1.old-$start-$$" || exit 1; fi
}
aside "target/$name"
# Tesseract and Leptonica are kept compiled here, so a clean build must start without them.
if [ "$name" = tesseract ]; then aside cache/tesseract; fi

start=$(date +%s)
if cargo build --release --locked -p ocr --target-dir "target/$name" ${features[@]+"${features[@]}"}; then
  success=true
else
  success=false
fi
seconds=$(($(date +%s) - start))
bytes=0
if [ "$success" = true ]; then bytes=$(($(wc -c < "$exe"))); fi

mkdir -p results
note=$(printf '%s' "${BUILD_NOTE:-}" | tr -cd 'A-Za-z0-9 .,;:()_-')
printf '{"name": "%s", "system": "%s", "success": %s, "seconds": %d, "program_bytes": %d, "note": "%s"}\n' \
  "$name" "$system" "$success" "$seconds" "$bytes" "$note" > "results/s3-build-$name-$system.json"
cat "results/s3-build-$name-$system.json"
