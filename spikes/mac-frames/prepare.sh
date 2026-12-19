#!/bin/sh
# Run once before cargo, and again after changing the patch.
set -eu
cd "$(dirname "$0")"
ref=${SIGNALBOX:-$HOME/.yardr/reference/lines-plugins-2026-12-18/signalbox-rs}
test "$(git -C "$ref" rev-parse HEAD)" = 0911bb86512ddd46388dd6abe923bd7723c4e847
mkdir -p local target/release
ln -sfh "$ref" local/signalbox-rs
ln -sfh "$ref/crates/yard_view/assets" target/release/assets
set -- "${CARGO_HOME:-$HOME/.cargo}"/registry/src/index.crates.io-*/gpui-pre-apple-0.3.15
test -d "$1/src" || { echo "Run cargo fetch --locked in footplate first" >&2; exit 1; }
mkdir -p local/apple
for item in Cargo.toml build.rs LICENSE-APACHE src vendor; do
    cp -R "$1/$item" local/apple/
done
patch -d local/apple -p1 < bgra.patch
