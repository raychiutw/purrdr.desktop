#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
design="$root/crates/purrdr-desktop-core/design"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fetch() {
  curl -fsSL --retry 3 --max-time 30 -o "$2" \
    "https://raw.githubusercontent.com/raychiutw/purrdr.ios/$1/docs/design/tokens.json"
}

case "${1:-}" in
  update)
    commit=${2:?用法:scripts/palette.sh update <purrdr.ios 的完整 commit>}
    echo "$commit" | grep -Eqx '[0-9a-f]{40}' || { echo "要給完整的 40 字 commit" >&2; exit 2; }
    fetch "$commit" "$work/tokens.json"
    cp "$work/tokens.json" "$design/tokens.json"
    echo "$commit" > "$design/SOURCE"
    ;;
  check)
    commit=$(cat "$design/SOURCE")
    fetch "$commit" "$work/tokens.json"
    if ! cmp -s "$work/tokens.json" "$design/tokens.json"; then
      echo "色票與 purrdr.ios $commit 不同,請用 scripts/palette.sh update 更新,不要手改" >&2
      exit 1
    fi
    if fetch master "$work/latest.json" && ! cmp -s "$work/latest.json" "$design/tokens.json"; then
      echo "::warning::App 的色票已經更新,用 scripts/palette.sh update 帶進來"
    fi
    ;;
  *)
    echo "用法:scripts/palette.sh check | update <commit>" >&2
    exit 2
    ;;
esac
