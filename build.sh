#!/bin/sh
# Tests the engine, then compiles it into example/loom.wasm.
# Needs rustup with the wasm32-unknown-unknown target.
set -e
cd "$(dirname "$0")"
PATH="$HOME/.cargo/bin:$PATH"
cargo test --quiet
cargo build --quiet --release --target wasm32-unknown-unknown -p silk-city
cp target/wasm32-unknown-unknown/release/silk_city.wasm example/loom.wasm
echo "loom.wasm: $(wc -c < example/loom.wasm | tr -d ' ') bytes, $(gzip -9c example/loom.wasm | wc -c | tr -d ' ') gzipped"
