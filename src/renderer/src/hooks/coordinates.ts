export type Point = { x: number; y: number };
export type Mapping = { min: Point; max: Point };
export const identity: Mapping = { min: { x: 0, y: 0 }, max: { x: 1, y: 1 } };
export const targets: [Point, Point] = [
    { x: 0.12, y: 0.12 },
    { x: 0.88, y: 0.88 },
];
export const hidMax = 32767;
export const clamp = (n: number) => Math.min(1, Math.max(0, n));

// clientX/Y and the actual canvas rectangle are both in CSS pixels. The
// canvas itself has exactly the decoded frame's aspect ratio, with no bars.
export function position(rect: DOMRect, event: MouseEvent, capture: boolean): Point | null {
    if (!rect.width || !rect.height) return null;
    const x = (event.clientX - rect.left) / rect.width;
    const y = (event.clientY - rect.top) / rect.height;
    if (!capture && (x < 0 || x > 1 || y < 0 || y > 1)) return null;
    return { x: clamp(x), y: clamp(y) };
}

export function mapPoint(point: Point, { min, max }: Mapping): Point {
    return {
        x: clamp(min.x + point.x * (max.x - min.x)),
        y: clamp(min.y + point.y * (max.y - min.y)),
    };
}

// Fit the range of HID positions corresponding to this display. Store values
// normalized to the display so resize, fullscreen and DPI changes need no recalibration.
export function calibrate(first: Point, last: Point): Mapping | null {
    const scaleX = (last.x - first.x) / (targets[1].x - targets[0].x);
    const scaleY = (last.y - first.y) / (targets[1].y - targets[0].y);
    const min = { x: first.x - targets[0].x * scaleX, y: first.y - targets[0].y * scaleY };
    const max = { x: min.x + scaleX, y: min.y + scaleY };
    if (scaleX < 0.05 || scaleY < 0.05 || min.x < -0.03 || min.y < -0.03 || max.x > 1.03 || max.y > 1.03)
        return null;
    return { min, max };
}

export function sendPointer(point: Point, buttons = 0, wheel = 0) {
    const x = Math.round(clamp(point.x) * hidMax);
    const y = Math.round(clamp(point.y) * hidMax);
    window.winplay.send({ type: "pointer", report: [buttons & 7, x, y, wheel] });
}
