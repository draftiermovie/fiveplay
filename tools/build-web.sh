#!/usr/bin/env bash
# Builds the browser version (WebAssembly + WebGL 2) into dist/web:
#   bash tools/build-web.sh
# Serve that folder with any static web server (CI publishes it to GitHub
# Pages), e.g. `python3 -m http.server -d dist/web 8000`.
# Needs the wasm32-unknown-unknown Rust target and wasm-bindgen-cli at the
# same version as the wasm-bindgen crate in Cargo.lock:
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version <version> --locked
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --profile web --locked --target wasm32-unknown-unknown
out=dist/web
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out" --out-name fiveplay \
  target/wasm32-unknown-unknown/web/fiveplay.wasm
cp web/index.html "$out/"
cp packaging/icon.png "$out/icon.png"
ls -l "$out"
