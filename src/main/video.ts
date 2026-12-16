import type { Readable } from "node:stream";

const startCode = Buffer.from([0, 0, 0, 1]);

// UxPlay supplies Annex B access units. Cache the parameter sets separately
// because a later IDR (e.g. after a browser refresh) may omit them.
export class VideoStream {
    private sps?: Buffer;
    private pps?: Buffer;
    private gop: Buffer[] = [];
    private bytes = 0;
    private started = false;

    constructor(
        private send: (packet: Buffer) => void,
        private onFirstFrame: () => void,
    ) {}

    replay() {
        for (const packet of this.gop) this.send(packet);
    }

    push(frame: Buffer) {
        let idr = false,
            picture = false,
            hasSPS = false,
            hasPPS = false;
        for (let at = 0; at + 4 < frame.length;) {
            const type = frame[at + 4]! & 31;
            const next = frame.indexOf(startCode, at + 5);
            const end = next < 0 ? frame.length : next;
            if (type === 7 && end - at >= 8) {
                this.sps = Buffer.from(frame.subarray(at, end));
                hasSPS = true;
            } else if (type === 8) {
                this.pps = Buffer.from(frame.subarray(at, end));
                hasPPS = true;
            } else if (type === 5) idr = true;
            else if (type === 1) picture = true;
            at = end;
        }
        if (!this.sps || !this.pps || (!idr && !picture)) return;
        if (!this.started && !idr) return;
        if (idr) {
            if (!hasSPS || !hasPPS) frame = Buffer.concat([this.sps, this.pps, frame]);
            this.gop = [];
            this.bytes = 0;
            if (!this.started) {
                this.started = true;
                this.onFirstFrame();
            }
        }
        // First four bytes are the sync flag and the AVC profile/constraints/level.
        const packet = Buffer.concat([Buffer.from([+idr]), this.sps.subarray(5, 8), frame]);
        if (idr || this.gop.length) {
            this.bytes += packet.length;
            if (this.bytes > 8 * 1024 * 1024 || this.gop.length >= 180) this.gop = [];
            else this.gop.push(packet);
        }
        this.send(packet);
    }
}

// Pipe reads need not correspond to individual writes, especially on Windows.
export async function readEvents(pipe: Readable, receive: (kind: string, data: Buffer) => void) {
    const header = Buffer.alloc(5);
    let body: Buffer | undefined;
    let used = 0;
    for await (const chunk of pipe) {
        let offset = 0;
        while (offset < chunk.byteLength) {
            const dest = body ?? header;
            const count = Math.min(dest.length - used, chunk.byteLength - offset);
            dest.set(chunk.subarray(offset, offset + count), used);
            offset += count;
            used += count;
            if (used !== dest.length) continue;
            used = 0;
            if (!body) {
                const size = header.readUInt32BE(1);
                if (size > 16 * 1024 * 1024) throw new Error("수신 프레임 크기 오류");
                body = Buffer.allocUnsafe(size);
                if (size) continue;
            }
            receive(String.fromCharCode(header[0]!), body);
            body = undefined;
        }
    }
}
