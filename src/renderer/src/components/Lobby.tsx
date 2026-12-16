import { ChevronRight, Copy, Monitor, Pencil, Wifi, WifiOff } from "lucide-react";
import type { ReceiverState } from "../../../shared/protocol";
import styles from "../styles/lobby.module.css";

function Displays() {
    return (
        <svg className={styles.displays} viewBox="0 0 376 170" aria-hidden="true">
            <defs>
                <linearGradient id="glass" x2="0.35" y2="1">
                    <stop stopColor="#dbedff" />
                    <stop offset="1" stopColor="#9ec2ff" />
                </linearGradient>
                <linearGradient id="wave" x2=".75" y2="1">
                    <stop stopColor="#70d4fd" />
                    <stop offset=".58" stopColor="#4889ff" />
                    <stop offset="1" stopColor="#2845d2" />
                </linearGradient>
                <linearGradient id="stand" x2="0" y2="1">
                    <stop stopColor="#96a2b7" />
                    <stop offset=".78" stopColor="#e6ecf4" />
                    <stop offset="1" stopColor="#bdc9dc" />
                </linearGradient>
                <linearGradient id="case" x2=".3" y2="1">
                    <stop stopColor="#41536b" />
                    <stop offset="1" stopColor="#111c2b" />
                </linearGradient>
                <symbol id="wallpaper" viewBox="0 0 160 98">
                    <path fill="url(#glass)" d="M0 0h160v98H0z" />
                    <path fill="url(#wave)" d="M0 85Q39 72 63 38T160 2V98H0Z" />
                    <path fill="#d2fcff" opacity=".62" d="M0 79Q39 105 78 56T160 20L160 98H0Z" />
                    <path fill="url(#wave)" d="M0 84Q46 106 96 56T160 42V98H0Z" />
                    <path fill="#3045d6" opacity=".54" d="M28 98C100 91 118 50 160 62V98Z" />
                </symbol>
                <clipPath id="portable">
                    <rect x="30" y="49" width="120" height="76" rx="4" />
                </clipPath>
                <clipPath id="desktop">
                    <rect x="216" y="23" width="152" height="96" rx="5" />
                </clipPath>
            </defs>
            <g className={styles.hardware}>
                <rect x="25" y="44" width="130" height="87" rx="8" fill="url(#case)" />
                <g clipPath="url(#portable)">
                    <use href="#wallpaper" x="26" y="47" width="130" height="80" />
                </g>
                <path d="M78 48h24v2q0 3-3 3H81q-3 0-3-3Z" fill="#344358" />
                <path fill="url(#stand)" d="M9 130h162v3q-1 5-12 5H21q-11 0-12-5Z" />
                <path fill="#8391a8" d="M74 130h32l-3 3H77Z" />
                <path d="M273 119h38l4 24h-46Z" fill="url(#stand)" />
                <rect x="260" y="142" width="64" height="4" rx="2" fill="#bcc8d9" />
                <rect x="210" y="17" width="164" height="108" rx="10" fill="url(#case)" />
                <g clipPath="url(#desktop)">
                    <use href="#wallpaper" x="212" y="21" width="162" height="100" />
                </g>
            </g>
            <g fill="currentColor">
                <circle cx="167" cy="82" r="2.8" />
                <circle cx="179" cy="82" r="2.8" />
                <path
                    d="m191 76 6 6-6 6"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="3.5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                />
            </g>
        </svg>
    );
}

export function Lobby({ state, error, edit }: { state: ReceiverState; error: boolean; edit: () => void }) {
    const { name, phase, device, size, message, code } = state;
    const waiting = phase === "waiting" || phase === "preview";
    const failed = phase === "error" || error;
    const heading = failed
        ? "연결을 확인해 주세요"
        : waiting
          ? name
          : phase === "pairing"
            ? code
            : device || name;
    const guide = error
        ? "영상을 재생할 수 없습니다. 수신 해상도를 낮춰 보세요."
        : phase === "error"
          ? message
          : phase === "preview"
            ? "디자인 미리보기입니다. AirPlay 수신은 Windows에서 실행됩니다."
            : phase === "pairing"
              ? "이 코드를 Mac의 AirPlay 암호 입력 창에 입력하세요."
              : waiting
                ? "Mac의 화면 미러링 목록에서 이 기기를 선택하세요."
                : phase === "paused"
                  ? "화면 공유가 잠시 멈췄습니다."
                  : phase === "starting"
                    ? "수신기를 준비하고 있습니다."
                    : "Mac에서 화면을 받고 있습니다.";
    return (
        <main className={styles.lobby}>
            <section className={styles.content}>
                <Displays />
                <div className={styles.label}>
                    {phase === "pairing" ? "AirPlay 연결 코드" : waiting ? "수신 기기" : "AirPlay"}
                </div>
                <h1 className={phase === "pairing" ? styles.code : undefined}>{heading}</h1>
                <p>{guide}</p>
                {waiting && (
                    <div className={styles.steps}>
                        제어 센터 <ChevronRight />
                        <Copy /> 화면 미러링 <ChevronRight />
                        <strong>{name}</strong>
                    </div>
                )}
                {failed && (
                    <button className={styles.retry} onClick={() => window.winplay.send({ type: "restart" })}>
                        다시 시작
                    </button>
                )}
                {["connecting", "paused", "pairing", "live"].includes(phase) && !failed && (
                    <button className={styles.retry} onClick={() => window.winplay.send({ type: "restart" })}>
                        연결 취소
                    </button>
                )}
            </section>
            <footer className={styles.footer}>
                <span>
                    {failed ? <WifiOff /> : <Wifi />}
                    {failed
                        ? "연결 오류"
                        : phase === "preview"
                          ? "미리보기"
                          : waiting
                            ? "연결 대기 중"
                            : phase === "starting"
                              ? "준비 중"
                              : "연결 중"}
                </span>
                <button onClick={edit} aria-label="수신 설정">
                    <Monitor />
                    {size.replace("x", " × ")}
                    <Pencil />
                </button>
            </footer>
        </main>
    );
}
