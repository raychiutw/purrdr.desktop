#!/bin/bash
set -euo pipefail

if [ $# -ne 1 ]; then
  echo "用法:$0 <.deb>(在乾淨的 Ubuntu 容器裡用 root 執行)" >&2
  exit 64
fi
if [ ! -f /.dockerenv ] || [ "$(id -u)" -ne 0 ]; then
  echo "會安裝和移除套件,只能在拋棄式的容器裡用 root 執行" >&2
  exit 64
fi

root=$(cd "$(dirname "$0")/.." && pwd)
package=$(realpath "$1")
version=$("$root/scripts/version.sh")
program=/usr/lib/purrdr-desktop/purrdr-desktop
work=$(mktemp -d)
pid=""
export DEBIAN_FRONTEND=noninteractive

fail() {
  echo "沒通過:$1" >&2
  [ ! -f "$work/output.txt" ] || cat "$work/output.txt" >&2
  exit 1
}

wait_for() {
  local tries=60
  until "$@"; do
    tries=$((tries - 1))
    [ "$tries" -gt 0 ] || return 1
    sleep 1
  done
}

opens_links() {
  runuser -u someone -- env HOME="$home" xdg-mime query default x-scheme-handler/purrdr
}

echo "== 只裝必要的相依套件"
apt-get update -qq
apt-get install -y -qq --no-install-recommends "$package" >/dev/null
[ "$(dpkg-query -W -f '${Version}' purrdr-desktop)" = "$version" ] || fail "版號不是 $version"
if ldd "$program" | grep "not found"; then
  fail "缺少連結的程式庫"
fi
known=$(ldconfig -p)
grep -aoE 'lib[A-Za-z0-9_+-]+\.so\.[0-9]+' "$program" | sort -u | while read -r library; do
  grep -qF "$library " <<<"$known" || fail "缺少執行時載入的 $library"
done
[ "$(readlink -f /usr/bin/purrdr-desktop)" = "$program" ] || fail "指令沒有指到程式"
[ -s /usr/lib/purrdr-desktop/THIRD-PARTY-LICENSES.html ] || fail "沒有第三方授權清單"
[ -s /usr/share/applications/purrdr-desktop.desktop ] || fail "應用程式選單裡沒有 Purrdr"
[ -s /usr/share/icons/hicolor/48x48/apps/purrdr-desktop.png ] || fail "沒有圖示"
files=$(dpkg-query -L purrdr-desktop | while read -r file; do [ -d "$file" ] || echo "$file"; done)

echo "== 開啟(虛擬螢幕,用處理器模擬 Vulkan)"
apt-get install -y -qq --no-install-recommends \
  mesa-vulkan-drivers xvfb xdotool x11-utils \
  desktop-file-utils xdg-utils >/dev/null
useradd --create-home someone
home=/home/someone
[ "$(opens_links)" = purrdr-desktop.desktop ] || fail "沒有登記 purrdr 連結"
settings=$home/.config/purrdr-desktop/settings.json
display=:99
runuser -u someone -- Xvfb "$display" -screen 0 1280x800x24 -nolisten tcp &
wait_for test -S "/tmp/.X11-unix/X${display#:}" || fail "虛擬螢幕沒有開啟"
touch "$work/output.txt"
runuser -u someone -- env -u WAYLAND_DISPLAY HOME="$home" DISPLAY="$display" purrdr-desktop \
  >"$work/output.txt" 2>&1 &
opened=$!

is_running() {
  pid=$(pgrep -u someone -f purrdr-desktop | head -n 1)
  [ -n "$pid" ]
}

has_window() {
  kill -0 "$pid" 2>/dev/null || fail "程式開啟後自己結束了"
  window=$(DISPLAY="$display" xdotool search --onlyvisible --name '^Purrdr$' 2>/dev/null | head -n 1)
  [ -n "$window" ]
}

sidebar_is_hidden() {
  grep -q '"sidebar_hidden": *true' "$settings" 2>/dev/null
}

takes_keys() {
  kill -0 "$pid" 2>/dev/null || fail "程式開啟後自己結束了"
  sidebar_is_hidden && return
  DISPLAY="$display" xdotool key ctrl+shift+b
  sleep 1
  sidebar_is_hidden
}

has_ended() {
  ! kill -0 "$pid" 2>/dev/null
}

wait_for is_running || fail "程式沒有開啟"
wait_for has_window || fail "程式開著但沒有視窗"
DISPLAY="$display" xwininfo -id "$window" | grep -E 'Width|Height|Map State'
DISPLAY="$display" xprop -id "$window" WM_CLASS WM_NAME
echo "視窗出現了"

echo "== 關閉主視窗(這裡沒有系統匣,應該直接結束)"
DISPLAY="$display" xdotool windowfocus --sync "$window"
wait_for takes_keys || fail "主視窗收不到按鍵"
DISPLAY="$display" xdotool key ctrl+shift+w
wait_for has_ended || fail "沒有系統匣時,關閉主視窗後程式沒有結束"
wait "$opened" || fail "關閉主視窗時程式沒有正常結束"

echo "== 移除"
apt-get remove -y -qq purrdr-desktop >/dev/null
while read -r file; do
  [ ! -e "$file" ] || fail "$file 還在"
done <<<"$files"
[ -z "$(opens_links)" ] || fail "移除後還登記著 purrdr 連結"
echo "通過:$(basename "$package")"
