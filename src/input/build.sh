#!/bin/bash
set -eu
cd "$(dirname "$0")/../.."
revision=6a1affbdd12fe2bf774ec75327c0a71b955a47c1
mkdir -p .cache/ble
if [ ! -e .cache/ble.tgz ]; then
    curl --fail --silent --show-error --location --retry 3 "https://codeload.github.com/abhishek-raj/windows-ble-hid/tar.gz/$revision" -o .cache/ble.part
    mv .cache/ble.part .cache/ble.tgz
fi
if command -v sha256sum >/dev/null 2>&1; then
    checksum=(sha256sum)
else
    checksum=(shasum -a 256)
fi
echo '74bf86ccf876dd95ae13095ff856666b5bd732f08979929631993fcd2f006b80  .cache/ble.tgz' | "${checksum[@]}" -c
tar xzf .cache/ble.tgz -C .cache/ble --strip-components=3 "windows-ble-hid-$revision/src/BleHid.Core"
dotnet publish src/input/WinPlay.Input.csproj --artifacts-path "$PWD/.cache/dotnet" --output "$PWD/dist/runtime" -c Release --nologo
