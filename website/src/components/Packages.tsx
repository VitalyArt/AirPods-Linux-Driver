import { useState, useEffect } from "react";
import { Download, Copy } from "lucide-react";
import release from "../release.json";
import { pick, repo } from "../packages.mjs";
export default function Packages({ ru }: { ru: boolean }) {
    const t = (a: string, b: string) => (ru ? b : a);
    const [format, setFormat] = useState(""),
        [arch, setArch] = useState(""),
        [status, setStatus] = useState("");
    useEffect(() => {
        const ua = navigator.userAgent;
        if (!/Linux/.test(ua) || /Android/.test(ua)) return;
        if (/aarch64|arm64/i.test(ua)) setArch("arm");
        else if (/x86_64|amd64/i.test(ua)) setArch("intel");
        if (/Ubuntu/.test(ua)) setFormat("DEB");
        if (/Fedora/.test(ua)) setFormat("RPM");
    }, []);
    const pkg =
        arch && format ? pick(release, format, arch === "arm") : undefined;
    return (
        <section className="paper">
            <small>AirPods for Linux · {release.tag}</small>
            <h3>
                {t("Choose your Linux package", "Выберите сборку для Linux")}
            </h3>
            <p>
                {t(
                    "Check the suggested values. Run uname -m in a terminal if unsure about your CPU.",
                    "Проверьте предложенные значения. Узнать архитектуру можно командой uname -m в терминале.",
                )}
            </p>
            <label>
                {t("Distribution or format", "Дистрибутив или формат")}
                <select
                    value={format}
                    onChange={(e) => {
                        setFormat(e.target.value);
                        setStatus("");
                    }}
                >
                    <option value="">{t("Select…", "Выбрать…")}</option>
                    <option value="DEB">Ubuntu 24.04 · DEB</option>
                    <option value="RPM">Fedora 43 · RPM</option>
                    <option>AppImage</option>
                    <option>Flatpak</option>
                </select>
            </label>
            <label>
                {t("Architecture", "Архитектура")}
                <select
                    value={arch}
                    onChange={(e) => {
                        setArch(e.target.value);
                        setStatus("");
                    }}
                >
                    <option value="">{t("Select…", "Выбрать…")}</option>
                    <option value="intel">Intel / AMD · x86_64</option>
                    <option value="arm">ARM64 · aarch64</option>
                </select>
            </label>
            {format === "AppImage" && <p>glibc 2.39+</p>}
            {format === "Flatpak" && (
                <p>
                    {t("Install Flatpak first.", "Сначала установите Flatpak.")}
                </p>
            )}
            {pkg ? (
                <>
                    <a className="btn" href={pkg.url}>
                        <Download />
                        {t("Download", "Скачать")} {format}
                    </a>
                    <h3>
                        {t(
                            "Run in your download folder",
                            "Выполните в папке загрузки",
                        )}
                    </h3>
                    <code>{pkg.command}</code>
                    <button
                        onClick={async () => {
                            try {
                                await navigator.clipboard.writeText(
                                    pkg.command,
                                );
                                setStatus(t("Copied", "Скопировано"));
                            } catch {
                                setStatus(
                                    t(
                                        "Select the command to copy manually",
                                        "Выделите команду и скопируйте вручную",
                                    ),
                                );
                            }
                        }}
                    >
                        <Copy size={16} />{" "}
                        {status || t("Copy command", "Скопировать команду")}
                    </button>
                    <p>
                        <a href="../docs/">
                            {t(
                                "Connect your headphones",
                                "Подключить наушники",
                            )}{" "}
                            →
                        </a>
                    </p>
                </>
            ) : (
                pkg === null && (
                    <p>
                        {t(
                            "No package for this combination.",
                            "Для этой комбинации нет сборки.",
                        )}
                    </p>
                )
            )}
            <a href={repo + "/releases/latest"}>
                {t("All packages on GitHub", "Все сборки на GitHub")} ↗
            </a>
        </section>
    );
}
