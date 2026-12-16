import { defineConfig } from "electron-vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
    main: {},
    preload: {},
    renderer: {
        plugins: [
            react(),
            {
                name: "winplay-dev-refresh",
                apply: "serve",
                transformIndexHtml(html) {
                    return html
                        .replace("script-src 'self'", "script-src 'self' 'unsafe-inline'")
                        .replace(
                            "connect-src 'none'",
                            "connect-src 'self' ws://127.0.0.1:* ws://localhost:*",
                        );
                },
            },
        ],
        server: { host: "127.0.0.1" },
    },
});
