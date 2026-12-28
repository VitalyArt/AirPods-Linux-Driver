import test from "node:test";
import assert from "node:assert/strict";
import { pick } from "./src/packages.mjs";
import snapshot from "./src/release.json" with { type: "json" };
for (const format of ["DEB", "RPM", "AppImage", "Flatpak"])
    for (const arm of [true, false]) {
        test(format + (arm ? " ARM" : " Intel"), () => {
            const pkg = pick(snapshot, format, arm);
            assert.match(pkg.file, arm ? /arm64|aarch64/ : /amd64|x86_64/);
            assert.ok(pkg.command.includes("./" + pkg.file));
            assert.ok(pkg.url.endsWith("/" + snapshot.tag + "/" + pkg.file));
            assert.equal(pick({ files: [] }, format, arm), null);
        });
    }
