export type Phase =
    "starting" | "waiting" | "pairing" | "connecting" | "live" | "paused" | "error" | "preview";
export interface ReceiverState {
    phase: Phase;
    name: string;
    size: string;
    device: string;
    code: string;
    message: string;
    addresses: string[];
    port: number;
}

export interface Host {
    id: string;
    name: string;
}

export type InputState =
    | { type: "idle" | "starting" | "error" }
    | { type: "searching"; pc: string; hosts: Host[] }
    | { type: "connected"; name: string };

export type Command =
    | { type: "ready" | "restart" | "fullscreen" | "sync" | "pair" | "release" }
    | { type: "select"; id: string }
    | { type: "settings"; name: string; size: string }
    | { type: "keys" | "pointer"; report: number[] };

export type Notice =
    | { type: "state"; value: ReceiverState }
    | { type: "input"; value: InputState }
    | { type: "invalid"; message: string }
    | { type: "fullscreen"; active: boolean };

export interface WinPlay {
    send(command: Command): void;
    subscribe(listener: (event: Notice) => void): () => void;
    frames(listener: (data: Uint8Array) => void): () => void;
}
