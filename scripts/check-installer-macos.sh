#!/bin/sh
set -eu

if [ $# -ne 2 ]; then
  echo "用法:$0 <.dmg> <arm64 或 x86_64>" >&2
  exit 64
fi

root=$(cd "$(dirname "$0")/.." && pwd)
image=$1
architecture=$2
version=$("$root/scripts/version.sh")
work=$(mktemp -d)
work=$(cd "$work" && pwd -P)
volume="$work/volume"
app="$work/Applications/Purrdr.app"
program="$app/Contents/MacOS/purrdr-desktop"
home="$work/home"
pid=""

fail() {
  echo "沒通過:$1" >&2
  exit 1
}

clean_up() {
  status=$?
  if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
    kill -KILL "$pid"
  fi
  if [ -d "$volume/Purrdr.app" ]; then
    hdiutil detach -quiet -force "$volume"
  fi
  if [ "$status" -ne 0 ] && [ -f "$work/output.txt" ]; then
    cat "$work/output.txt" >&2
  fi
  rm -rf "$work"
  exit "$status"
}
trap clean_up EXIT

plist() {
  plutil -extract "$1" raw -o - "$app/Contents/Info.plist"
}

windows() {
  osascript -l JavaScript - "$1" <<'SCRIPT'
ObjC.import("CoreGraphics");
function run([pid]) {
  const shown = $.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, $.kCGNullWindowID);
  return ObjC.deepUnwrap(ObjC.castRefToObject(shown)).filter(
    (window) =>
      window.kCGWindowOwnerPID === Number(pid) &&
      window.kCGWindowLayer === 0 &&
      window.kCGWindowBounds.Width > 300 &&
      window.kCGWindowBounds.Height > 200,
  ).length;
}
SCRIPT
}

wait_for() {
  tries=60
  until "$@"; do
    tries=$((tries - 1))
    [ "$tries" -gt 0 ] || return 1
    sleep 1
  done
}

is_running() {
  pid=$(pgrep -f "^$program" | head -n 1)
  [ -n "$pid" ]
}

has_window() {
  kill -0 "$pid" 2>/dev/null || fail "程式開啟後自己結束了"
  [ "$(windows "$pid")" -gt 0 ]
}

has_ended() {
  ! kill -0 "$pid" 2>/dev/null
}

echo "== 安裝"
mkdir -p "$volume" "$work/Applications" "$home"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$volume" "$image" || fail "映像檔打不開"
[ "$(readlink "$volume/Applications")" = /Applications ] || fail "映像檔裡沒有「應用程式」的捷徑"
ditto "$volume/Purrdr.app" "$app"
hdiutil detach -quiet "$volume"

codesign --verify --strict "$app" || fail "簽章不完整"
[ "$(plist CFBundleShortVersionString)" = "$version" ] || fail "版號不是 $version"
[ "$(lipo -archs "$program")" = "$architecture" ] || fail "處理器不是 $architecture"
[ -s "$app/Contents/Resources/$(plist CFBundleIconFile).icns" ] || fail "沒有圖示"
[ "$(plist CFBundleURLTypes.0.CFBundleURLSchemes.0)" = purrdr ] || fail "沒有登記 purrdr 連結"
[ -s "$app/Contents/Resources/THIRD-PARTY-LICENSES.html" ] || fail "沒有第三方授權清單"

echo "== 開啟"
open -n -a "$app" --env "HOME=$home" --stdout "$work/output.txt" --stderr "$work/output.txt"
wait_for is_running || fail "程式沒有開啟"
wait_for has_window || fail "程式開著但沒有視窗"
echo "視窗出現了"

echo "== 結束"
kill -TERM "$pid"
wait_for has_ended || fail "程式沒有結束"

echo "== 移除"
rm -rf "$app"
[ ! -e "$app" ] || fail "程式還在"
echo "通過:$(basename "$image")"
