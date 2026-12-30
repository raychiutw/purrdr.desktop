#!/bin/sh
set -eu

if [ $# -ne 1 ]; then
  echo "用法:$0 <輸出的 .html>" >&2
  exit 64
fi

root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$(dirname "$1")"
page=$(mktemp)
trap 'rm -f "$page"' EXIT
cargo about generate --locked --fail \
  -c "$root/packaging/licenses.toml" \
  -m "$root/crates/purrdr-desktop/Cargo.toml" \
  "$root/packaging/licenses.hbs" -o "$page"
sed '/^<\/body>$/,$d' "$page" > "$1"
cat "$root/packaging/syntax-licenses.html" >> "$1"
cat "$root/packaging/drawing-licenses.html" >> "$1"
printf '</body>\n</html>\n' >> "$1"
