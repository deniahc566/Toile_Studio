# 02: The avatar's body from a size or a person's measurements

**What to build:** The user picks a size (S–XL) or types a person's measurements, and the avatar changes its shape to that body. The cloth then drapes on that body: the collision field and the arrangement points follow. MVP ticket 44 already shapes the mannequin from height, bust, waist and hip (`toile_avatar::Measurements`, `Shape`, the body worker, the Avatar section of the inspector). This ticket makes the body follow the measurements that ticket 01 adds (shoulder, arm, neck, back length …) and the sizes of 01's size chart, per design. It replaces the body part of MVP ticket 57: read 57 for its research.

**Blocked by:** 01 (its body-measurement set and size chart)

**Status:** ready-for-agent

- [ ] The mannequin is made from a measurement set (at least height, bust, waist, hip, shoulder width, arm length, and the ones the T-shirt needs). Each size of the size chart gives a body whose measured girths are within 1 cm of the chart (native test that measures the generated mesh).
- [ ] The new measurements change the body in the body worker of ticket 44: measure the time and the size added, and write them in the README. The first load grows by less than 50 KB after compression.
- [ ] The arrangement points, the collision field and the fit map follow the new body; a T-shirt at size S on body S and at size XL on body XL both rest with the seams closed and no vertex inside the body.
- [ ] The design keeps its body (a size or measurements) in the file; the Model tab (or, until ticket 03, the Design panel) changes it; one undo step.
- [ ] Measurements outside a plausible range are refused with a clear message.
