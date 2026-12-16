import { useEffect, useRef, useState, type ReactNode } from "react";
import { ArrowRight, Bluetooth, X } from "lucide-react";
import type { ReceiverState, InputState } from "../../../shared/protocol";
import styles from "../styles/dialog.module.css";

function Dialog({ title, close, children }: { title: string; close: () => void; children: ReactNode }) {
    const ref = useRef<HTMLDialogElement>(null);
    useEffect(() => {
        const dialog = ref.current!;
        dialog.showModal();
        return () => dialog.close();
    }, []);
    return (
        <dialog ref={ref} aria-label={title} onCancel={close} className={styles.dialog}>
            <header>
                <h2>{title}</h2>
                <button aria-label="닫기" onClick={close}>
                    <X />
                </button>
            </header>
            {children}
        </dialog>
    );
}

interface DialogProps {
    state: ReceiverState;
    close: () => void;
}

export function Settings({ state, close }: DialogProps) {
    const [name, setName] = useState(state.name);
    const [size, setSize] = useState(state.size);
    const [invalid, setInvalid] = useState("");
    useEffect(
        () =>
            window.winplay.subscribe((event) => {
                if (event.type === "invalid") setInvalid(event.message);
                if (event.type === "state" && ["starting", "preview"].includes(event.value.phase)) close();
            }),
        [close],
    );
    return (
        <Dialog title="수신 설정" close={close}>
            <form
                onSubmit={(e) => {
                    e.preventDefault();
                    window.winplay.send({ type: "settings", name: name.trim(), size });
                }}
            >
                <label>
                    화면 미러링에 표시할 이름
                    <input maxLength={48} value={name} required onChange={(e) => setName(e.target.value)} />
                </label>
                <label>
                    요청 해상도
                    <select value={size} onChange={(e) => setSize(e.target.value)}>
                        {["1280x720", "1920x1080", "2560x1440"].map((value) => (
                            <option key={value} value={value}>
                                {value.replace("x", " × ")}
                            </option>
                        ))}
                    </select>
                </label>
                <p>설정을 변경하면 현재 연결이 끊기고 수신기가 다시 시작됩니다.</p>
                {invalid && <p role="alert">{invalid}</p>}
                <button
                    className={styles.primary}
                    disabled={name.trim() === state.name && size === state.size}
                >
                    변경 적용
                </button>
            </form>
        </Dialog>
    );
}

export function Help({ state, close }: DialogProps) {
    return (
        <Dialog title="연결 도움말" close={close}>
            <ol>
                <li>
                    두 기기를 같은 네트워크에 연결하고 Windows 방화벽에서 AirPlay.exe의 개인 네트워크 접근을
                    허용하세요.
                </li>
                <li>
                    Mac 제어 센터에서 화면 미러링을 열어 <b>{state.name}</b>를 선택하고 WinPlay에 뜨는 코드를
                    입력하세요.
                </li>
                <li>
                    디스플레이 설정에서 확장 또는 미러링을 선택하세요. Windows 키보드와 마우스는 영상 아래의
                    입력 연결에서 설정할 수 있습니다.
                </li>
            </ol>
            <p>F11로 전체 화면을 전환하고 Esc로 입력 제어를 해제합니다.</p>
            <div className={styles.network}>
                {state.addresses.join(" · ") || "네트워크 연결 확인 필요"}
                <br />
                AirPlay TCP　{state.port || "—"}
            </div>
            <button
                className={styles.primary}
                onClick={() => {
                    close();
                    window.winplay.send({ type: "restart" });
                }}
            >
                수신기 다시 시작
            </button>
        </Dialog>
    );
}

export function Pairing({ input, close }: { input: InputState; close: () => void }) {
    return (
        <Dialog title="키보드와 마우스 연결" close={close}>
            {input.type === "error" ? (
                <p role="alert">
                    연결을 열 수 없습니다. 이 PC에서 Bluetooth가 켜져 있고 LE 주변 장치 모드를 지원하는지
                    확인하세요.
                </p>
            ) : input.type === "searching" ? (
                <>
                    <p>
                        Mac의 시스템 설정 → Bluetooth에서 <b>{input.pc}</b>를 연결한 뒤 아래에서 Mac을
                        선택하세요.
                    </p>
                    <div className={styles.hosts}>
                        {input.hosts.length ? (
                            input.hosts.map((host) => (
                                <button
                                    key={host.id}
                                    onClick={() => window.winplay.send({ type: "select", id: host.id })}
                                >
                                    <Bluetooth />
                                    {host.name}
                                    <ArrowRight />
                                </button>
                            ))
                        ) : (
                            <p>페어링한 Mac을 기다리는 중…</p>
                        )}
                    </div>
                </>
            ) : (
                <p>Bluetooth를 준비하고 있습니다…</p>
            )}
            <p>이전 버전에서 연결한 PC라면 Mac의 Bluetooth 목록에서 해당 기기를 지우고 다시 페어링하세요.</p>
        </Dialog>
    );
}
