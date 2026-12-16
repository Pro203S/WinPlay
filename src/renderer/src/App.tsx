import { useEffect, useState } from "react";
import { CircleHelp, Settings2 } from "lucide-react";
import type { InputState, ReceiverState } from "../../shared/protocol";
import { Help, Pairing, Settings } from "./components/Dialogs";
import { Lobby } from "./components/Lobby";
import { Screen } from "./components/Screen";
import { useVideo } from "./hooks/useVideo";
import logo from "./logo.svg";
import styles from "./styles/app.module.css";

export function App() {
    const { canvas, dimensions, fps, error } = useVideo();
    const [state, setState] = useState<ReceiverState>();
    const [input, setInput] = useState<InputState>({ type: "idle" });
    const [fullscreen, setFullscreen] = useState(false);
    const [panel, setPanel] = useState<"settings" | "help" | "input" | null>(null);
    const connected = input.type === "connected" ? input.name : null;
    const live = state?.phase === "live" && dimensions.width > 0 && !error;

    function close() {
        if (panel === "input") window.winplay.send({ type: "release" });
        setPanel(null);
    }

    useEffect(() => {
        const off = window.winplay.subscribe((event) => {
            if (event.type === "state") {
                setState(event.value);
                if (event.value.phase !== "live") setInput({ type: "idle" });
                if (event.value.phase === "pairing") setPanel(null);
            } else if (event.type === "fullscreen") setFullscreen(event.active);
            else if (event.type === "input") {
                setInput(event.value);
                setPanel(["connected", "idle"].includes(event.value.type) ? null : "input");
            }
        });
        window.winplay.send({ type: "ready" });
        return off;
    }, []);

    useEffect(() => {
        if (!live && fullscreen) window.winplay.send({ type: "fullscreen" });
        function key(event: KeyboardEvent) {
            if (event.repeat || panel) return;
            if (event.code === "Escape" && connected) window.winplay.send({ type: "release" });
            else if ((event.code === "F11" && live) || (event.code === "Escape" && fullscreen)) {
                event.preventDefault();
                window.winplay.send({ type: "fullscreen" });
            }
        }
        window.addEventListener("keydown", key);
        return () => window.removeEventListener("keydown", key);
    }, [live, fullscreen, panel, connected]);

    return (
        <div className={styles.app}>
            {!fullscreen && (
                <header className={styles.titleBar} data-mac={navigator.platform.startsWith("Mac")}>
                    <div className={styles.brand}>
                        <img src={logo} alt="" />
                        WinPlay
                    </div>
                    <div className={styles.actions}>
                        <button
                            disabled={!!connected}
                            title="도움말"
                            aria-label="도움말"
                            onClick={() => setPanel("help")}
                        >
                            <CircleHelp />
                        </button>
                        <button
                            disabled={!!connected}
                            title="수신 설정"
                            aria-label="수신 설정"
                            onClick={() => setPanel("settings")}
                        >
                            <Settings2 />
                        </button>
                    </div>
                </header>
            )}
            {!live && state && <Lobby state={state} error={error} edit={() => setPanel("settings")} />}
            <Screen
                canvas={canvas}
                width={live ? dimensions.width : 0}
                height={dimensions.height}
                device={state?.device || ""}
                fps={fps}
                connected={connected}
                fullscreen={fullscreen}
            />
            {state && panel === "settings" && <Settings state={state} close={close} />}
            {state && panel === "help" && <Help state={state} close={close} />}
            {panel === "input" && <Pairing input={input} close={close} />}
        </div>
    );
}
