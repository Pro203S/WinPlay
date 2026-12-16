#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

case "$(uname -s)" in
    MINGW*|MSYS*) ;;
    *) echo "Run build.bat on Windows or ./build.sh in Git Bash." >&2; exit 1 ;;
esac

for tool in cargo rustc python dotnet patch; do
    command -v "$tool" >/dev/null || { echo "Missing build tool: $tool" >&2; exit 1; }
done
if ! rustc -vV | grep -q 'host: x86_64-pc-windows-msvc'; then
    echo "Install the Rust x86_64-pc-windows-msvc toolchain." >&2
    exit 1
fi

echo "Building WinPlay for Windows x64..."
cargo build --release --locked --target-dir target
bash -o igncr src/receiver/build.sh
bash -o igncr src/input/build.sh
python scripts/components.py
