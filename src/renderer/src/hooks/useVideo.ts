import { useEffect, useRef, useState } from "react";

export function useVideo() {
    const canvas = useRef<HTMLCanvasElement>(null);
    const [dimensions, setDimensions] = useState({ width: 0, height: 0 });
    const [fps, setFps] = useState(0);
    const [error, setError] = useState(false);
    useEffect(() => {
        const screen = canvas.current!;
        const context = screen.getContext("2d", { alpha: false, desynchronized: true })!;
        let decoder: VideoDecoder | undefined;
        let codec = "";
        let failures = 0;
        let frames = 0;
        let timer: number | undefined;
        let timestamp = 0;
        let started = false;

        function reset() {
            if (decoder && decoder.state !== "closed") decoder.close();
            decoder = undefined;
            clearTimeout(timer);
        }

        function retry() {
            reset();
            if (++failures >= 3) setError(true);
            else timer = window.setTimeout(() => window.winplay.send({ type: "sync" }), 300);
        }

        function draw(frame: VideoFrame) {
            try {
                const { displayWidth: width, displayHeight: height } = frame;
                if (!started || screen.width !== width || screen.height !== height) {
                    screen.width = width;
                    screen.height = height;
                    setDimensions({ width, height });
                    started = true;
                }
                context.drawImage(frame, 0, 0, width, height);
                failures = 0;
                frames++;
            } finally {
                frame.close();
            }
        }

        const off = window.winplay.frames((data) => {
            if (data.byteLength < 9 || failures >= 3) return;
            const key = data[0] === 1;
            try {
                if (key) {
                    const next =
                        "avc1." +
                        Array.from(data.subarray(1, 4), (v) => v.toString(16).padStart(2, "0")).join("");
                    if (!decoder || codec !== next || decoder.decodeQueueSize > 10) {
                        reset();
                        codec = next;
                        decoder = new VideoDecoder({ output: draw, error: retry });
                        decoder.configure({ codec, optimizeForLatency: true });
                    }
                }
                if (decoder?.state !== "configured") return;
                if (decoder.decodeQueueSize > 180) return retry();
                timestamp = Math.max(timestamp + 1, Math.round(performance.now() * 1000));
                decoder.decode(
                    new EncodedVideoChunk({ type: key ? "key" : "delta", data: data.subarray(4), timestamp }),
                );
            } catch {
                retry();
            }
        });
        const offState = window.winplay.subscribe((event) => {
            if (event.type !== "state" || event.value.phase === "live") return;
            reset();
            started = false;
            failures = frames = 0;
            screen.width = 0;
            setDimensions({ width: 0, height: 0 });
            setError(false);
        });
        const stats = window.setInterval(() => {
            setFps(frames);
            frames = 0;
        }, 1000);
        return () => {
            off();
            offState();
            clearInterval(stats);
            reset();
        };
    }, []);
    return { canvas, dimensions, fps, error };
}
