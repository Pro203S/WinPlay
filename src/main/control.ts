import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { createInterface } from "node:readline";
import type { Host, Command, InputState } from "../shared/protocol";

export class Control {
    private child?: ChildProcessWithoutNullStreams;
    private poll?: NodeJS.Timeout;
    private selected?: Host;
    private hosts: Host[] = [];
    private pc = "";
    private active = false;

    constructor(
        private path: string,
        private notify: (value: InputState) => void,
    ) {}

    blur() {
        // Keep advertising while Windows shows its Bluetooth pairing prompt.
        if (this.selected) this.stop();
    }

    stop(error = false) {
        const child = this.child;
        if (!child) return;
        this.child = undefined;
        this.selected = undefined;
        this.active = false;
        this.hosts = [];
        clearInterval(this.poll);
        child.stdin.end();
        setTimeout(() => {
            if (child.exitCode === null) child.kill();
        }, 2500).unref();
        this.notify({ type: error ? "error" : "idle" });
    }

    private start() {
        if (this.child) return;
        this.notify({ type: "starting" });
        const child = (this.child = spawn(this.path, [], { windowsHide: true }));
        const fail = () => {
            if (this.child === child) this.stop(true);
        };
        child.once("error", fail);
        child.once("exit", fail);
        child.stdin.on("error", fail);
        child.stderr.resume();
        createInterface({ input: child.stdout }).on("line", (line) => {
            if (this.child !== child) return;
            try {
                const event = JSON.parse(line);
                if (event.type === "bluetooth") {
                    this.pc = event.pc;
                    child.stdin.write("list\n");
                    this.poll = setInterval(() => {
                        if (!child.stdin.writableNeedDrain)
                            child.stdin.write(this.selected ? "check\n" : "list\n");
                    }, 1200);
                } else if (event.type === "hosts") {
                    this.hosts = event.hosts;
                    if (!this.selected) this.notify({ type: "searching", pc: this.pc, hosts: this.hosts });
                } else if (event.type === "selected" && this.selected) {
                    this.active = true;
                    this.notify({ type: "connected", name: this.selected.name });
                } else fail();
            } catch {
                fail();
            }
        });
    }

    command(m: Command) {
        if (m.type === "pair") return this.start();
        if (m.type === "release") return this.stop();
        const pipe = this.child?.stdin;
        if (!pipe?.writable) return;
        if (m.type === "select" && !this.selected) {
            const host = this.hosts.find((item) => item.id === m.id);
            if (!host || /[\r\n]/.test(host.id)) return this.stop(true);
            this.selected = host;
            pipe.write("select " + host.id + "\n");
            return;
        }
        if (!this.active || (m.type !== "keys" && m.type !== "pointer")) return;
        const values = m.report;
        if (!Array.isArray(values) || !values.every(Number.isInteger)) return;
        if (m.type === "keys") {
            const [mask = -1, ...keys] = values;
            if (mask >= 0 && mask <= 255 && keys.length <= 6 && keys.every((k) => k >= 4 && k <= 101))
                pipe.write("K " + values.join(" ") + "\n");
        } else {
            const [buttons = -1, x = -1, y = -1, wheel = 128] = values;
            if (
                values.length === 4 &&
                buttons >= 0 &&
                buttons < 8 &&
                x >= 0 &&
                x <= 32767 &&
                y >= 0 &&
                y <= 32767 &&
                Math.abs(wheel) <= 127
            )
                pipe.write("M " + values.join(" ") + "\n");
        }
    }
}
