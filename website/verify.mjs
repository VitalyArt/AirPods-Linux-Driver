import { readFileSync, existsSync } from "node:fs";
import assert from "node:assert/strict";
const base = "/AirPods-Linux-Driver/";
for (const lang of ["ru", "en"])
    for (const path of ["", "simulator/", "download/", "docs/", "faq/"]) {
        const html = readFileSync(
            "dist/" + lang + "/" + path + "index.html",
            "utf8",
        );
        assert.ok(html.includes('lang="' + lang + '"'));
        for (const [, link] of html.matchAll(
            /(?:href|src|component-url|renderer-url)="([^"]+)"/g,
        )) {
            const url = new URL(
                link,
                "https://local" + base + lang + "/" + path,
            );
            if (url.hostname !== "local") continue;
            assert.ok(url.pathname.startsWith(base), link);
            assert.ok(
                existsSync(
                    "dist/" +
                        url.pathname.slice(base.length) +
                        (url.pathname.endsWith("/") ? "index.html" : ""),
                ),
                link,
            );
        }
    }
