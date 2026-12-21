#!/usr/bin/env bash
# Downloads the MiniMalloc revision this crate ports into external/minimalloc,
# whose untouched Python tests run against the Rust extension.
set -euo pipefail

MINIMALLOC_REV=4149a9120e3c8045213a31bc9c7a05dc7e6b7338

root="$(cd "$(dirname "$0")/.." && pwd)"
target="$root/external/minimalloc"
if [ "$(git -C "$target" rev-parse HEAD 2>/dev/null)" = "$MINIMALLOC_REV" ]; then
  exit 0
fi
rm -rf "$target"
git init --quiet "$target"
git -C "$target" fetch --quiet --depth 1 https://github.com/google/minimalloc.git "$MINIMALLOC_REV"
git -C "$target" checkout --quiet FETCH_HEAD
