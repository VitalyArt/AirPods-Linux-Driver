import { useState, useEffect } from "react";
import {
    Headphones,
    Ear,
    ArrowUpRight,
    Settings2,
    AudioLines,
} from "lucide-react";
const profiles = {
    pro: {
        name: "AirPods Pro 2",
        modes: ["anc", "transparent", "adaptive", "off"],
        charge: [94, 87, 62],
    },
    four: { name: "AirPods 4", modes: [], charge: [81, 79, 48] },
    max: {
        name: "AirPods Max",
        modes: ["anc", "transparent", "off"],
        charge: [73],
    },
};
type Model = keyof typeof profiles;
export default function Demo({
    ru,
    home,
    full = false,
}: {
    ru: boolean;
    home: string;
    full?: boolean;
}) {
    const t = (a: string, b: string) => (ru ? b : a);
    const [id, setId] = useState<Model>("pro"),
        [mode, setMode] = useState("transparent"),
        [tab, setTab] = useState(0);
    const [prefs, setPrefs] = useState<Record<string, boolean>>({
        pause: true,
        login: true,
        conversation: true,
    });
    const profile = profiles[id];
    function choose(key: Model, wanted: string) {
        setId(key);
        setMode(
            (profiles[key].modes as string[]).includes(wanted)
                ? wanted
                : profiles[key].modes[0] || "",
        );
    }
    useEffect(() => {
        if (!full) return;
        const params = new URLSearchParams(location.search),
            key = params.get("model") || "pro";
        choose(
            Object.hasOwn(profiles, key) ? (key as Model) : "pro",
            params.get("mode") || "transparent",
        );
        setPrefs((p) => ({ ...p, conversation: params.get("voice") !== "0" }));
    }, [full]);
    const modes: Record<string, string> = {
        anc: t("Noise cancellation", "Шумоподавление"),
        transparent: t("Transparency", "Прозрачность"),
        adaptive: t("Adaptive", "Адаптивный"),
        off: t("Off", "Выкл."),
    };
    const toggle = (key: string, label: string) => (
        <button
            className="switch"
            role="switch"
            aria-checked={!!prefs[key]}
            onClick={() => setPrefs({ ...prefs, [key]: !prefs[key] })}
        >
            {label}
            <i />
        </button>
    );
    const query = new URLSearchParams({
        model: id,
        mode,
        voice: prefs.conversation ? "1" : "0",
    });
    return (
        <div
            className={
                "demo " + (full ? "full " : "") + (prefs.light ? "light" : "")
            }
            onKeyDown={(e) => {
                if (e.key === "Escape") setTab(0);
            }}
        >
            <div className="row">
                {id === "max" ? <Headphones /> : <Ear />}
                <select
                    aria-label={t("Model", "Модель")}
                    value={id}
                    onChange={(e) => choose(e.target.value as Model, mode)}
                >
                    {Object.entries(profiles).map(([key, p]) => (
                        <option key={key} value={key}>
                            {p.name}
                        </option>
                    ))}
                </select>
                <small>{t("Demo", "Демо")}</small>
            </div>
            {full && (
                <div className="row tabs">
                    {[
                        t("Overview", "Обзор"),
                        t("Device", "Устройство"),
                        t("Settings", "Настройки"),
                    ].map((x, i) => (
                        <button
                            key={x}
                            aria-pressed={tab === i}
                            onClick={() => setTab(i)}
                        >
                            {x}
                        </button>
                    ))}
                </div>
            )}
            {tab === 0 ? (
                <>
                    <div className="row levels">
                        {profile.charge.map((v, i) => (
                            <div key={i}>
                                {id === "max"
                                    ? t("Headphones", "Наушники")
                                    : [
                                          t("Left", "Левый"),
                                          t("Right", "Правый"),
                                          t("Case", "Кейс"),
                                      ][i]}
                                <strong>{v}%</strong>
                                <meter value={v} max="100" />
                            </div>
                        ))}
                    </div>
                    {mode ? (
                        <>
                            <div className="row">
                                <AudioLines size={18} />
                                {t("Listening mode", "Режим прослушивания")}
                            </div>
                            <div className="modes">
                                {profile.modes.map((k) => (
                                    <button
                                        key={k}
                                        aria-pressed={mode === k}
                                        onClick={() => setMode(k)}
                                    >
                                        {modes[k]}
                                    </button>
                                ))}
                            </div>
                        </>
                    ) : (
                        <div className="note">
                            {t(
                                "AirPods 4 without noise cancellation",
                                "AirPods 4 без шумоподавления",
                            )}
                        </div>
                    )}
                    {id === "pro" &&
                        toggle(
                            "conversation",
                            t(
                                "Conversation Awareness",
                                "Распознавание разговора",
                            ),
                        )}
                    {id === "four" &&
                        toggle("pause", t("Automatic pause", "Автопауза"))}
                    {full && (
                        <div className="note">
                            {t(
                                "Simulated controls and battery levels. Your headphones are unaffected.",
                                "Демонстрационные данные. Настройки реальных наушников не меняются.",
                            )}
                        </div>
                    )}
                </>
            ) : tab === 1 ? (
                <>
                    <div className="row">
                        <Settings2 />
                        {profile.name}
                    </div>
                    {toggle("pause", t("Automatic pause", "Автопауза"))}
                    {id === "pro" &&
                        toggle(
                            "personal",
                            t("Personalized volume", "Персональная громкость"),
                        )}
                    {id !== "max" &&
                        toggle(
                            "stem",
                            t("Stem track controls", "Смена трека нажатием"),
                        )}
                </>
            ) : (
                <>
                    {toggle("light", t("Light theme", "Светлая тема"))}
                    {toggle("login", t("Start at login", "Автозапуск"))}
                    {toggle("tray", t("Battery text in tray", "Заряд в трее"))}
                    {toggle(
                        "updates",
                        t("Check for updates", "Проверять обновления"),
                    )}
                </>
            )}
            {!full && (
                <a href={home + "simulator/?" + query}>
                    {t("Open simulator", "Открыть симулятор")}
                    <ArrowUpRight size={17} />
                </a>
            )}
        </div>
    );
}
