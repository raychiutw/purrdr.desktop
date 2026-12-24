#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
awk '
  /^\[/ { inside = ($0 == "[workspace.package]") }
  inside && $1 == "version" { gsub(/"/, "", $3); print $3; found = 1; exit }
  END { exit !found }
' "$root/Cargo.toml"
