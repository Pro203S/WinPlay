import { createRoot } from "react-dom/client";
import type { WinPlay } from "../../shared/protocol";
import { App } from "./App";
import "./styles/theme.css";

declare global {
    interface Window {
        winplay: WinPlay;
    }
}

createRoot(document.getElementById("root")!).render(<App />);
