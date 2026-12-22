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
//!   its underarm seam; with `cuff` and `puff`.
//! - `gather`: a zigzag along an edge (an elastic), or `ticks` (gathered cloth).
//! - `line`: a free path, which can take edges of the pattern.
//! - `button`: one button, if the design has the trim `trim`.

mod draw;
mod geom;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::template::Expr;

pub(crate) use draw::{FlatInput, FlatLogo, FlatMeasure, FlatTrim, build};
pub use draw::{FlatShape, FlatView};
pub(crate) use geom::Seg;

/// The `format` of a flat file.
pub const FLAT_FORMAT: &str = "toile-flat";

/// The flats that come with Toile, by the id of their template or detail.
pub(crate) const BUILT_IN: &[(&str, &str)] = &[
    ("t-shirt", include_str!("../../flats/t-shirt.json")),
    ("shirt", include_str!("../../flats/shirt.json")),
    (
        "a-line-skirt",
        include_str!("../../flats/a-line-skirt.json"),
    ),
    ("shift-dress", include_str!("../../flats/shift-dress.json")),
    (
        "neckline-round",
        include_str!("../../flats/neckline-round.json"),
    ),
    ("neckline-v", include_str!("../../flats/neckline-v.json")),
    (
        "neckline-boat",
        include_str!("../../flats/neckline-boat.json"),
    ),
    (
        "neckline-square",
        include_str!("../../flats/neckline-square.json"),
    ),
    (
        "sleeve-sleeveless",
        include_str!("../../flats/sleeve-sleeveless.json"),
    ),
    ("sleeve-cap", include_str!("../../flats/sleeve-cap.json")),
    (
        "sleeve-short",
        include_str!("../../flats/sleeve-short.json"),
    ),
    (
        "sleeve-three-quarter",
        include_str!("../../flats/sleeve-three-quarter.json"),
    ),
    ("sleeve-long", include_str!("../../flats/sleeve-long.json")),
    ("sleeve-puff", include_str!("../../flats/sleeve-puff.json")),
    ("sleeve-cuff", include_str!("../../flats/sleeve-cuff.json")),
    (
        "collar-shirt",
        include_str!("../../flats/collar-shirt.json"),
    ),
    (
        "collar-mandarin",
        include_str!("../../flats/collar-mandarin.json"),
    ),
    (
        "collar-peter-pan",
        include_str!("../../flats/collar-peter-pan.json"),
    ),
];

/// The flat of a template or a detail, by its id.
pub(crate) fn flat(id: &str) -> Option<&'static Flat> {
    static PARSED: OnceLock<BTreeMap<&'static str, Flat>> = OnceLock::new();
    PARSED
        .get_or_init(|| {
            BUILT_IN
                .iter()
                .map(|&(id, text)| {
                    let flat: Flat = serde_json::from_str(text)
                        .unwrap_or_else(|e| panic!("the built-in flat {id}: {e}"));
                    assert_eq!(flat.id, id, "the built-in flat's id");
                    assert_eq!(flat.format, FLAT_FORMAT, "the built-in flat's format");
                    assert_eq!(flat.format_version, 1, "the built-in flat's version");
                    (id, flat)
                })
                .collect()
        })
        .get(id)
}

/// A number of a flat: a number, or a formula over the values of the drafted garment.
#[derive(Debug, Clone)]
pub(crate) struct Num {
    pub expr: Expr,
}

impl<'de> Deserialize<'de> for Num {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Number(f64),
            Formula(String),
        }
        let expr = match Raw::deserialize(d)? {
            Raw::Number(n) => Expr::Number(n),
            Raw::Formula(text) => {
                Expr::parse(&text).map_err(|e| D::Error::custom(format!("'{text}': {e}")))?
            }
        };
        Ok(Num { expr })
    }
}

/// A place: x and y.
pub(crate) type At = [Num; 2];

/// A name, or names of which the first that the garment has is taken.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Flat {
    format: String,
    format_version: u32,
    pub id: String,
    #[serde(default)]
    pub front: Vec<Element>,
    #[serde(default)]
    pub back: Vec<Element>,
    #[serde(default)]
    pub measures: Vec<Measure>,
    /// More for a garment that is open at the neck.
    #[serde(default)]
    pub open: Option<Variant>,
    /// More for a garment that is closed there.
    #[serde(default)]
    pub closed: Option<Variant>,
    /// Template pieces that an element of this file stands for without naming them (a
    /// neckband that a `band` draws), and pieces that do not show from outside (a facing):
    /// together with the pieces of the elements, every cut piece is listed.
    // Only the test that every piece is in the flat reads these two.
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub shows: Vec<String>,
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub hidden: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Variant {
    #[serde(default)]
    pub front: Vec<Element>,
    #[serde(default)]
    pub back: Vec<Element>,
    #[serde(default)]
    pub measures: Vec<Measure>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Toward {
    #[default]
    Out,
    In,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Element {
    Piece {
        piece: Names,
        #[serde(default, rename = "move")]
        moves: BTreeMap<String, At>,
        #[serde(default)]
        at: Option<At>,
    },
    Inside {
        from: Names,
        to: Names,
    },
    Band {
        edge: Names,
        width: Num,
        #[serde(default)]
        toward: Toward,
        /// The radius of the round corner at the center.
        #[serde(default)]
        round: Option<Num>,
        /// How far the drawn half goes past the center line (a button overlap).
        #[serde(default)]
        extend: Option<Num>,
    },
    Sleeve {
        /// The cut sleeve whose pattern gives the lengths.
        piece: String,
        /// The armhole: chains of edges; the first chain whose pieces the garment has.
        armhole: Vec<Vec<String>>,
        #[serde(default)]
        cuff: Option<String>,
        #[serde(default)]
        puff: Option<Num>,
    },
    Gather {
        edge: Names,
        /// From the edge into its piece (negative: out of it).
        #[serde(default)]
        offset: Option<Num>,
        depth: Num,
        /// Short lines (gathered cloth), not the zigzag of an elastic.
        #[serde(default)]
        ticks: bool,
    },
    Line {
        path: Vec<PathItem>,
        #[serde(default)]
        weight: Weight,
        #[serde(default)]
        dash: bool,
        /// The same on the other side of the center line.
        #[serde(default)]
        mirror: bool,
        #[serde(default)]
        fill: bool,
        /// Under the body: the back of a collar, seen from the front.
        #[serde(default)]
        behind: bool,
        /// Drawn only if the garment has this cut piece.
        #[serde(default)]
        with: Option<String>,
    },
    Button {
        at: At,
        /// The key of the trim: the button is drawn if the design has it, at its size.
        trim: String,
        #[serde(default)]
        mirror: bool,
    },
}

/// A step of a free path: a place, a curve to a place (its two handles and its end), or an edge
/// of the pattern as the view draws it (from the center line out, or `reverse`).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(crate) enum PathItem {
    Line(At),
    Curve {
        c: [At; 3],
    },
    Edge {
        edge: Names,
        #[serde(default)]
        reverse: bool,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Weight {
    #[default]
    Outline,
    Detail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ViewName {
    Front,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SleevePart {
    Length,
    Upper,
    Opening,
    CuffHeight,
    CuffLength,
}

/// A point of measure. Its value is measured on the drafted pattern; its line is drawn on the
/// flat. An anchor is `piece.edge.start`, `piece.edge.end` or `piece:Point`.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Measure {
    /// The text key `pom.<name>`.
    pub name: String,
    pub view: ViewName,
    #[serde(flatten)]
    pub kind: MeasureKind,
    /// Moves the line on the drawing, so that it does not cover another one.
    #[serde(default)]
    pub shift: Option<At>,
    /// The line on the drawing, where the anchors are not it.
    #[serde(default)]
    pub line: Option<[At; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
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
    },
    /// Straight between two points.
    Straight {
        from: Names,
        to: Names,
    },
    /// The length of edges of the pattern, darts left out; `times` 2 for both halves.
    Edges {
        edges: Vec<Names>,
        #[serde(default)]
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
