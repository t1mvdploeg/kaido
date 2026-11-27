#!/bin/bash
# `tauri dev --runner`: build, sign the debug binary with "Kaido Local", then run it.
# Without the certificate (scripts/mac-signing.sh) it warns and runs unsigned.
# Called as: dev-mac.sh run <cargo args> [-- <app args>]. Runs the signed binary itself: `cargo run` relinks it and drops the signature.
set -euo pipefail
shift # "run"
build=(); app=()
while (($#)); do [[ $1 == -- ]] && { shift; app=("$@"); break; }; build+=("$1"); shift; done
cargo build ${build[@]+"${build[@]}"}
if security find-identity -p codesigning | grep -q "Kaido Local"; then
  codesign -s "Kaido Local" -f target/debug/kaido
else
  echo "Kaido: no \"Kaido Local\" certificate, running unsigned (run scripts/mac-signing.sh once)" >&2
fi
exec target/debug/kaido ${app[@]+"${app[@]}"}
