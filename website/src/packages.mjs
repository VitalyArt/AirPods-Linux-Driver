export const repo = "https://github.com/VitalyArt/AirPods-Linux-Driver";
export function pick(release, format, arm) {
    const suffix = {
        DEB: arm ? "_arm64.deb" : "_amd64.deb",
        RPM: arm ? ".aarch64.rpm" : ".x86_64.rpm",
        AppImage: arm ? "-aarch64.AppImage" : "-x86_64.AppImage",
        Flatpak: arm ? "-aarch64.flatpak" : "-x86_64.flatpak",
    }[format];
    const file = release.files.find(
        (name) =>
            /^airpods-driver[-_][\w.+-]+$/.test(name) && name.endsWith(suffix),
    );
    if (!file) return null;
    const command =
        {
            DEB: "sudo apt install",
            RPM: "sudo dnf install",
            AppImage: "chmod +x",
            Flatpak: "flatpak install --user",
        }[format] +
        " ./" +
        file +
        (format === "AppImage" ? " && ./" + file : "");
    return {
        file,
        command,
        url:
            repo +
            "/releases/download/" +
            encodeURIComponent(release.tag) +
            "/" +
            file,
    };
}
