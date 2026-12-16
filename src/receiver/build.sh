#!/bin/bash
set -eu
cd "$(dirname "$0")/../.."
cache="$PWD/.cache"
lib="$cache/ux/lib"
deps="$cache/ucrt64"
out="$PWD/dist/runtime"
mkdir -p "$cache" "$out"

download() {
    if [ ! -e "$cache/$1" ]; then
        curl --retry 3 --fail --location --silent --show-error "$2" -o "$cache/$1.part"
        mv "$cache/$1.part" "$cache/$1"
    fi
    echo "$3  $cache/$1" | shasum -a 256 -c
}

revision=90adc43ffe041434cc14a4591c9758771b1c2da1
download ux.tar.gz "https://codeload.github.com/FDH2/UxPlay/tar.gz/$revision" 84997df330f76f90ee278f7c7575fe0d5ca02eaf7d9fb1f5a8e32ad484da02da
mkdir -p "$cache/ux"
tar -xzf "$cache/ux.tar.gz" -C "$cache/ux" --strip-components=1 "UxPlay-$revision/lib"
patch -d "$lib" -p1 -f -F 0 < src/receiver/uxplay-auth.patch

if [ "$(uname -s)" = Darwin ]; then
    download toolchain.tar.xz https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-macos-universal.tar.xz b4351e7d29b9b0a706802a29e9006b0c617e06608d8d781d521d463c783bf46c
    if [ ! -x "$cache/mingw/bin/x86_64-w64-mingw32-clang" ]; then
        mkdir -p "$cache/mingw"
        tar -xf "$cache/toolchain.tar.xz" -C "$cache/mingw" --strip-components=1
    fi
    cc="$cache/mingw/bin/x86_64-w64-mingw32-clang"
else
    cc="${CC:-x86_64-w64-mingw32-gcc}"
fi

package() {
    download "$1.zst" "https://repo.msys2.org/mingw/ucrt64/mingw-w64-ucrt-x86_64-$1-any.pkg.tar.zst" "$2"
    zstdcat "$cache/$1.zst" | tar xf - -C "$cache" ucrt64/include ucrt64/lib
}
package openssl-3.6.5-1 773e021ebad83f14b5c103db467411e8ff064663e1c7e7f730e2be72f4117064
package libplist-2.7.0-4 665607c34dbf923ebb820d78b376db59de4d2d3874a45d70f24f51eb1d64f127

"$cc" -std=gnu11 -O2 -static -s -DNDEBUG -DNOHOLD -DLIBPLIST_STATIC -DPLIST_210 -DPLIST_230 \
    -DSTANDALONE -DTARGET_POSIX -D_REENTRANT -DOPENSSL_API_COMPAT=0x10101000L \
    -I"$lib" -I"$lib/llhttp" -I"$lib/playfair" -I"$lib/fairplay_v2" -I"$deps/include" \
    src/receiver/airplay.c "$lib"/*.c "$lib"/{llhttp,playfair,fairplay_v2,mdnsd}/*.c \
    "$deps/lib/libplist-2.0.a" "$deps/lib/libcrypto.a" \
    -lpthread -liphlpapi -lws2_32 -lcrypt32 -ladvapi32 -luser32 -lshell32 -lbcrypt \
    -o "$out/AirPlay.exe"
