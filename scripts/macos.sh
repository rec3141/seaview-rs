#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $(uname -s) != Darwin ]]; then
    echo 'Building the macOS bundle requires macOS and Xcode Command Line Tools.' >&2
    exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=12.0
export CARGO_TARGET_DIR="$PWD/target"
app="$PWD/dist/SeaView.app"
resources="$app/Contents/Resources"
exe="$app/Contents/MacOS/SeaView"
icons="$PWD/target/SeaView.iconset"
mkdir -p "$resources" "$(dirname "$exe")" "$icons"
cp assets/Info.plist "$app/Contents/"
plutil -lint "$app/Contents/Info.plist"
cp LICENSE NOTICE "$resources/"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/SeaView.png --out "$icons/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" assets/SeaView.png --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$resources/SeaView.icns"
if [[ ${1:-} == --universal ]]; then
    rustup target add aarch64-apple-darwin x86_64-apple-darwin
    cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin
    lipo -create target/{aarch64,x86_64}-apple-darwin/release/seaview -output "$exe"
    lipo "$exe" -verify_arch arm64 x86_64
else
    cargo build --release --locked
    cp target/release/seaview "$exe"
fi
codesign --force --sign - "$app"
codesign --verify --strict --verbose "$app"
"$exe" convert examples/example.nxs target/roundtrip.nxs
"$exe" tree target/roundtrip.nxs target/roundtrip.nwk
test -s target/roundtrip.nwk
"$exe" bionj target/roundtrip.nxs target/bionj.nwk
"$exe" circular target/bionj.nwk target/circular.pdf
"$exe" draw target/bionj.nwk target/rectangular.svg
test -s target/circular.pdf
test -s target/rectangular.svg
ditto -c -k --keepParent "$app" "$PWD/dist/SeaView-macOS.zip"
echo "Built $app"
