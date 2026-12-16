import { app, BrowserWindow, ipcMain, Menu } from "electron";
import { join } from "node:path";
import type { Command, Notice } from "../shared/protocol";
import { Session } from "./session";

function launch() {
    const isMac = process.platform === "darwin";
    const win = new BrowserWindow({
        width: 1080,
        height: 740,
        minWidth: 700,
        minHeight: 480,
        title: "WinPlay",
        backgroundColor: "#f5f7fa",
        show: false,
        titleBarStyle: "hidden",
        ...(isMac
            ? { trafficLightPosition: { x: 18, y: 21 } }
            : {
                  titleBarOverlay: { height: 55, color: "#f5f7fa", symbolColor: "#202632" },
              }),
        webPreferences: {
            preload: join(__dirname, "../preload/index.js"),
            contextIsolation: true,
            sandbox: true,
            nodeIntegration: false,
            backgroundThrottling: false,
        },
    });
    const view = win.webContents;
    view.setWindowOpenHandler(() => ({ action: "deny" }));
    view.on("will-navigate", (event) => event.preventDefault());
    view.session.setPermissionRequestHandler((_contents, _permission, callback) => callback(false));

    let ready = false;
    let frameId = 0;
    let acknowledged = 0;
    let waitForKey = true;

    function send(event: Notice) {
        if (!ready || view.isDestroyed()) return;
        if (event.type === "state" && event.value.phase !== "live") waitForKey = true;
        view.send("winplay:event", event);
    }

    const runtime = app.isPackaged
        ? join(process.resourcesPath, "runtime")
        : join(app.getAppPath(), "dist/runtime");
    const session = new Session(runtime, send, (data) => {
        if (!ready || view.isDestroyed()) return;
        // Throttle a stalled renderer without ever forwarding broken prediction chains.
        if (frameId - acknowledged >= 180) waitForKey = true;
        if (waitForKey && (data[0] !== 1 || frameId - acknowledged >= 180)) return;
        waitForKey = false;
        view.send("winplay:frame", data, ++frameId);
    });

    view.on("did-start-loading", () => {
        ready = false;
        session.release();
    });
    view.on("render-process-gone", () => session.release());
    win.on("blur", () => session.blur());
    win.on("enter-full-screen", () => send({ type: "fullscreen", active: true }));
    win.on("leave-full-screen", () => send({ type: "fullscreen", active: false }));
    ipcMain.on("winplay:ack", (event, id: number) => {
        if (
            event.senderFrame === view.mainFrame &&
            Number.isInteger(id) &&
            id > acknowledged &&
            id <= frameId
        )
            acknowledged = id;
    });
    ipcMain.on("winplay:command", (event, m: Command) => {
        if (event.senderFrame !== view.mainFrame || !m || typeof m.type !== "string") return;
        if (m.type === "ready") {
            ready = true;
            waitForKey = true;
            acknowledged = frameId;
            send({ type: "fullscreen", active: win.isFullScreen() });
        }
        if (m.type === "fullscreen") {
            win.setFullScreen(!win.isFullScreen());
            return;
        }
        if (!win.isFocused() && ["keys", "pointer", "pair", "select"].includes(m.type)) return;
        session.command(m);
    });
    win.once("ready-to-show", () => win.show());
    win.once("closed", () => {
        ready = false;
        session.close();
        app.quit();
    });
    app.on("second-instance", () => {
        if (win.isMinimized()) win.restore();
        win.focus();
    });
    session.start();
    if (!app.isPackaged && process.env.ELECTRON_RENDERER_URL) {
        void win.loadURL(process.env.ELECTRON_RENDERER_URL);
    } else void win.loadFile(join(__dirname, "../renderer/index.html"));
}

if (!app.requestSingleInstanceLock()) app.quit();
else
    app.whenReady().then(() => {
        Menu.setApplicationMenu(null);
        launch();
    });
