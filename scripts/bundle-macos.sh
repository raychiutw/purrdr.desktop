#!/bin/sh
set -eu

if [ $# -ne 3 ]; then
  echo "用法:$0 <執行檔> <第三方授權清單> <輸出的 .dmg>" >&2
  exit 64
fi

root=$(cd "$(dirname "$0")/.." && pwd)
binary=$1
licenses=$2
image=$3
version=$("$root/scripts/version.sh")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
stage="$work/Purrdr"
contents="$stage/Purrdr.app/Contents"

mkdir -p "$contents/MacOS" "$contents/Resources" "$(dirname "$image")"
cp "$root/packaging/Info.plist" "$contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$contents/Info.plist"
cp "$binary" "$contents/MacOS/purrdr-desktop"
cp "$root/packaging/icons/purrdr.icns" "$contents/Resources/Purrdr.icns"
cp "$licenses" "$contents/Resources/THIRD-PARTY-LICENSES.html"
codesign --force --sign - "$stage/Purrdr.app"
codesign --verify --strict "$stage/Purrdr.app"
ln -s /Applications "$stage/Applications"

rm -f "$image"
hdiutil create -quiet -srcfolder "$stage" -volname Purrdr -fs HFS+ -format UDZO "$image"
hdiutil verify -quiet "$image"
