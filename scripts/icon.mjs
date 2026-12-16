import { Resvg } from "@resvg/resvg-js";
import { readFileSync, writeFileSync } from "node:fs";

// Build the native taskbar icons from the same vector as the React header.
export function writeIcon(path) {
    const svg = readFileSync("src/renderer/src/logo.svg");
    const sizes = [16, 24, 32, 48, 64, 128, 256];
    const table = Buffer.alloc(6 + sizes.length * 16);
    table.writeUInt16LE(1, 2);
    table.writeUInt16LE(sizes.length, 4);
    let offset = table.length;
    const images = sizes.map((size, index) => {
        const png = new Resvg(svg, { fitTo: { mode: "width", value: size } }).render().asPng();
        const entry = 6 + index * 16;
        table[entry] = table[entry + 1] = size % 256;
        table.writeUInt16LE(1, entry + 4);
        table.writeUInt16LE(32, entry + 6);
        table.writeUInt32LE(png.length, entry + 8);
        table.writeUInt32LE(offset, entry + 12);
        offset += png.length;
        return png;
    });
    writeFileSync(path, Buffer.concat([table, ...images]));
}
