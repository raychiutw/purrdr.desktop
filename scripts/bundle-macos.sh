#!/bin/sh
set -eu

if [ $# -ne 2 ]; then
  echo "用法:$0 <執行檔> <輸出的 .tar.gz>" >&2
  exit 64
fi

root=$(cd "$(dirname "$0")/.." && pwd)
binary=$1
archive=$2
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="$stage/Purrdr Desktop Validation.app"

mkdir -p "$app/Contents/MacOS" "$(dirname "$archive")"
cp "$root/packaging/Info.plist" "$app/Contents/Info.plist"
cp "$binary" "$app/Contents/MacOS/purrdr-desktop-validation"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
tar -czf "$archive" -C "$stage" "Purrdr Desktop Validation.app"
