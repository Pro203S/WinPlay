import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { join } from "node:path";
import type { Command, Notice, ReceiverState, Phase } from "../shared/protocol";
import { Control } from "./control";
import { load, localAddresses, save, settings } from "./settings";
import { readEvents, VideoStream } from "./video";

const errors: Record<number, string> = {
    2: "수신기 실행 옵션을 확인하세요.",
    3: "AirPlay를 초기화할 수 없습니다.",
    4: "기기 검색을 시작하지 못했습니다. 네트워크와 Windows 방화벽을 확인하세요.",
    5: "AirPlay 수신 포트를 열 수 없습니다.",
};

export class Session {
    private config = load();
    private state: ReceiverState = {
        name: this.config.name,
        size: this.config.size,
        phase: "starting",
        device: "",
        code: "",
        port: 0,
        message: "",
        addresses: localAddresses(),
    };
    private child?: ChildProcessWithoutNullStreams;
    private retry?: NodeJS.Timeout;
    private timeout?: NodeJS.Timeout;
    private stopping = false;
    private restartRequested = false;
    private stream?: VideoStream;
    private control: Control;

    constructor(
        private runtime: string,
        private notify: (event: Notice) => void,
        private frame: (data: Buffer) => void,
    ) {
        this.control = new Control(join(runtime, "WinPlay.Input.exe"), (value) =>
            notify({ type: "input", value }),
        );
    }

    private update(phase: Phase, message = "") {
        if (phase !== "live") this.control.stop();
        if (phase !== "pairing") this.state.code = "";
        clearTimeout(this.timeout);
        if (phase === "pairing" || phase === "connecting") {
            this.timeout = setTimeout(() => this.restart(), phase === "pairing" ? 90000 : 30000);
        }
        this.state.phase = phase;
        this.state.message = message;
        this.notify({ type: "state", value: this.state });
    }

    command(m: Command) {
        if (m.type === "ready") {
            this.release();
            this.notify({ type: "state", value: this.state });
            this.stream?.replay();
        } else if (m.type === "sync") {
            this.stream?.replay();
        } else if (m.type === "settings") {
            const value = settings(m.name, m.size);
            if (!value)
                return this.notify({
                    type: "invalid",
                    message: "이름은 한글 16자 또는 영문 48자 이내로 입력하세요.",
                });
            const next = { ...value, id: this.config.id };
            try {
                save(next);
            } catch {
                return this.notify({
                    type: "invalid",
                    message: "Windows 사용자 폴더에 설정을 저장하지 못했습니다.",
                });
            }
            this.config = next;
            this.restart();
        } else if (m.type === "restart") this.restart();
        else if (this.state.phase === "live") this.control.command(m);
    }

    blur() {
        this.control.blur();
    }

    release() {
        this.control.stop();
    }

    private receive(kind: string, data: Buffer) {
        if (kind === "A") {
            this.state.port = data.readUInt16BE();
            if (this.state.phase === "starting") this.update("waiting");
        } else if (kind === "P") {
            this.state.code = data.toString("ascii");
            this.update("pairing");
        } else if (kind === "C") {
            this.state.device = data
                .toString()
                .replace(/[\x00-\x1f\x7f]/g, "")
                .slice(0, 64);
            this.update("connecting");
        } else if (kind === "B" || kind === "R") {
            this.stream = undefined;
            this.update(kind === "B" ? "paused" : "connecting");
        } else if (kind === "V") {
            this.stream ??= new VideoStream(this.frame, () => this.update("live"));
            this.stream.push(data);
        }
    }

    start() {
        if (this.stopping || this.child) return;
        this.restartRequested = false;
        const { name, size, id } = this.config;
        Object.assign(this.state, { name, size, device: "", port: 0, addresses: localAddresses() });
        if (process.platform !== "win32") return this.update("preview");
        this.update("starting");
        const child = (this.child = spawn(join(this.runtime, "AirPlay.exe"), [name, id, ...size.split("x")], {
            windowsHide: true,
        }));
        const started = Date.now();
        child.stderr.on("data", (chunk) => console.warn(chunk.toString().trim()));
        child.stdin.on("error", () => child.kill());
        child.once("error", () => {
            if (this.child !== child) return;
            this.child = undefined;
            this.update("error", "AirPlay.exe를 열 수 없습니다. 압축 파일 전체를 풀고 다시 실행하세요.");
        });
        readEvents(child.stdout, (kind, data) => {
            if (this.child === child && !this.restartRequested && !this.stopping) this.receive(kind, data);
        }).catch(() => child.kill());
        child.once("close", (code) => {
            if (this.child !== child) return;
            this.child = this.stream = undefined;
            if (this.stopping) return;
            if (!this.restartRequested && (code !== 0 || Date.now() - started < 500)) {
                this.update("error", errors[code ?? -1] ?? "수신기가 종료됐습니다. 다시 시작해 주세요.");
            } else {
                this.update("starting");
                this.retry = setTimeout(() => this.start(), 550);
            }
        });
    }

    private stopChild() {
        this.stream = undefined;
        this.release();
        clearTimeout(this.timeout);
        clearTimeout(this.retry);
        const child = this.child;
        if (!child) return;
        child.stdin.end();
        setTimeout(() => {
            if (child.exitCode === null) child.kill();
        }, 1800).unref();
    }

    private restart() {
        if (this.stopping) return;
        this.restartRequested = true;
        this.update("starting");
        this.stopChild();
        if (!this.child) this.start();
    }

    close() {
        this.stopping = true;
        this.stopChild();
    }
}
