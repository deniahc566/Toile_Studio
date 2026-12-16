# Writing (ASD-STE100)

All text in Toile follows ASD-STE100 Simplified Technical English, Issue 9 (January 2025). The standard is free from ASD on request. Many people who use Toile read English as a second language; STE makes each sentence mean one thing.

## Rules we apply

| Rule | In Toile |
|---|---|
| One instruction per sentence | "Select two edges. Then select Sew edges." |
| Procedural sentences: 20 words or fewer | Tooltips, help text, empty states, error text |
| Descriptive sentences: 25 words or fewer | Help pages, onboarding |
| Imperative for instructions | "Add a notch", not "You can add a notch" |
| Active voice | "Toile saved the pattern as tee-v3.dxf.", not "The pattern was saved." |
| Simple tenses only (present, past, future) | No "has been", no "would" |
| No -ing forms except in technical names | "Drape active", not "Simulating" |
| Articles before nouns where possible | "Delete the piece" |
| Noun clusters of three words or fewer | "Mesh edge length" is the limit |
| No contractions | "do not", never "don't" |
| One word, one meaning | "piece" is always a pattern piece; never "part", "panel" or "shape" |
| Warnings first | Put the condition before the instruction: "If the seam is open, close it first." |

## Patterns

- **Buttons and menu items:** verb + noun, sentence case, no punctuation. "Sew edges", "Export pattern", "Delete piece".
- **Tooltips:** the command name and shortcut, or one sentence. "Add a notch  N".
- **Errors:** say what is wrong, then what to do, with numbers and units. "The lengths of seam S2 are not equal. Difference: 3.4 mm."
- **Field help:** give the valid value. "Use a value from 2 to 40 mm."
- **Confirmations:** the title says what happens ("Delete the piece"), the body says the result and if it can be undone.
- **Empty states:** one sentence that says what to do first. "Draw a piece or import a DXF file."
- **States:** adjectives or past participles. "Drape settled", "Paused to save battery".

## Glossary: technical nouns

Industry terms are technical nouns in STE. Use these spellings and meanings only.

| Term | Meaning |
|---|---|
| piece | One pattern piece (2D shape that is cut from fabric) |
| pattern | All pieces of one garment |
| block | A base pattern used to make other patterns |
| seam | A connection between two edges |
| seam allowance | The fabric between the seam line and the cut edge |
| notch | A mark on an edge that aligns two pieces |
| dart | A tapered fold sewn into a piece to give it shape |
| pleat | A fold of fabric held at the top |
| fold line | A line where the fabric folds; a piece can be mirrored on it |
| internal line | A line inside a piece (for darts, folds, placement) |
| grainline | The direction of the warp on a piece |
| warp, weft, bias | Lengthwise yarns, crosswise yarns, 45 degrees between them |
| toile | A test garment; in Toile, the 3D garment |
| avatar | The 3D body |
| drape | The simulation that makes the fabric hang on the avatar |
| colorway | One set of colors for a garment |
| grading | Making the pattern in other sizes |
| POM | Point of measure |
| mesh edge length | The target length of the mesh edges on a piece, in mm |
| strain, stress, pressure | The three map types |

## Glossary: technical verbs

Use these verbs for their technical meaning: **sew, cut, grade, drape, mirror** (garment processes) and **open, save, import, export, delete, undo, redo, select, drag, duplicate** (software processes).

Check each new word against the Issue 9 dictionary before it goes into the product. This glossary is a draft until that check is done.

## Words to avoid

| Avoid | Use |
|---|---|
| Particle distance | Mesh edge length |
| Arrangement point | Placement point |
| Simulate, simulating | Drape, Drape active |
| Panel (for a piece) | Piece |
| OK, Yes, Submit | The name of the result: "Delete piece" |
| Please, simply, just | (nothing) |
