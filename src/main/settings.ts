import { randomBytes } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir, networkInterfaces } from "node:os";
import { join } from "node:path";

export const sizes = ["1280x720", "1920x1080", "2560x1440"];
export function settings(name: unknown, size: unknown) {
    if (
        typeof name !== "string" ||
        !/^[\p{L}\p{N} _()-]+$/u.test(name) ||
        !name.trim() ||
        Buffer.byteLength(name.trim()) > 48 ||
        typeof size !== "string" ||
        !sizes.includes(size)
    )
        return;
    return { name: name.trim(), size };
}

const directory = join(process.env.LOCALAPPDATA || homedir(), "WinPlay");
const path = join(directory, "settings.json");

export function save(value: object) {
    mkdirSync(directory, { recursive: true });
    writeFileSync(path, JSON.stringify(value));
}

export function load() {
    try {
        const { name, size, id } = JSON.parse(readFileSync(path, "utf8"));
        const valid = settings(name, size);
        if (valid && typeof id === "string" && /^02(:[0-9A-F]{2}){5}$/.test(id)) return { ...valid, id };
    } catch {
        /* First run, or an invalid preferences file. */
    }
    // Stable locally administered ID, independent of both the iPad and the PC's NIC.
    const id = ["02", ...randomBytes(5).toString("hex").match(/../g)!].join(":").toUpperCase();
    const initial = { name: "Windows", size: "1920x1080", id };
    try {
        save(initial);
    } catch {
        console.warn("설정을 저장할 수 없어 임시 설정으로 시작합니다.");
    }
    return initial;
}

export function localAddresses() {
    return Object.values(networkInterfaces())
        .flatMap((items) => items ?? [])
        .filter((i) => i.family === "IPv4" && !i.internal)
        .map((i) => i.address);
}
