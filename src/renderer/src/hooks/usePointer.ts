import { useEffect, type RefObject } from "react";
import { mapPoint, position, sendPointer, type Mapping, type Point } from "./coordinates";
import { keyboard } from "./keyboard";

export function usePointer(
    ref: RefObject<HTMLCanvasElement | null>,
    mode: "off" | "preview" | "direct",
    mapping: Mapping,
) {
    useEffect(() => {
        if (mode === "off" || !ref.current) return;
        const canvas = ref.current;
        const direct = mode === "direct";
        const removeKeyboard = direct ? keyboard(canvas) : undefined;
        let last: Point | undefined;
        let pointer: number | null = null;
        let buttons = 0;
        let move = 0;
        let scroll = 0;
        const abort = new AbortController();
        const listeners = { signal: abort.signal };

        function flush(wheel = 0) {
            cancelAnimationFrame(move);
            move = 0;
            if (last) sendPointer(last, buttons, wheel);
        }

        function release() {
            cancelAnimationFrame(move);
            move = 0;
            if (buttons) {
                buttons = 0;
                flush();
            }
            const id = pointer;
            pointer = null;
            if (id !== null && canvas.hasPointerCapture(id)) canvas.releasePointerCapture(id);
        }

        function handle(event: PointerEvent) {
            if (!event.isPrimary || (pointer !== null && pointer !== event.pointerId)) return;
            const point = position(canvas.getBoundingClientRect(), event, pointer !== null);
            if (!point) return;
            event.preventDefault();
            last = mapPoint(point, mapping);
            if (event.type === "pointerdown") {
                if (!direct || !(event.buttons & 7)) return;
                canvas.focus({ preventScroll: true });
                pointer = event.pointerId;
                canvas.setPointerCapture(pointer);
                // Move before pressing, including when a touch has no hover event.
                flush();
                buttons = event.buttons & 7;
                flush();
            } else if (event.type === "pointerup") {
                release();
            } else {
                if (pointer !== null && (event.buttons & 7) !== buttons) {
                    buttons = event.buttons & 7;
                    flush();
                } else if (!move) move = requestAnimationFrame(() => flush());
            }
        }

        canvas.addEventListener("pointermove", handle, listeners);
        canvas.addEventListener("pointerdown", handle, listeners);
        canvas.addEventListener("pointerup", handle, listeners);
        canvas.addEventListener("pointercancel", release, listeners);
        canvas.addEventListener("lostpointercapture", release, listeners);
        canvas.addEventListener("contextmenu", (e) => e.preventDefault(), listeners);
        canvas.addEventListener(
            "wheel",
            (event) => {
                if (!direct) return;
                event.preventDefault();
                const point = position(canvas.getBoundingClientRect(), event, false);
                if (!point) return;
                last = mapPoint(point, mapping);
                scroll -= event.deltaY / (event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? 70 : 1);
                const lines = Math.trunc(scroll);
                if (lines) {
                    scroll -= lines;
                    flush(Math.max(-12, Math.min(12, lines)));
                }
            },
            { ...listeners, passive: false },
        );
        window.addEventListener("blur", release, listeners);
        if (direct) canvas.focus({ preventScroll: true });

        return () => {
            abort.abort();
            release();
            removeKeyboard?.();
        };
    }, [ref, mode, mapping]);
}
