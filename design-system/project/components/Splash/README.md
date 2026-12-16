# Splash

The first screen while the engine and the GPU start (usually under 2 s).

- The mark draws itself like an engraving, line after line (`engrave`, 1.6 s, once). This is the only decorative motion in Toile. With `prefers-reduced-motion` the mark shows at once.
- The name is `brand` (Fraunces 56/56) in `ink`; the rule; one line in `ink-muted`. No version number, no tips, no progress bar: if the start takes longer than 4 s, show the status text "Starting the 3D engine" under the line.
- It is one `status` region ("Opening Toile"), so a screen reader says it once.
- `<Splash />` from `@toile/ui`. The app icon and the iPad launch image use the same mark on `brand-ecru`.
