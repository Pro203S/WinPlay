const modifiers = [
    "ControlLeft",
    "ShiftLeft",
    "AltLeft",
    "MetaLeft",
    "ControlRight",
    "ShiftRight",
    "AltRight",
    "MetaRight",
];
const codes = new Map<string, number>();
function assign(first: number, list: string[]) {
    list.forEach((key, i) => codes.set(key, first + i));
}
assign(
    4,
    [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((c) => "Key" + c),
);
assign(
    30,
    [..."1234567890"].map((c) => "Digit" + c),
);
assign(40, [
    "Enter",
    "Escape",
    "Backspace",
    "Tab",
    "Space",
    "Minus",
    "Equal",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "IntlHash",
    "Semicolon",
    "Quote",
    "Backquote",
    "Comma",
    "Period",
    "Slash",
    "CapsLock",
]);
assign(
    58,
    Array.from({ length: 12 }, (_, i) => "F" + (i + 1)),
);
assign(70, [
    "PrintScreen",
    "ScrollLock",
    "Pause",
    "Insert",
    "Home",
    "PageUp",
    "Delete",
    "End",
    "PageDown",
    "ArrowRight",
    "ArrowLeft",
    "ArrowDown",
    "ArrowUp",
    "NumLock",
    "NumpadDivide",
    "NumpadMultiply",
    "NumpadSubtract",
    "NumpadAdd",
    "NumpadEnter",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
    "Numpad8",
    "Numpad9",
    "Numpad0",
    "NumpadDecimal",
    "IntlBackslash",
    "ContextMenu",
]);

export function keyboard(canvas: HTMLCanvasElement) {
    const held = new Set<string>();
    function update() {
        const mask = modifiers.reduce((bits, code, i) => (held.has(code) ? bits | (1 << i) : bits), 0);
        const usages = Array.from(held)
            .flatMap((code) => codes.get(code) ?? [])
            .slice(0, 6);
        window.winplay.send({ type: "keys", report: [mask, ...usages] });
    }
    function key(event: KeyboardEvent) {
        if (event.code === "Escape" || event.code === "F11") return;
        event.preventDefault();
        if (event.repeat) return;
        if (event.type === "keydown") held.add(event.code);
        else held.delete(event.code);
        update();
    }
    function release() {
        if (!held.size) return;
        held.clear();
        update();
    }
    canvas.addEventListener("keydown", key);
    canvas.addEventListener("keyup", key);
    canvas.addEventListener("blur", release);
    return () => {
        release();
        canvas.removeEventListener("keydown", key);
        canvas.removeEventListener("keyup", key);
        canvas.removeEventListener("blur", release);
    };
}
