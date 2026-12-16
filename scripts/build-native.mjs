import { spawnSync } from "node:child_process";
import { resolve } from "node:path";

const windows = process.platform === "win32";
const target = process.argv[2] ?? "all";
if (!["all", "receiver", "input"].includes(target)) {
    throw new Error(`Unknown build target: ${target}`);
}

function run(command, args) {
    const { error, status } = spawnSync(command, args, { stdio: "inherit" });
    if (error) throw error;
    if (status !== 0) process.exit(status ?? 1);
}

let bash = "bash";
let bashOptions = [];
if (windows) {
    const git = spawnSync("git", ["--exec-path"], { encoding: "utf8" });
    if (git.status !== 0) {
        throw new Error("Install Git for Windows and add git to PATH.", { cause: git.error });
    }
    bash = resolve(git.stdout.trim(), "../../../bin/bash.exe");
    bashOptions = ["--noprofile", "--norc", "-o", "igncr"];
}

if (target === "all" || target === "receiver") run(bash, [...bashOptions, "src/receiver/build.sh"]);
if (target === "all" || target === "input") run(bash, [...bashOptions, "src/input/build.sh"]);
if (target === "all") run(windows ? "python" : "python3", ["scripts/components.py"]);
