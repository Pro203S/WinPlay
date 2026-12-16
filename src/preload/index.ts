import { contextBridge, ipcRenderer } from "electron";
import type { WinPlay, Notice } from "../shared/protocol";

const api: WinPlay = {
    send(command) {
        ipcRenderer.send("winplay:command", command);
    },
    subscribe(listener) {
        const receive = (_: unknown, event: Notice) => listener(event);
        ipcRenderer.on("winplay:event", receive);
        return () => {
            ipcRenderer.removeListener("winplay:event", receive);
        };
    },
    frames(listener) {
        const receive = (_: unknown, data: Uint8Array, id: number) => {
            try {
                listener(data);
            } finally {
                ipcRenderer.send("winplay:ack", id);
            }
        };
        ipcRenderer.on("winplay:frame", receive);
        return () => {
            ipcRenderer.removeListener("winplay:frame", receive);
        };
    },
};
contextBridge.exposeInMainWorld("winplay", api);
