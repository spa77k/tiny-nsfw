#!/usr/bin/env bash
# tiny-nsfw.wasm を作る。SIMD を有効にしないと約 20 倍遅くなる。
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
docker run --rm -v "$DIR:/w" -w /w \
  -e RUSTFLAGS='-C target-feature=+simd128 -C link-arg=-zstack-size=65536' \
  rust:1.100.1-bookworm sh -c 'rustup target add wasm32-unknown-unknown && cargo build --release --target wasm32-unknown-unknown'
cp "$DIR/target/wasm32-unknown-unknown/release/tiny_nsfw.wasm" "$DIR/../tiny-nsfw.wasm"
