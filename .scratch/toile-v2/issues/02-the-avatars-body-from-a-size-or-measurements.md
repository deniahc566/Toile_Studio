# 02: The avatar's body from a size or a person's measurements

**What to build:** The user picks a size (S–XL) or types a person's measurements, and the avatar changes its shape to that body. The cloth then drapes on that body: the collision field and the arrangement points follow. MVP ticket 44 already shapes the mannequin from height, bust, waist and hip (`toile_avatar::Measurements`, `Shape`, the body worker, the Avatar section of the inspector). This ticket makes the body follow the measurements that ticket 01 adds (shoulder, arm, neck, back length …) and the sizes of 01's size chart, per design. It replaces the body part of MVP ticket 57: read 57 for its research.

**Blocked by:** 01 (its body-measurement set and size chart)

**Decided with the user (2026-12-20):** a female/male choice and more measurements, after CLO 3D (see "CLO 3D research" below). Split: this ticket does the measurements, the linking and the sizes on the female body; ticket 16 does the male body and the men's size chart. Children, poses (ticket 10), a tape measure on the body and size files come later.

**Status:** ready-for-agent

- [ ] The mannequin is made from a measurement set (at least height, bust, waist, hip, shoulder width, arm length, and the ones the T-shirt needs). Each size of the size chart gives a body whose measured girths are within 1 cm of the chart (native test that measures the generated mesh).
- [ ] The new measurements change the body in the body worker of ticket 44: measure the time and the size added, and write them in the README. The first load grows by less than 50 KB after compression.
- [ ] The arrangement points, the collision field and the fit map follow the new body; a T-shirt at size S on body S and at size XL on body XL both rest with the seams closed and no vertex inside the body.
- [ ] The design keeps its body (a size or measurements) in the file; the Model tab (or, until ticket 03, the Design panel) changes it; one undo step.
- [ ] Measurements outside a plausible range are refused with a clear message.
- [ ] Two levels in the UI: the main measurements (height, bust, waist, hip) and a "More measurements" fold with the details (neck, shoulder width, back length, arm length, upper arm, thigh, crotch height, under-bust). Every value has a NumberField.
- [ ] Linked by default: a change of a main measurement moves the details in proportion (say from which data, with its source, or "assumed"); a detail that the user set stays, with a mark and a reset. Native tests.
- [ ] Each input shows the value measured on the generated body (like CLO's difference display).
- [ ] Presets: the sizes S–XL of the chart; "Save as my body" keeps a named measurement set in the project (one undo step; in the file).
- [ ] The body has a kind (female for now) in the file and the wire, so ticket 16 adds the male body without a new file format change.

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
