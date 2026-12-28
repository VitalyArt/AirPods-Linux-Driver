import { defineConfig } from "astro/config";
import react from "@astrojs/react";
export default defineConfig({
    site: "https://vitalyart.github.io",
    base: "/AirPods-Linux-Driver/",
    trailingSlash: "always",
    integrations: [react()],
});
