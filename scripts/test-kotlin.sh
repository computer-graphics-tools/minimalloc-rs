#!/usr/bin/env bash
# Generates the Kotlin bindings from the `bindings-uniffi` feature and runs
# bindings/kotlin/MiniMallocTest.kt against them. Needs kotlinc and java.
set -euo pipefail

JNA_VERSION=5.17.0
JNA_SHA256=b3a9408e7c51e08ef0e3bfcc08f443f6ec0f6191ba8cd7c18d53d2b22e5bdbc0

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

cargo rustc --lib --locked --release --features bindings-uniffi --crate-type cdylib
# Java on Windows separates classpath entries with `;`.
separator=:
case "$(uname -s)" in
  Darwin) library=target/release/libminimalloc.dylib ;;
  MINGW*|MSYS*) library=target/release/minimalloc.dll separator=";" ;;
  *) library=target/release/libminimalloc.so ;;
esac
work="target/kotlin"
rm -rf "$work/generated" "$work/test.jar"
mkdir -p "$work"
cargo run --locked --quiet -p uniffi-bindgen -- generate --library "$library" \
  --language kotlin --no-format --out-dir "$work/generated"

jna="$work/jna-$JNA_VERSION.jar"
if [ ! -f "$jna" ]; then
  curl --fail --silent --show-error --location --output "$jna" \
    "https://repo1.maven.org/maven2/net/java/dev/jna/jna/$JNA_VERSION/jna-$JNA_VERSION.jar"
fi
echo "$JNA_SHA256  $jna" | shasum -a 256 --check --status

kotlinc -nowarn -classpath "$jna" -include-runtime -d "$work/test.jar" \
  "$work/generated" bindings/kotlin/MiniMallocTest.kt
java -Djna.library.path="$(dirname "$library")" -classpath "$work/test.jar$separator$jna" MiniMallocTestKt
