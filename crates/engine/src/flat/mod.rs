//! Flats (v2 ticket 13): the technical drawing of a garment laid flat, front and back, and its
//! points of measure.
//!
//! **How a flat is made.** A flat is a description in a file (`crates/engine/flats/`), one for
//! each template and one for each detail, that draws from the drafted pattern. The description
//! names the pieces to show and how; the geometry comes from the drafted pieces (their points and
//! curves, at this size and with these options and details), and every number in the file is a
//! formula over the same values the template computes (`bandWidth`, `N.x`, `front.neckline`).
//! So a flat changes with the pattern, and nothing states a shape a second time.
//!
//! The pattern alone is not enough: a sewn garment does not look like its pieces (a sleeve's cap,
//! a band that is folded, a collar that turns over, a dart that takes width out). Those rules are
//! the element types below.
//!
//! **A new detail needs one file** `flats/<detail id>.json` and one line in [`BUILT_IN`]; the
//! test `every_template_and_every_offered_detail_has_a_flat` fails without it, and
//! `every_garment_draws_with_every_piece_and_no_letters_on_each_other` fails if a cut piece of
//! the detail is neither drawn, nor in `shows` or `hidden`.
//!
//! ```json
//! { "format": "toile-flat", "formatVersion": 1, "id": "neckline-round",
//!   "front": [ { "type": "band", "edge": "front.neckline", "width": "bandWidth" } ],
//!   "back": [], "measures": [], "open": { "front": [] }, "closed": { "front": [] },
//!   "shows": ["neckbandFront"], "hidden": [] }
//! ```
//!
//! `open` and `closed` add to the lists for a garment that is open at the neck or closed there,
//! as in the detail files. Elements, drawn in order (lengths in cm, the pattern's axes: the
//! center line is x = 0, y down; the front view shows the drawn half of a piece on the right):
//!
//! - `piece`: a drafted piece, unfolded about its fold or about its edge on the center line. Its
//!   darts are taken out; `move` gives new places for the points that the darts had pushed out;
//!   `at` moves the whole piece (a skirt below a bodice). Its hem, its topstitch and buttons, and
//!   its logos are drawn with it.
//! - `inside`: what shows of the inside through the neck: between `from` and `to`.
//! - `band`: a strip of `width` along an edge, `toward` the outside of its piece (`out`, default:
//!   a neckband, a waistband, a standing collar) or the inside (`in`: a flat collar).
//! - `sleeve`: the sleeve sewn to `armhole` and laid flat: its length along the fold, its hem,
//!   its underarm seam; with `cuff` and `puff`. `under` names the under piece of a two-piece
//!   sleeve: `piece` is then its top piece.
//! - `gather`: a zigzag along an edge (an elastic), or `ticks` (gathered cloth).
//! - `line`: a free path, which can take edges of the pattern.
//! - `button`: one button, if the design has the trim `trim`.
//! - `ruffle`: the gathered strip `piece` on an edge: gather ticks at its seam and a wavy free
//!   edge, `toward` the outside (a hem, with `flare`) or the inside (a frill that falls from a
//!   neckline). On a side with a slit it stops open. A sleeve's ruffle is `ruffle` of `sleeve`.
//! - `slit`: an open side slit along the edge `edge`.
//! - `pocket`: what is marked on a piece (its internal lines): the pocket's outline and its
//!   stitching.
//! - `mouth`: the opening of an in-seam pocket along the edge `edge`, from and to these lengths
//!   from its top, with its bar tacks.
//!
//! A flat can leave out measures of the other flats (`replaces`, their names), for its own.

mod draw;
mod geom;
mod parse;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::template::Expr;

pub(crate) use draw::{FlatInput, FlatLogo, FlatMeasure, FlatTrim, build};
pub use draw::{FlatShape, FlatView};
pub(crate) use geom::Seg;

/// The `format` of a flat file.
pub const FLAT_FORMAT: &str = "toile-flat";

/// The flats that come with Toile, by the id of their template or detail.
pub(crate) const BUILT_IN: &[(&str, &str)] = &[
    (
        "t-shirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/t-shirt.json")),
    ),
    (
        "shirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/shirt.json")),
    ),
    (
        "a-line-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/a-line-skirt.json")),
    ),
    (
        "shift-dress",
        include_str!(concat!(env!("OUT_DIR"), "/flats/shift-dress.json")),
    ),
    (
        "leggings",
        include_str!(concat!(env!("OUT_DIR"), "/flats/leggings.json")),
    ),
    (
        "waistcoat",
        include_str!(concat!(env!("OUT_DIR"), "/flats/waistcoat.json")),
    ),
    (
        "jacket",
        include_str!(concat!(env!("OUT_DIR"), "/flats/jacket.json")),
    ),
    (
        "neckline-round",
        include_str!(concat!(env!("OUT_DIR"), "/flats/neckline-round.json")),
    ),
    (
        "neckline-v",
        include_str!(concat!(env!("OUT_DIR"), "/flats/neckline-v.json")),
    ),
    (
        "neckline-boat",
        include_str!(concat!(env!("OUT_DIR"), "/flats/neckline-boat.json")),
    ),
    (
        "neckline-square",
        include_str!(concat!(env!("OUT_DIR"), "/flats/neckline-square.json")),
    ),
    (
        "sleeve-sleeveless",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-sleeveless.json")),
    ),
    (
        "sleeve-cap",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-cap.json")),
    ),
    (
        "sleeve-turned",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-turned.json")),
    ),
    (
        "hem-turned-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/hem-turned-skirt.json")),
    ),
    (
        "sleeve-short",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-short.json")),
    ),
    (
        "sleeve-three-quarter",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-three-quarter.json")),
    ),
    (
        "sleeve-long",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-long.json")),
    ),
    (
        "sleeve-puff",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-puff.json")),
    ),
    (
        "neckline-ruffle",
        include_str!(concat!(env!("OUT_DIR"), "/flats/neckline-ruffle.json")),
    ),
    (
        "sleeve-ruffle",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-ruffle.json")),
    ),
    (
        "ruffle-hem-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/ruffle-hem-skirt.json")),
    ),
    (
        "ruffle-hem-dress",
        include_str!(concat!(env!("OUT_DIR"), "/flats/ruffle-hem-dress.json")),
    ),
    (
        "slit-side-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/slit-side-skirt.json")),
    ),
    (
        "slit-side-dress",
        include_str!(concat!(env!("OUT_DIR"), "/flats/slit-side-dress.json")),
    ),
    (
        "pocket-chest-t-shirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/pocket-chest-t-shirt.json")),
    ),
    (
        "pocket-chest-shirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/pocket-chest-shirt.json")),
    ),
    (
        "pocket-patch-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/pocket-patch-skirt.json")),
    ),
    (
        "pocket-patch-dress",
        include_str!(concat!(env!("OUT_DIR"), "/flats/pocket-patch-dress.json")),
    ),
    (
        "pocket-inseam-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/pocket-inseam-skirt.json")),
    ),
    (
        "pocket-inseam-dress",
        include_str!(concat!(env!("OUT_DIR"), "/flats/pocket-inseam-dress.json")),
    ),
    (
        "sleeve-cuff",
        include_str!(concat!(env!("OUT_DIR"), "/flats/sleeve-cuff.json")),
    ),
    (
        "collar-shirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/collar-shirt.json")),
    ),
    (
        "collar-mandarin",
        include_str!(concat!(env!("OUT_DIR"), "/flats/collar-mandarin.json")),
    ),
    (
        "collar-peter-pan",
        include_str!(concat!(env!("OUT_DIR"), "/flats/collar-peter-pan.json")),
    ),
    // Nothing of its own to draw: the flat closes the pressed pleats of the pieces and draws
    // their folds (v2 ticket 24).
    (
        "pleats-box-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/flats/pleats-box-skirt.json")),
    ),
];

/// The flat of a template or a detail, by its id.
pub(crate) fn flat(id: &str) -> Option<&'static Flat> {
    // A list, not a map: there are few, and a map's code is some KB of the wasm.
    static PARSED: OnceLock<Vec<Flat>> = OnceLock::new();
    PARSED
        .get_or_init(|| {
            BUILT_IN
                .iter()
                .map(|&(id, text)| {
                    let flat =
                        parse::flat(text).unwrap_or_else(|e| panic!("the built-in flat {id}: {e}"));
                    assert_eq!(flat.id, id, "the built-in flat's id");
                    flat
                })
                .collect()
        })
        .iter()
        .find(|flat| flat.id == id)
}

/// A number of a flat: a number, or a formula over the values of the drafted garment.
#[derive(Debug, Clone)]
pub(crate) struct Num {
    pub expr: Expr,
}

/// A place: x and y.
pub(crate) type At = [Num; 2];

/// A name, or names of which the first that the garment has is taken.
#[derive(Debug, Clone)]
pub(crate) enum Names {
    One(String),
    Any(Vec<String>),
}

impl Names {
    pub fn all(&self) -> &[String] {
        match self {
            Names::One(name) => std::slice::from_ref(name),
            Names::Any(names) => names,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Flat {
    pub id: String,
    pub front: Vec<Element>,
    pub back: Vec<Element>,
    pub measures: Vec<Measure>,
    /// Names of measures of other flats that this one says in its own way.
    pub replaces: Vec<String>,
    /// More for a garment that is open at the neck.
    pub open: Option<Variant>,
    /// More for a garment that is closed there.
    pub closed: Option<Variant>,
    /// Template pieces that an element of this file stands for without naming them (a
    /// neckband that a `band` draws), and pieces that do not show from outside (a facing):
    /// together with the pieces of the elements, every cut piece is listed.
    // Only the test that every piece is in the flat reads these two.
    #[cfg_attr(not(test), allow(dead_code))]
    pub shows: Vec<String>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub hidden: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Variant {
    pub front: Vec<Element>,
    pub back: Vec<Element>,
    pub measures: Vec<Measure>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Toward {
    #[default]
    Out,
    In,
}

#[derive(Debug, Clone)]
pub(crate) enum Element {
    Piece {
        piece: Names,
        moves: BTreeMap<String, At>,
        /// Moves for a piece with a part turned back (v2 ticket 25): its hem is drawn where it is
        /// folded, not where it is cut.
        turned: BTreeMap<String, At>,
        at: Option<At>,
    },
    Inside {
        from: Names,
        to: Names,
    },
    Band {
        edge: Names,
        width: Num,
        toward: Toward,
        /// The radius of the round corner at the center.
        round: Option<Num>,
        /// How far the drawn half goes past the center line (a button overlap).
        extend: Option<Num>,
    },
    Sleeve {
        /// The cut sleeve whose pattern gives the lengths.
        piece: String,
        /// The armhole: chains of edges; the first chain whose pieces the garment has.
        armhole: Vec<Vec<String>>,
        cuff: Option<String>,
        /// The height of the end of the sleeve that is turned back up (v2 ticket 25).
        turn: Option<Num>,
        puff: Option<Num>,
        /// The cut ruffle at the end of the sleeve.
        ruffle: Option<String>,
        /// The under piece of a two-piece sleeve (v2 ticket 35).
        under: Option<String>,
    },
    Ruffle {
        edge: Names,
        piece: String,
        toward: Toward,
        /// How much wider than its seam the free edge is drawn, on each side.
        flare: Option<Num>,
    },
    Slit {
        edge: Names,
    },
    Pocket {
        piece: Names,
        mirror: bool,
    },
    Mouth {
        edge: Names,
        from: Num,
        to: Num,
    },
    Gather {
        edge: Names,
        /// From the edge into its piece (negative: out of it).
        offset: Option<Num>,
        depth: Num,
        /// Short lines (gathered cloth), not the zigzag of an elastic.
        ticks: bool,
    },
    Line {
        path: Vec<PathItem>,
        weight: Weight,
        dash: bool,
        /// The same on the other side of the center line.
        mirror: bool,
        fill: bool,
        /// Under the body: the back of a collar, seen from the front.
        behind: bool,
        /// Drawn only if the garment has this cut piece.
        with: Option<String>,
    },
    Button {
        at: At,
        /// The key of the trim: the button is drawn if the design has it, at its size.
        trim: String,
        mirror: bool,
    },
}

/// A step of a free path: a place, a curve to a place (its two handles and its end), or an edge
/// of the pattern as the view draws it (from the center line out, or `reverse`).
#[derive(Debug, Clone)]
pub(crate) enum PathItem {
    Line(At),
    Curve { c: [At; 3] },
    Edge { edge: Names, reverse: bool },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Weight {
    #[default]
    Outline,
    Detail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewName {
    Front,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SleevePart {
    Length,
    Upper,
    Opening,
    CuffHeight,
    CuffLength,
    RuffleHeight,
}

/// A point of measure. Its value is measured on the drafted pattern; its line is drawn on the
/// flat. An anchor is `piece.edge.start`, `piece.edge.end` or `piece:Point`.
#[derive(Debug, Clone)]
pub(crate) struct Measure {
    /// The text key `pom.<name>`.
    pub name: String,
    pub view: ViewName,
    pub kind: MeasureKind,
    /// Moves the line on the drawing, so that it does not cover another one.
    pub shift: Option<At>,
    /// The line on the drawing, where the anchors are not it.
    pub line: Option<[At; 2]>,
}

#[derive(Debug, Clone)]
pub(crate) enum MeasureKind {
    /// Across the garment, from the point to its mirror image: twice its distance from the
    /// center line.
    Width {
        at: Names,
    },
    /// Straight down: the difference in height.
    Height {
        from: Names,
        to: Names,
        /// Added below `to` (the ruffle under a hem).
        plus: Option<Num>,
    },
    /// A value of the pattern (an option, a point's place); the file gives the `line`.
    Value {
        value: Num,
    },
    /// The mouth of the view's in-seam pocket: its length, or (`below`) how far under the top
    /// of the side it starts.
    Mouth {
        below: bool,
    },
    /// Straight between two points.
    Straight {
        from: Names,
        to: Names,
    },
    /// The length of edges of the pattern, darts left out; `times` 2 for both halves.
    Edges {
        edges: Vec<Names>,
        times: Option<f64>,
    },
    Sleeve {
        part: SleevePart,
    },
}

/// The flat of a garment's template and then of its details; the id of the first one that has
/// no flat file is the error.
pub(crate) fn flats_of<'a>(
    template: &'a str,
    details: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<&'static Flat>, &'a str> {
    std::iter::once(template)
        .chain(details)
        .map(|id| flat(id).ok_or(id))
        .collect()
}
