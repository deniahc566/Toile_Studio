# 24: Retheme the app

**What to build:** The app uses the Toile de Jouy brand. It starts in Ecru (the light theme, indigo ink on ecru paper); Nocturne (the dark theme) stays one tap away. Fraunces, the display serif of the brand, ships with the app and works offline, as IBM Plex does. The PWA manifest and the app icons use the new brand. The brand shows only at the margins: a splash while the engine and the GPU start, and empty states in the 2D pane when there is no project or the project has no pieces. The cutting table with pieces and the 3D viewport stay plain.

**Blocked by:** none

**Status:** done

- [x] The app starts in Ecru (`<html data-theme="light">`), with no dark flash. The theme switch (Light, Dark) stays; Nocturne works.
- [x] Fraunces (OFL, `@fontsource-variable/fraunces`, latin, weight and optical size axes) is self-hosted with the family name `Fraunces` (the token) and is precached by the service worker. No license file, as for Plex.
- [x] No removed tokens in `app/` (`brand-selvedge`, lime, graphite). The manifest colors and `<meta name="theme-color">` are Ecru (`#fdfdfb`). The icons are indigo ink on ecru paper, an engraving-style mark (dress form in an oval cartouche) that reads at 48 px. Maskable safe zones and the iPad Home Screen tags stay.
- [x] `Splash` shows while the engine (WebAssembly) and the GPU load and the last project opens; the window behind it is inert. The mark draws itself once; with `prefers-reduced-motion` it shows at once.
- [x] `EmptyState` (motif and `ToileBackground`) in the 2D pane: "No project" with New project and Open project, "No pieces" with Draw piece. The status bar still shows "No project" and "0 pieces".
- [x] The 2D pane with pieces and the 3D viewport ground have no decoration.
- [x] Tests: Ecru at start, the theme switch, Fraunces loaded (`document.fonts.check`) and precached, splash then empty state, reduced motion, axe (WCAG 2.2 A and AA) clean in both themes on the splash, the empty states and an open menu. Pixel tests read the colors from the tokens.

## Notes

- Start: `AppSplash.svelte` covers the window while `isStarting(engine, gpu, restoring)` is true: the engine loads, or (after it loaded) the GPU starts or the last project opens. If the engine stops, the splash goes at once and the window shows the message. After 4 s a line under the mark says "The 3D engine is not ready yet." (STE text, in place of "Starting the 3D engine" from the brand book). No minimum time and no fade. The splash has no time limit of its own: if the WebGPU start never ends, it stays.
- Theme: the app state starts at `light`; `ToileProvider` in `@toile/ui` now also defaults to `light`. The 2D canvas palette (Rust `PatternCanvas` and `pattern-view.svelte.ts`) starts light too, so the first frame has the right colors. The theme is not saved between visits, as before, and there is no "Match system" option. The `ui` gallery still opens in Nocturne.
- Fraunces: `app/src/fonts.css` has its own `@font-face` for the package's latin `opsz` file (67 kB) with `font-display: block`, so the name on the splash shows in Fraunces or not at all. Vite gives the file a hash; the PWA precaches it with the other fonts.
- Empty states: an overlay in `PatternPane.svelte` above the canvas (the canvas stays mounted). The "No pieces" state goes away while the Draw tool is active and comes back with Select (V) when there are still no pieces. Container queries hide the toile background under 320 px wide and the motif under 440 px high. Open project shows only where the browser can open files (`projects.available`). With no WebGPU, "No pieces" has no Draw piece button.
- Icon: `app/public/icons/icon.svg` is drawn from the design-system motif code (hatching, beads, fleuron, bow, dress form), two colors only (`brand-indigo` on `brand-ecru`), all inside the maskable safe circle. The PNGs are made with `npm run make-icons -w @toile/app`.
- The main chunk is now 583 kB (the `@toile/ui` motifs are SVG text, about 28 kB gzip). `chunkSizeWarningLimit` is 700 kB.
- Test changes from the new colors: in Ecru the cloth (brand-ecru) is near white, so the placement check after a reload selects the piece before it counts cloth pixels. Line coverage checks (DPR sharpness, marquee color) now compute coverage in linear light, as the WebGPU canvas blends, so one rule works on paper and on night.
- To check on a real iPad: the Home Screen icon and the status bar color in Ecru; the splash and the Fraunces name on first start offline.
