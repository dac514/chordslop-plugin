#!/bin/sh
# Rebuild core/tests/golden/*.json from the Lua tool. Run it from the repo root.
# CHORDSLOP_LUA points at the tool bundle; the default is a sibling checkout of dac514/chordslop.
set -eu
bundle="${CHORDSLOP_LUA:-../chordslop/com.dac514.ChordSlop.xrnx}"
[ -f "$bundle/src/theory.lua" ] || { echo "no Lua bundle at $bundle (set CHORDSLOP_LUA)" >&2; exit 2; }
for dumper in tools/golden/*.lua; do
  name=$(basename "$dumper" .lua)
  case "$name" in json|run) continue ;; esac
  luajit tools/golden/run.lua "$bundle" "$name" > "core/tests/golden/$name.json"
  echo "core/tests/golden/$name.json"
done
