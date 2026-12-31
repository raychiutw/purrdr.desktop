#!/bin/bash
set -euo pipefail

if [ $# -ne 3 ]; then
  echo "用法:$0 <執行檔> <第三方授權清單> <輸出的 .deb>" >&2
  exit 64
fi

root=$(cd "$(dirname "$0")/.." && pwd)
binary=$(realpath "$1")
licenses=$(realpath "$2")
package=$(realpath -m "$3")
version=$("$root/scripts/version.sh")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
stage="$work/stage"
library="$stage/usr/lib/purrdr-desktop"

linked_packages() {
  mkdir -p "$work/debian"
  touch "$work/debian/control"
  (cd "$work" && dpkg-shlibdeps -O "$binary") | sed 's/^shlibs:Depends=//; s/, /\n/g'
}

linked_libraries() {
  objdump -p "$binary" | awk '$1 == "NEEDED" { print $2 }' | sort -u
}

mentioned_libraries() {
  grep -aoE 'lib[A-Za-z0-9_+-]+\.so\.[0-9]+' "$binary" | sort -u
}

loaded_packages() {
  local library_name owner
  comm -13 <(linked_libraries) <(mentioned_libraries) | while read -r library_name; do
    owner=$(dpkg-query -S "/usr/lib/x86_64-linux-gnu/$library_name" | cut -d: -f1)
    echo "執行時載入 $library_name:$owner" >&2
    echo "$owner"
  done
}

linked=$(linked_packages)
loaded=$(loaded_packages)
linked_names=$(cut -d' ' -f1 <<<"$linked" | sort -u)
only_loaded=$(comm -13 <(echo "$linked_names") <(sort -u <<<"$loaded"))
depends=$(printf '%s\n%s\n' "$linked" "$only_loaded" | sed '/^$/d' | paste -sd, | sed 's/,/, /g')

install -Dm755 "$binary" "$library/purrdr-desktop"
install -Dm644 "$licenses" "$library/THIRD-PARTY-LICENSES.html"
install -Dm644 "$root/packaging/linux/copyright" "$stage/usr/share/doc/purrdr-desktop/copyright"
install -Dm644 "$root/packaging/linux/purrdr-desktop.desktop" -t "$stage/usr/share/applications"
install -Dm644 "$root/packaging/icons/purrdr-desktop.svg" -t "$stage/usr/share/icons/hicolor/scalable/apps"
for size in 16 24 32 48 128 256 512; do
  install -Dm644 "$root/packaging/icons/purrdr-desktop-$size.png" \
    "$stage/usr/share/icons/hicolor/${size}x$size/apps/purrdr-desktop.png"
done
mkdir -p "$stage/usr/bin" "$stage/DEBIAN"
ln -s ../lib/purrdr-desktop/purrdr-desktop "$stage/usr/bin/purrdr-desktop"

size=$(du -sk "$stage/usr" | cut -f1)
sed -e "s/@VERSION@/$version/" -e "s/@SIZE@/$size/" -e "s/@DEPENDS@/$depends/" \
  "$root/packaging/linux/control" > "$stage/DEBIAN/control"
desktop-file-validate "$stage/usr/share/applications/purrdr-desktop.desktop"

mkdir -p "$(dirname "$package")"
dpkg-deb --root-owner-group -Zxz --build "$stage" "$package"
dpkg-deb --info "$package"
