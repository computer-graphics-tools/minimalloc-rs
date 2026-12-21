#!/usr/bin/env bash
# Builds the Swift package's binary target (bindings/swift/minimallocFFI.xcframework)
# and its generated sources from the `bindings-uniffi` feature.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

targets=(aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios)
for target in "${targets[@]}"; do
  cargo rustc --lib --locked --release --features bindings-uniffi --target "$target" --crate-type staticlib
done

library() { echo "target/$1/release/libminimalloc.a"; }
work="target/swift"
rm -rf "$work"
mkdir -p "$work/macos" "$work/ios-simulator" "$work/headers/minimallocFFI"
cargo run --locked --quiet -p uniffi-bindgen -- generate --library "$(library aarch64-apple-darwin)" \
  --language swift --out-dir "$work/generated"
cp "$work/generated/minimallocFFI.h" "$work/headers/minimallocFFI/"
cp "$work/generated/minimallocFFI.modulemap" "$work/headers/minimallocFFI/module.modulemap"
lipo -create "$(library aarch64-apple-darwin)" "$(library x86_64-apple-darwin)" -output "$work/macos/libminimalloc.a"
lipo -create "$(library aarch64-apple-ios-sim)" "$(library x86_64-apple-ios)" -output "$work/ios-simulator/libminimalloc.a"

xcframework="bindings/swift/minimallocFFI.xcframework"
rm -rf "$xcframework"
xcodebuild -create-xcframework \
  -library "$work/macos/libminimalloc.a" -headers "$work/headers" \
  -library "$(library aarch64-apple-ios)" -headers "$work/headers" \
  -library "$work/ios-simulator/libminimalloc.a" -headers "$work/headers" \
  -output "$xcframework"
mkdir -p bindings/swift/Sources/MiniMalloc
cp "$work/generated/minimalloc.swift" bindings/swift/Sources/MiniMalloc/
