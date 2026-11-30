#!/bin/sh
# Builds the two Close Shade modules into dist/. A plug-in manifest has one `kind`, so the
# object filter and the live effect are two modules built from the same source:
#   dist/letter-extrude.wasm       the object filter (Object > Plug-ins > Close Shade): the release
#   dist/letter-extrude-live.wasm  the live effect (Effect > Plug-ins > Close Shade Live): experimental
# Needs the wasm32-unknown-unknown target: `rustup target add wasm32-unknown-unknown`.
set -eu
cd "$(dirname "$0")"

# VectorCraft's plug-in host refuses any module that uses WebAssembly SIMD ("unexpected SIMD
# opcode: 0xfd"). Inside a VectorCraft checkout, cargo also reads the app's own
# .cargo/config.toml, which turns simd128 on for its web build. RUSTFLAGS replaces the
# `rustflags` of every config file, so this holds wherever the crate is built from, and it comes
# last here so that it also wins over a +simd128 in the caller's own RUSTFLAGS.
export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=-simd128"

out=target/wasm32-unknown-unknown/release/vectorcraft_plugin_letter_extrude.wasm
mkdir -p dist

# build <file in dist> [cargo arguments]
build() {
    name=$1
    shift
    cargo build --release --target wasm32-unknown-unknown "$@"
    cp "$out" "dist/$name"
    echo "built $out ($(wc -c < "$out" | tr -d ' ') bytes) -> dist/$name"
}

build letter-extrude.wasm
build letter-extrude-live.wasm --features effect
