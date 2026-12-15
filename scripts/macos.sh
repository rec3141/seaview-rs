#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )) || [[ $# == 1 && $1 != --universal ]]; then
    echo "Usage: $0 [--universal]" >&2
    exit 2
fi
if [[ $(uname -s) != Darwin ]]; then
    echo 'Building the macOS bundle requires macOS and Xcode Command Line Tools.' >&2
    exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=12.0
export CARGO_TARGET_DIR="$PWD/target"
mkdir -p "$PWD/dist"
stage=$(mktemp -d "$PWD/dist/.seaview-build.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/SeaView.app"
resources="$app/Contents/Resources"
exe="$app/Contents/MacOS/SeaView"
icons="$stage/SeaView.iconset"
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
"$exe" convert examples/example.nxs "$stage/roundtrip.nxs"
"$exe" tree "$stage/roundtrip.nxs" "$stage/roundtrip.nwk"
test -s "$stage/roundtrip.nwk"
"$exe" bionj "$stage/roundtrip.nxs" "$stage/bionj.nwk"
"$exe" circular "$stage/bionj.nwk" "$stage/circular.pdf"
"$exe" draw "$stage/bionj.nwk" "$stage/rectangular.svg"
test -s "$stage/circular.pdf"
test -s "$stage/rectangular.svg"
ditto -c -k --keepParent "$app" "$stage/SeaView-macOS.zip"
if [[ -e dist/SeaView.app ]]; then
    mv dist/SeaView.app "$stage/previous.app"
fi
mv "$app" dist/SeaView.app
mv "$stage/SeaView-macOS.zip" dist/SeaView-macOS.zip
echo "Built $PWD/dist/SeaView.app"
