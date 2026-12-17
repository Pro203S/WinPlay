from hashlib import sha256
from pathlib import Path
from subprocess import check_output
from tarfile import open as archive
from zipfile import ZIP_DEFLATED, ZipFile
import json
import os
import shutil

cache = Path(".cache")
dist = Path("dist")
runtime = dist / "runtime"

def download(name, url, checksum):
    path = cache / name
    data = path.read_bytes() if path.exists() else check_output(["curl", "-fsSL", "--retry", "3", url])
    if sha256(data).hexdigest() != checksum:
        raise ValueError(f"{name} checksum mismatch")
    if not path.exists():
        path.write_bytes(data)
    return path


download("plist.tgz", "https://codeload.github.com/libimobiledevice/libplist/tar.gz/refs/tags/2.7.0", "66fa17a29270cb25ceaf189430ea38037c066652c2989b58d7ef6120b1a208d3")
pretendard = download("pretendard-license", "https://raw.githubusercontent.com/orioncactus/pretendard/7aeb0698819be2b4097dae8ec8fe6a795e5cf3ae/LICENSE", "82e9c8a4b203261f10ddba1296422d64914ff3d4b7bd8a12896d03f0f088d70a")
fontawesome = download("fontawesome-license", "https://raw.githubusercontent.com/FortAwesome/Font-Awesome/14c65a3747d0f3b751f15831fc719236aea8729d/LICENSE.txt", "20c6f40715a567c97b80f6944beb8bb325835cab47ea7dcab89ee3b8e077eced")
metadata = json.loads(check_output(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"]))

# Ship the receiver source and notices with the required runtime files.
components = runtime / "Components.zip"
with ZipFile(components.with_suffix(".partial"), "w", ZIP_DEFLATED, strict_timestamps=False) as sources:
    sources.write(pretendard, "Pretendard/LICENSE")
    sources.write(fontawesome, "FontAwesome/LICENSE.txt")
    for crate in metadata["packages"]:
        if not crate["source"]:
            continue
        root = Path(crate["manifest_path"]).parent
        for notice in [*root.glob("LICENSE*"), *root.glob("NOTICE*"), root / "upstream/LICENSE"]:
            if notice.is_file():
                sources.write(notice, f"rust/{crate['name']}-{crate['version']}/{notice.relative_to(root)}")
    for path in sorted(Path("src/receiver").glob("*")):
        if path.suffix in (".c", ".h", ".sh", ".patch"):
            sources.write(path)
    ffmpeg = cache / "ffmpeg-8.1.2"
    sources.write(cache / "ffmpeg-8.1.2.tar.xz", "FFmpeg/ffmpeg-8.1.2.tar.xz")
    sources.write(ffmpeg / "COPYING.LGPLv2.1", "FFmpeg/COPYING.LGPLv2.1")
    for filename, name in (("ux.tar.gz", "UxPlay"), ("plist.tgz", "libplist")):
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

components.with_suffix(".partial").replace(components)
shutil.copyfile("target/release/winplay.exe", dist / "WinPlay.exe")
output = dist / "WinPlay-windows-x64.zip"
with ZipFile(output.with_suffix(".partial"), "w", ZIP_DEFLATED) as release:
    for file in ["WinPlay.exe", "runtime/AirPlay.exe", "runtime/Components.zip"]:
        release.write(dist / file, "WinPlay/" + file)
output.with_suffix(".partial").replace(output)
print(output.resolve())
