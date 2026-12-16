# 21: Install as an app (PWA)

**What to build:** The user adds Toile to the iPad Home Screen and it opens without a network connection. The app asks for persistent storage so Safari does not delete the projects.

**Blocked by:** 04 Autosave and reopen a project

**Status:** done (Home Screen install on a real iPad open)

- [x] Web app manifest and icons made from the brand.
- [x] A service worker keeps the app shell and the WebAssembly file, so the app opens offline.
- [x] The app asks for persistent storage, and shows a warning if the browser does not give it.
- [x] When a new version is available, the app shows "Reload to update".

## Notes

- Manifest `app/public/manifest.webmanifest` (`start_url`, `scope`, `id` = `./`, standalone, any orientation, dark-token colors). Icons from one SVG, `app/public/icons/icon.svg` (a plain weave: brand-indigo ground, brand-selvedge warp thread, lime-400 weft thread, brand-ecru threads); `npm run make-icons -w @toile/app` draws the PNGs with Chromium. "any" PNGs keep the rounded square; maskable PNGs and the apple-touch-icon are full bleed.
- Service worker written by hand (`app/src/pwa/sw.ts`, rules in `sw-core.ts`), no workbox and no new package: our own Vite plugin (`app/vite/service-worker-plugin.ts`) bundles it as a classic script and writes `dist/sw.js` with the shell list and a build version (hash of the shell files and the worker code). Cache first for the shell, network first (4 s, then the cached `index.html`) for page loads, nothing at run time, other origins and paths not touched. `.woff` fonts are not kept (their `.woff2` twins are).
- Decided: a waiting worker of the page's own build (the page came from the network) takes over silently, so the message shows only when the page runs an older build. A closed message does not show again for the same version in the session. The app checks for a new `sw.js` when it comes back to the front after an hour.
- Decided: persistent storage is asked at the first write of each session (not at the start); a refused request shows a warning message once per device (localStorage); the Open project dialog always shows the state, with Export project. `apple-mobile-web-app-status-bar-style` is `default` (readable in the light theme too).
- Only a real iPad can confirm: the Home Screen icon and name, offline start from the Home Screen, the status bar and safe-area insets, whether Safari gives persistent storage to the Home Screen app, and that the Home Screen app has its own storage (projects made in a Safari tab do not show in it: export and open the file).
