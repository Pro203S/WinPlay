import { writeIcon } from "./icon.mjs";
import { packager } from "@electron/packager";
import { readFileSync, writeFileSync, existsSync, renameSync } from "node:fs";
import { resolve } from "node:path";
import { execFileSync } from "node:child_process";

const { name, productName, version, devDependencies } = JSON.parse(readFileSync("package.json", "utf8"));
for (const file of ["AirPlay.exe", "WinPlay.Input.exe", "Components.zip"]) {
    if (!existsSync("dist/runtime/" + file)) throw new Error("먼저 bun run build:native를 실행하세요.");
}
writeFileSync("out/package.json", JSON.stringify({ name, productName, version, main: "main/index.js" }));
writeIcon("dist/WinPlay.ico");
const [folder] = await packager({
    icon: resolve("dist/WinPlay.ico"),
    dir: resolve("out"),
    out: resolve("dist"),
    name: productName,
    appVersion: version,
    electronVersion: devDependencies.electron,
    platform: "win32",
    win32metadata: { CompanyName: productName },
    arch: "x64",
    asar: true,
    overwrite: true,
    prune: false,
    extraResource: [resolve("dist/runtime")],
});
const output = resolve("dist/WinPlay-Electron-windows-x64.zip");
execFileSync(process.platform === "win32" ? "python" : "python3", [
    "-c",
    "import sys, shutil, pathlib; p = pathlib.Path(sys.argv[1]); shutil.make_archive(sys.argv[2], 'zip', p.parent, p.name)",
    folder,
    output + ".partial",
]);
renameSync(output + ".partial.zip", output);
console.log(output);
