# AirPods for Linux website

Run Node 24 in this folder. Use `npm ci`, then `npm run dev` and visit
http://localhost:4321/AirPods-Linux-Driver/. Run `npm run check`, `npm test`
and `npm run build` before pushing. The build verifies both languages and local links.

The checked-in stable release snapshot allows offline development. The Pages
workflow runs `node refresh.mjs` before publishing, so a failed release lookup
leaves the last deployment in place. Use the manual Publish website workflow
to retry. The simulator uses sample data and never accesses Bluetooth.

## Assets

The GLB and fallback render are based on
[Airpods Pro With Magsafe Charging Case Ios15](https://sketchfab.com/3d-models/airpods-pro-with-magsafe-charging-case-ios15-52e5f28b37f94f05b6c0768773137689)
by [polyman](https://sketchfab.com/ely.haddad), licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
[Source files and credit](https://github.com/singhharsh9023-bit/Blender_project_6).
Removed the case, animations and textures, repacked the earbud geometry into
a GLB, adjusted materials, lighting and pose. Preserve the attribution in the footer.
