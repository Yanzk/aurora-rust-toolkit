#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$ROOT"

CRATE="aurora-toolkit-core-ffi"
DIST="$ROOT/dist/ffi"
GLIBC="2.17"

mkdir -p "$DIST"

build_and_copy() {
    local target="$1"
    local platform="$2"
    local artifact="$3"
    local dest="$DIST/$platform"

    mkdir -p "$dest"
    cp "$ROOT/target/$target/release/$artifact" "$dest/"
    echo "已生成: $dest/$artifact"
}

echo "==> macOS ARM64"
cargo build -p "$CRATE" --release --target aarch64-apple-darwin
build_and_copy aarch64-apple-darwin macos-aarch64 \
    libaurora_toolkit_core_ffi.dylib

echo "==> Linux x86_64"
cargo zigbuild -p "$CRATE" --release --target "x86_64-unknown-linux-gnu.$GLIBC"
build_and_copy x86_64-unknown-linux-gnu linux-x86_64 \
    libaurora_toolkit_core_ffi.so

echo "==> Linux ARM64"
cargo zigbuild -p "$CRATE" --release --target "aarch64-unknown-linux-gnu.$GLIBC"
build_and_copy aarch64-unknown-linux-gnu linux-aarch64 \
    libaurora_toolkit_core_ffi.so

echo "==> Windows x64"
RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/ignore:4099" \
    cargo xwin build -p "$CRATE" --release --target x86_64-pc-windows-msvc
build_and_copy x86_64-pc-windows-msvc windows-x86_64 \
    aurora_toolkit_core_ffi.dll

echo "==> Windows ARM64"
RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/ignore:4099" \
    cargo xwin build -p "$CRATE" --release --target aarch64-pc-windows-msvc
build_and_copy aarch64-pc-windows-msvc windows-aarch64 \
    aurora_toolkit_core_ffi.dll

echo "全部产物已输出到: $DIST"
