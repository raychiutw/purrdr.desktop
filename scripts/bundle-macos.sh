#!/bin/sh
set -eu

if [ $# -ne 3 ]; then
  echo "用法:$0 <執行檔> <第三方授權清單> <輸出的 .tar.gz>" >&2
  exit 64
fi

root=$(cd "$(dirname "$0")/.." && pwd)
binary=$1
licenses=$2
archive=$3
version=$(cargo pkgid --manifest-path "$root/Cargo.toml" -p purrdr-desktop | sed 's/.*[#@]//')
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
contents="$stage/Purrdr.app/Contents"

mkdir -p "$contents/MacOS" "$contents/Resources" "$(dirname "$archive")"
cp "$root/packaging/Info.plist" "$contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$contents/Info.plist"
cp "$binary" "$contents/MacOS/purrdr-desktop"
cp "$licenses" "$contents/Resources/THIRD-PARTY-LICENSES.html"
codesign --force --sign - "$stage/Purrdr.app"
codesign --verify --strict "$stage/Purrdr.app"
tar -czf "$archive" -C "$stage" Purrdr.app
