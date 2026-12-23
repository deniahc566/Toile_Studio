# 02: The avatar's body from a size or a person's measurements

**What to build:** The user picks a size (S–XL) or types a person's measurements, and the avatar changes its shape to that body. The cloth then drapes on that body: the collision field and the arrangement points follow. MVP ticket 44 already shapes the mannequin from height, bust, waist and hip (`toile_avatar::Measurements`, `Shape`, the body worker, the Avatar section of the inspector). This ticket makes the body follow the measurements that ticket 01 adds (shoulder, arm, neck, back length …) and the sizes of 01's size chart, per design. It replaces the body part of MVP ticket 57: read 57 for its research.

**Blocked by:** 01 (its body-measurement set and size chart)

**Decided with the user (2026-12-20):** a female/male choice and more measurements, after CLO 3D (see "CLO 3D research" below). Split: this ticket does the measurements, the linking and the sizes on the female body; ticket 16 does the male body and the men's size chart. Children, poses (ticket 10), a tape measure on the body and size files come later.

**Status:** done, to review (see Result: the browser checks run are listed; the full check is the main session's)

- [x] The mannequin is made from a measurement set (at least height, bust, waist, hip, shoulder width, arm length, and the ones the T-shirt needs). Each size of the size chart gives a body whose measured girths are within 1 cm of the chart (native test that measures the generated mesh).
- [x] The new measurements change the body in the body worker of ticket 44: measure the time and the size added, and write them in the README. The first load grows by less than 50 KB after compression.
- [x] The arrangement points, the collision field and the fit map follow the new body; a T-shirt at size S on body S and at size XL on body XL both rest with the seams closed and no vertex inside the body.
- [x] The design keeps its body (a size or measurements) in the file; the Model tab (or, until ticket 03, the Design panel) changes it; one undo step.
- [x] Measurements outside a plausible range are refused with a clear message.
- [x] Two levels in the UI: the main measurements (height, bust, waist, hip) and a "More measurements" fold with the details (neck, shoulder width, back length, arm length, upper arm, thigh, crotch height, under-bust). Every value has a NumberField.
- [x] Linked by default: a change of a main measurement moves the details in proportion (say from which data, with its source, or "assumed"); a detail that the user set stays, with a mark and a reset. Native tests.
- [x] Each input shows the value measured on the generated body (like CLO's difference display).
- [x] Presets: the sizes S–XL of the chart; "Save as my body" keeps a named measurement set in the project (one undo step; in the file).
- [x] The body has a kind (female for now) in the file and the wire, so ticket 16 adds the male body without a new file format change.

## CLO 3D research (2026-12-20)

The user asked (2026-12-20) for a choice of the mannequin's gender and more measurements, and asked how CLO 3D does it. The brief (`docs/product-v2.md`) had the men's body out of the MVP; ticket 16 now brings it in.

**What CLO 3D does** (from CLO's support pages, seen through search summaries only: support.clo3d.com was not reachable from the session; points marked *unconfirmed* were not in an official source):
- Bodies: the library has female, male and child avatars (about 3, 4 and 7: a community post, *unconfirmed*); the user drags one from the library. Children 7–20 years are sized by height (e.g. "Size 140").
- Avatar Editor, four sections: Avatar Size, Measurements (tapes), Arrangement (points), Fitting Suit.
- Avatar Size: a main set, and "Set Details" to add detailed measurements. Heights: total height, HPS height and inseam (CLO advises HPS or inseam, because head sizes vary). Width from bust or from under-bust (the under-bust keeps the body and changes the cup). Also waist, low hip, thigh, crotch height.
- Typed numbers. The measurements are linked: a change keeps the body in proportion (from body-scan data); a detailed value that the user sets stays fixed. Each value shows the small difference between what was typed and what the body measures.
- Size files (.avs): Save and Open; the library has ASTM size files to drop on the avatar.
- Tape measures on the body, saved as files (.mea).
- Grading one avatar per size: *unconfirmed*.

## Result

Branch `worktree-agent-aa29edccf34820b71` (on the integration branch d68631c). Browser checks run: "Model tab" (new), "ticket 44" (3 checks: the measurements, the larger avatar on WebGPU and on the CPU), "English, mouse and keyboard" (home), "New from template > T-shirt": all pass. README: "The avatar's body from a size or measurements (v2 ticket 02)".

- **Measurements and the body.** `toile_avatar::Measurements` (`crates/avatar/src/body.rs`): kind (`female`), height, bust, waist, hip and eight details (neck, shoulder width, back length, arm length, under-bust, upper arm, thigh, crotch height), and `set`. Each one has a parameter of the shape (`mannequin.rs`, `Factors`), calibrated by measuring the field; `Shape::measure` gives what the body measures. The default is the base body unchanged (`mannequin.glb` the same bytes); its details are what it measures (39.4, 35.6, 44.5, 59.1, 75.9, 26.1, 50.8, 70.6 cm: a stylised body). `Measurements::same_body` compares the kind and all twelve values (the cache key of the app, `bodyKey`, too).
- **Sizes measure the chart** (`crates/engine/tests/size_chart_bodies.rs`): S, M, L, XL: the girths on the generated mesh within 1 cm, every measurement on the field within 2 mm (the shoulder may be wider: see below). `crates/avatar/tests/measurements.rs`: 63 bodies (corners of the main ranges, each detail at each end of its plausible range on three bodies, the tightest arms): same limits, no kink (largest normal angle on the trunk's centre lines: default 20.7°, corners 43.9°, a detail end on an extreme corner 61.1°, limit 65° there), arms free.
- **Shoulder width.** The shoulder joint keeps room for the bust (4 cm from the bust and under-bust rows, 1.5 cm from the armpit row, unit body): a narrow shoulder on a large bust gives a wider body than set; the Model tab shows the measured value ("On the avatar: … cm"). Not met exactly there, on purpose.
- **Crotch height** is a landmark (the base body's crotch point moved by the legs' band), not where touching thighs part.
- **Times and size.** Native calibration 25–101 ms (was 7–10 ms), wasm in Node shape + points + measurements 94–99 ms (was 21–34 ms), mesh 131–140 ms; worker in headless Chromium at load 8–11: 124–688 ms and 157–487 ms. First load +29.5 KB gzip (+19.9 KB brotli): wasm +27.2 KB gzip, JS +2.8 KB (limit 50 KB). In the README.
- **The cloth follows.** `crates/sim/tests/sized_bodies.rs` (CPU solver, cotton jersey): T-shirt S on body S at rest at frame 250, seam gap 0.50 mm, nearest to the body 1.88 mm; XL on XL at frame 187, 0.48 mm, 1.92 mm. The points and the field are made from the avatar of the body (as ticket 44); the fit map reads the same cloth. Browser: the larger-avatar checks of ticket 44 (GPU and CPU): solver against the CPU reference 0 m, at rest, seam gap 0.33 mm, no vertex inside. The ticket 01 browser check (T-shirt M, then L on the avatar of L): GPU against CPU 0 m, at rest, seam gap 0.49 and 0.50 mm, nearest 1.90 mm. Not run here: the T-shirt S and XL in the browser (the native test stands for it), the fit map's own browser checks.
- **The design keeps its body** (`DesignSize::Body { measurements }` with kind and `set`; file version 16): the Model tab changes the shown live design (`setDesignSize`: pieces drafted again, the mannequin follows, one undo step), or the project's mannequin without a design. Saved bodies: `project.bodies`, `saveBody` / `deleteBody`, one undo step each. Migration 15 → 16 and fixtures in `crates/engine/src/body.rs` (`VERSION_16`; a version 15 body with the version 14 defaults gets the default's details in proportion, one with chart details keeps them).
- **Plausible ranges** (`Measurement::band`, assumed): each detail in a band of the main measurements; the engine refuses a value out of it with its range for that body, the fields take those limits.
- **Linked** (`toile_engine::body`): a main measurement moves each detail not set by the slope of the size chart's line (least squares through S–XL against the detail's main measurement: neck, shoulder, upper arm, under-bust with the bust; back length, arm length, crotch height with the height; thigh with the hip); a typed detail is marked and stays; its reset gives the chart line's value. Native tests in `body.rs`; vitest `AvatarTab.test.ts`.
- **UI** (`AvatarTab.svelte`, `body.ts`): Body (Female), Size S–XL, the four main fields, "More measurements" with the eight details, "Set by you" and a link button to reset, "On the avatar: … cm" where the body measures 0.1 cm or more off, saved bodies and "Save as my body", Reset measurements. Every value has a NumberField. The inspector's Avatar section of the advanced editor links too. Catalogs en and vi; the terms in `design-system/project/01-writing.md` ("Terms added for v2 ticket 02", to review).
- **Ticket 16 hooks**: `BodyKind` in the file, the wire and the avatar bytes; a chart's `kind`; the linking takes the chart of the body's kind (`body::chart_of`).

**Values and their sources** (`size-chart-vn-women.json`). Height, bust, waist, hip: ticket 01's (Shopee size tables, read in search summaries; some assumed). Neck, shoulder, back length, arm length: ticket 01's, assumed (1 cm a size). New, all **assumed** (no source reached on 2026-12-20; a search gave no Vietnamese table with these girths): under-bust 70/75/80/85 (bra band sizes a step), upper arm 25/26/27.5/29 (about 30 % of the bust), thigh 50/52/54.5/57 (about 56 % of the hip), crotch height 70.5/73/74/75 (about 45 % of the height). The plausible bands and the base body's details: assumed (proportions; checked only on the body).

