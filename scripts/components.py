from hashlib import sha256
from pathlib import Path
from subprocess import check_output
from tarfile import open as archive
from zipfile import ZIP_DEFLATED, ZipFile
import json
import os

cache = Path(".cache")
dist = Path("dist")
runtime = dist / "runtime"

# Ship the adapter's corresponding source, dependency archives and notices
# separately from the executables. Never include packet captures or settings.
plist = cache / "plist.tgz"
if not plist.exists():
    plist.write_bytes(check_output([
        "curl", "-fsSL", "--retry", "3",
        "https://codeload.github.com/libimobiledevice/libplist/tar.gz/refs/tags/2.7.0",
    ]))
if sha256(plist.read_bytes()).hexdigest() != "66fa17a29270cb25ceaf189430ea38037c066652c2989b58d7ef6120b1a208d3":
    raise ValueError("libplist source checksum mismatch")

with ZipFile(runtime / "Components.zip", "w", ZIP_DEFLATED) as sources:
    for module in ("receiver", "input"):
        for path in sorted((Path("src") / module).glob("*")):
            if path.suffix in (".c", ".sh", ".cs", ".csproj", ".patch"):
                sources.write(path)
    for filename, name in (("ux.tar.gz", "UxPlay"), ("ble.tgz", "windows-ble-hid"), ("plist.tgz", "libplist")):
        sources.write(cache / filename, name + ".tar.gz")
        with archive(cache / filename) as dep:
            for item in dep:
                if item.name.partition("/")[2] in ("LICENSE", "COPYING.LESSER", "lib/llhttp/LICENSE-MIT"):
                    sources.writestr(name + "/" + item.name.partition("/")[2], dep.extractfile(item).read())
    tar = Path(os.environ["SystemRoot"]) / "System32/tar.exe" if os.name == "nt" else "tar"
    sources.writestr("OpenSSL/LICENSE", check_output([tar, "xOf", cache / "openssl-3.6.5-1.zst", "ucrt64/share/licenses/openssl/LICENSE"]))
    mingw = cache / ("mingw-win-x64" if os.name == "nt" else "mingw") / "LICENSE.TXT"
    if mingw.exists():
        sources.write(mingw, "llvm-mingw/LICENSE.TXT")
    assets = json.loads((cache / "dotnet/obj/WinPlay.Input/project.assets.json").read_text())
    for target in assets["project"]["frameworks"].values():
        for package in target.get("downloadDependencies", []):
            if package["name"].lower() != "microsoft.netcore.app.runtime.win-x64":
                continue
            for folder in assets["packageFolders"]:
                path = Path(folder) / package["name"].lower() / package["version"].split(",")[0][1:]
                if path.is_dir():
                    for notice in ("LICENSE.TXT", "THIRD-PARTY-NOTICES.TXT"):
                        sources.write(path / notice, "dotnet/" + notice)
                    break
