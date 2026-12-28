import { writeFile } from "node:fs/promises";
const response = await fetch(
    "https://api.github.com/repos/VitalyArt/AirPods-Linux-Driver/releases/latest",
    {
        headers: process.env.GITHUB_TOKEN
            ? { Authorization: "Bearer " + process.env.GITHUB_TOKEN }
            : {},
    },
);
if (!response.ok) throw Error("Release API " + response.status);
const { tag_name: tag, assets, prerelease, draft } = await response.json();
if (
    !/^v\d+\.\d+\.\d+(\+[\w.-]+)?$/.test(tag) ||
    prerelease ||
    draft ||
    !assets.length
)
    throw Error("Invalid stable release");
await writeFile(
    "src/release.json",
    JSON.stringify({ tag, files: assets.map((a) => a.name) }, null, 2),
);
