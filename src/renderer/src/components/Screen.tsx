import { createPortal } from "react-dom";
import { useEffect, useState, type RefObject } from "react";
import { Check, Crosshair, Maximize, Minimize, MousePointer2, Unplug, X } from "lucide-react";
import {
    calibrate,
    clamp,
    identity,
    position,
    sendPointer,
    targets,
    type Mapping,
    type Point,
} from "../hooks/coordinates";
import { usePointer } from "../hooks/usePointer";
import styles from "../styles/screen.module.css";

interface Props {
    canvas: RefObject<HTMLCanvasElement | null>;
    width: number;
    height: number;
    device: string;
    fps: number;
    connected: string | null;
    fullscreen: boolean;
}

function readMapping(key: string): Mapping {
    try {
        const stored = JSON.parse(localStorage.getItem(key) ?? "null");
        if ([stored.min.x, stored.min.y, stored.max.x, stored.max.y].every(Number.isFinite)) return stored;
    } catch {
        /* No saved calibration for this display. */
    }
    return identity;
}

function Calibration({ done }: { done: (value: Mapping | null) => void }) {
    const [first, setFirst] = useState<Point>();
    const [point, setPoint] = useState(targets[0]);
    const [invalid, setInvalid] = useState(false);
    const goal = first ? targets[1] : targets[0];

    function next() {
        if (!first) {
            setFirst(point);
            setPoint(targets[1]);
        } else {
            const result = calibrate(first, point);
            if (result) done(result);
            else setInvalid(true);
        }
    }
    useEffect(() => {
        sendPointer(point);
    }, [point]);
    useEffect(() => {
        function adjust(e: KeyboardEvent) {
            if (e.code === "Enter" && !e.repeat) {
                e.preventDefault();
                next();
                return;
            }
            const amount = e.shiftKey ? 0.01 : 0.0005;
            const x = e.code === "ArrowRight" ? 1 : e.code === "ArrowLeft" ? -1 : 0;
            const y = e.code === "ArrowDown" ? 1 : e.code === "ArrowUp" ? -1 : 0;
            if (!x && !y) return;
            e.preventDefault();
            setPoint((p) => ({ x: clamp(p.x + x * amount), y: clamp(p.y + y * amount) }));
            setInvalid(false);
        }
        window.addEventListener("keydown", adjust);
        return () => window.removeEventListener("keydown", adjust);
    });

    return (
        <div
            className={styles.calibration}
            onPointerDown={(e) => {
                if (e.target !== e.currentTarget) return;
                const value = position(e.currentTarget.getBoundingClientRect(), e.nativeEvent, false);
                if (value) setPoint(value);
                setInvalid(false);
            }}
        >
            <div className={styles.marker} style={{ left: goal.x * 100 + "%", top: goal.y * 100 + "%" }} />
            <div className={styles.calibrationPanel}>
                <strong>위치 보정　{first ? 2 : 1} / 2</strong>
                <p>
                    {invalid
                        ? "두 점의 위치가 맞지 않습니다. 첫 점부터 다시 맞춰 주세요."
                        : "화면을 누르거나 방향키로 Mac 포인터 끝을 원 중앙에 맞추세요. Shift를 누르면 크게 움직입니다."}
                </p>
                <div className={styles.buttons}>
                    <button onClick={() => done(null)}>취소</button>
                    {invalid ? (
                        <button
                            onClick={() => {
                                setInvalid(false);
                                setFirst(undefined);
                                setPoint(targets[0]);
                            }}
                        >
                            처음부터
                        </button>
                    ) : (
                        <button className={styles.action} onClick={next}>
                            {first ? "저장" : "다음"} ↵
                        </button>
                    )}
                </div>
            </div>
        </div>
    );
}

function PointerSession({
    canvas,
    connected,
    storageKey,
    fullscreen,
    strip,
}: Pick<Props, "canvas" | "connected" | "fullscreen"> & { storageKey: string; strip: HTMLDivElement }) {
    const [mapping, setMapping] = useState(() => readMapping(storageKey));
    const [mode, setMode] = useState<"preview" | "calibrate" | "direct">("preview");
    usePointer(canvas, mode === "calibrate" ? "off" : mode, mapping);

    function save(value: Mapping) {
        setMapping(value);
        localStorage.setItem(storageKey, JSON.stringify(value));
    }
    if (mode === "calibrate")
        return (
            <Calibration
                done={(value) => {
                    if (value) save(value);
                    setMode("preview");
                }}
            />
        );
    if (fullscreen && mode === "direct") return null;
    return createPortal(
        <div className={styles.inputStrip}>
            {mode === "preview" ? (
                <>
                    <span>
                        두 포인터가 겹치는지 확인하세요. 다른 화면에 있다면 Mac에서 이 화면을 주 디스플레이로
                        지정하세요.
                    </span>
                    {mapping !== identity && <button onClick={() => save(identity)}>초기화</button>}
                    <button onClick={() => setMode("calibrate")}>
                        <Crosshair />
                        보정
                    </button>
                    <button className={styles.action} onClick={() => setMode("direct")}>
                        <Check />
                        위치 일치
                    </button>
                </>
            ) : (
                <>
                    <span>
                        <i />
                        {connected} 제어 중　·　Esc로 해제
                    </span>
                    <button onClick={() => setMode("preview")}>
                        <Crosshair />
                        위치 확인
                    </button>
                </>
            )}
            <button
                title="입력 해제"
                aria-label="입력 해제"
                onClick={() => window.winplay.send({ type: "release" })}
            >
                <X />
            </button>
        </div>,
        strip,
    );
}

export function Screen({ canvas, width, height, device, fps, connected, fullscreen }: Props) {
    const [strip, setStrip] = useState<HTMLDivElement | null>(null);
    const key = JSON.stringify(["winplayPointer", device, connected, width, height]);
    return (
        <div className={styles.surface} hidden={!width}>
            <div ref={setStrip} />
            <div className={styles.stage}>
                <div
                    className={styles.frame}
                    style={{
                        width: `min(100cqw, ${height ? (width / height) * 100 : 100}cqh)`,
                        aspectRatio: `${width || 1} / ${height || 1}`,
                    }}
                >
                    <canvas ref={canvas} tabIndex={0} aria-label="Mac 공유 화면" />
                    {connected && strip && (
                        <PointerSession
                            strip={strip}
                            key={key}
                            canvas={canvas}
                            connected={connected}
                            storageKey={key}
                            fullscreen={fullscreen}
                        />
                    )}
                </div>
            </div>
            {!fullscreen && (
                <div className={styles.toolbar}>
                    <span className={styles.stats}>
                        {width} × {height}　·　{fps} fps
                    </span>
                    <div className={styles.buttons}>
                        {!connected && (
                            <button onClick={() => window.winplay.send({ type: "pair" })}>
                                <MousePointer2 />
                                입력 연결
                            </button>
                        )}
                        <button onClick={() => window.winplay.send({ type: "restart" })}>
                            <Unplug />
                            연결 끊기
                        </button>
                        <button
                            title="전체 화면 (F11)"
                            aria-label="전체 화면"
                            onClick={() => window.winplay.send({ type: "fullscreen" })}
                        >
                            <Maximize />
                        </button>
                    </div>
                </div>
            )}
            {fullscreen && !connected && (
                <button
                    className={styles.exit}
                    title="전체 화면 종료 (Esc)"
                    onClick={() => window.winplay.send({ type: "fullscreen" })}
                >
                    <Minimize />
                </button>
            )}
        </div>
    );
}
