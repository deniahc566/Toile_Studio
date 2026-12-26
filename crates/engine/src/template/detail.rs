//! Details (v2 ticket 05): a neckline or a sleeve as data. A detail is a JSON file in
//! `crates/engine/details/` (one line in `BUILT_IN` adds it). It goes to an **attach point** of a
//! template (`attach` of the template file: the kind, the edges, the values a detail may set) and
//! adds to the template: options, values, points, pieces and seams, sets some of the template's
//! values, and changes the outline of a piece between two of its points (`splice`).
//!
//! [`Template::with_details`] merges the details into the template's JSON and checks the result
//! as any template (every name known, no cycle, a source for every formula, closed outlines when
//! it drafts), so a detail that does not fit gets the same clear errors, and the evaluator needs
//! to know nothing about details. [`Template::offers`] says whether a template can take a detail:
//! it has the attach point and every name the detail uses.
//!
//! ```json
//! {
//!   "format": "toile-detail", "formatVersion": 1, "id": "neckline-v", "version": 1,
//!   "attach": "neckline",
//!   "sources": { "book": { "title": "…" } },
//!   "measurements": ["neck"],
//!   "options": [{ "name": "neckDepth", "min": 6, "max": 25, "default": 13 }],
//!   "set": [{ "name": "frontNeckDepth", "value": "neckDepth", "source": "assumed" }],
//!   "values": [], "points": [],
//!   "splice": [{ "piece": "front", "edge": "neckline", "curve": null, "through": [] }],
//!   "pieces": [], "seams": []
//! }
//! ```
//!
//! - `set`: new formulas for values of the template. Only the values that the attach point lists
//!   in its `set` can be set.
//! - `splice`: in the piece `piece`, the edge `edge` (from point A to point B of its outline) is
//!   replaced: its curve (`curve`: absent keeps the template's, `null` is a line, an object is a
//!   curve as in an outline) and the points between A and B (`through`: outline entries, none
//!   removes them). The edge keeps its name and its ends, so the seams of the template and of
//!   the detail that name it follow the new shape. `edges` and `edgeAllowances` (v2 ticket 18)
//!   name new spans of the changed outline and set their seam allowances.
//! - `for` (v2 ticket 18): the ids of the templates that the detail is drafted for. Without it,
//!   any template that has the attach point and the names.
//! - `marks` (v2 ticket 18): where a pocket goes on a piece, `{ "on": a cut piece, "through":
//!   [points] }` (an internal line), or `{ "on", "edge", "from", "to", "inset", "notches" }` (a
//!   line inside an edge and notches at its ends, cm along the edge). `"stitchMarks"`: the lines
//!   show as topstitch in the 3D view, `"one"` side as drawn or `"both"` halves of a folded piece.
//! - `splits` (v2 ticket 18): as the template's: the seams on an edge go to other edges. A side
//!   slit leaves only the part of the side seam above it. A seam with `"unless": "side"` is not
//!   sewn when a detail is on that attach point: a hem ruffle stops at a side slit.
//! - `open`, `closed` (neckline only, v2 ticket 07): more `options`, `values`, `points`, `pieces`,
//!   `seams` and `trims` for a garment that is open at the attach point (`"opening": true`: a
//!   button front) or closed there. A detail for an open one has `open` (it can be empty); a
//!   detail with only `open` is not offered for a closed one.
//! - `onlyWith` (v2 ticket 24): the choices that the detail needs, `{"waistFinish": "zip"}`. With
//!   another choice it is not in the list.
//! - `notWith` (v2 ticket 24): details of other attach points that do not go together with this
//!   one, `["pocket-patch-skirt"]`: with one of them on the design it is not in the list, and the
//!   other way round. `"lining"` in the list (v2 ticket 27): a lined design does not take the
//!   detail, and a design with it takes no lining.
//! - `measurements`, `options`, `values`, `points`, `pieces`, `seams`, `trims`, `sources`: added
//!   to the template's, as the template file writes them. A name that the template has is an error (a
//!   detail names its own things with its own words: `neckDepth`, not `depth`).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};

use serde_json::{Map, Value};

use super::{
    ATTACH_KINDS, Fields, Template, TemplateError, check_key, format_error, invalid, parse_sources,
};

/// The format name in a detail file.
pub const DETAIL_FORMAT: &str = "toile-detail";
/// The version of the detail format.
pub const DETAIL_FORMAT_VERSION: u64 = 1;

/// The built-in details, by file.
const BUILT_IN: &[(&str, &str)] = &[
    (
        "neckline-round",
        include_str!(concat!(env!("OUT_DIR"), "/details/neckline-round.json")),
    ),
    (
        "neckline-v",
        include_str!(concat!(env!("OUT_DIR"), "/details/neckline-v.json")),
    ),
    (
        "neckline-boat",
        include_str!(concat!(env!("OUT_DIR"), "/details/neckline-boat.json")),
    ),
    (
        "neckline-square",
        include_str!(concat!(env!("OUT_DIR"), "/details/neckline-square.json")),
    ),
    (
        "neckline-ruffle",
        include_str!(concat!(env!("OUT_DIR"), "/details/neckline-ruffle.json")),
    ),
    (
        "sleeve-sleeveless",
        include_str!(concat!(env!("OUT_DIR"), "/details/sleeve-sleeveless.json")),
    ),
    (
        "sleeve-cap",
        include_str!(concat!(env!("OUT_DIR"), "/details/sleeve-cap.json")),
    ),
    (
        "sleeve-short",
        include_str!(concat!(env!("OUT_DIR"), "/details/sleeve-short.json")),
    ),
    (
        "sleeve-three-quarter",
        include_str!(concat!(
            env!("OUT_DIR"),
            "/details/sleeve-three-quarter.json"
        )),
    ),
    (
        "sleeve-long",
        include_str!(concat!(env!("OUT_DIR"), "/details/sleeve-long.json")),
    ),
    (
        "sleeve-puff",
        include_str!(concat!(env!("OUT_DIR"), "/details/sleeve-puff.json")),
    ),
    (
        "sleeve-turned",
        include_str!(concat!(env!("OUT_DIR"), "/details/sleeve-turned.json")),
    ),
    (
        "hem-turned-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/details/hem-turned-skirt.json")),
    ),
    (
        "sleeve-cuff",
        include_str!(concat!(env!("OUT_DIR"), "/details/sleeve-cuff.json")),
    ),
    (
        "pleats-knife-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/details/pleats-knife-skirt.json")),
    ),
    (
        "pleats-box-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/details/pleats-box-skirt.json")),
    ),
    (
        "slit-side-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/details/slit-side-skirt.json")),
    ),
    (
        "slit-side-dress",
        include_str!(concat!(env!("OUT_DIR"), "/details/slit-side-dress.json")),
    ),
    (
        "ruffle-hem-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/details/ruffle-hem-skirt.json")),
    ),
    (
        "ruffle-hem-dress",
        include_str!(concat!(env!("OUT_DIR"), "/details/ruffle-hem-dress.json")),
    ),
    (
        "sleeve-ruffle",
        include_str!(concat!(env!("OUT_DIR"), "/details/sleeve-ruffle.json")),
    ),
    (
        "pocket-chest-t-shirt",
        include_str!(concat!(
            env!("OUT_DIR"),
            "/details/pocket-chest-t-shirt.json"
        )),
    ),
    (
        "pocket-chest-shirt",
        include_str!(concat!(env!("OUT_DIR"), "/details/pocket-chest-shirt.json")),
    ),
    (
        "pocket-inseam-skirt",
        include_str!(concat!(
            env!("OUT_DIR"),
            "/details/pocket-inseam-skirt.json"
        )),
    ),
    (
        "pocket-inseam-dress",
        include_str!(concat!(
            env!("OUT_DIR"),
            "/details/pocket-inseam-dress.json"
        )),
    ),
    (
        "pocket-patch-skirt",
        include_str!(concat!(env!("OUT_DIR"), "/details/pocket-patch-skirt.json")),
    ),
    (
        "pocket-patch-dress",
        include_str!(concat!(env!("OUT_DIR"), "/details/pocket-patch-dress.json")),
    ),
    (
        "collar-shirt",
        include_str!(concat!(env!("OUT_DIR"), "/details/collar-shirt.json")),
    ),
    (
        "collar-mandarin",
        include_str!(concat!(env!("OUT_DIR"), "/details/collar-mandarin.json")),
    ),
    (
        "collar-peter-pan",
        include_str!(concat!(env!("OUT_DIR"), "/details/collar-peter-pan.json")),
    ),
];

/// The built-in details, in the order of the files above (the order the Details list shows).
pub fn details() -> &'static [Detail] {
    static DETAILS: OnceLock<Vec<Detail>> = OnceLock::new();
    DETAILS.get_or_init(|| {
        BUILT_IN
            .iter()
            .map(|(id, text)| {
                let detail = Detail::parse(text)
                    .unwrap_or_else(|e| panic!("the built-in detail {id} is not valid: {e}"));
                assert_eq!(detail.id, *id, "the built-in detail {id} has another id");
                detail
            })
            .collect()
    })
}

/// The built-in detail with this id.
pub fn detail(id: &str) -> Option<&'static Detail> {
    details().iter().find(|d| d.id == id)
}

/// A checked detail file (its form; its names are checked when it is merged into a template).
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    pub id: String,
    pub version: u32,
    /// The kind of attach point it goes to (`ATTACH_KINDS`).
    pub attach: String,
    /// The names of its options, in order.
    pub option_names: Vec<String>,
    /// The keys of the cut pieces it adds, in order.
    pub piece_keys: Vec<String>,
    /// False (`"offered": false`): not in the Details list yet. A design that has it keeps it
    /// (the pleats of v2 ticket 18).
    pub offered: bool,
    /// `"onlyWith"` (v2 ticket 24): the choices of the design's options that the detail needs; it
    /// is not in the list with another (the pleats and an elastic waist).
    pub only_with: Vec<(String, String)>,
    /// `"notWith"` (v2 ticket 24): details of other attach points that do not go together with
    /// this one; with one of them on the design it is not in the list, and the other way round.
    pub not_with: Vec<String>,
    json: Map<String, Value>,
}

impl Detail {
    /// `"stitchMarks"` (v2 ticket 18): `"one"`, `"both"`, or none.
    pub(crate) fn stitched_marks(&self) -> Option<&str> {
        self.json.get("stitchMarks").and_then(Value::as_str)
    }

    /// True if a mark is the outline of a piece that goes on top (not a length of an edge).
    pub(crate) fn marks_outline(&self) -> bool {
        self.list("marks")
            .iter()
            .any(|m| m.get("through").is_some())
    }
}

const FIELDS: &[&str] = &[
    "format",
    "formatVersion",
    "id",
    "version",
    "attach",
    "sources",
    "measurements",
    "options",
    "set",
    "values",
    "points",
    "splice",
    "pieces",
    "seams",
    "trims",
    "splits",
    "open",
    "closed",
    "offered",
    "onlyWith",
    "notWith",
    "for",
    "marks",
    "stitchMarks",
];

/// The lists that `open` and `closed` can add to.
const VARIANT_FIELDS: &[&str] = &["options", "values", "points", "pieces", "seams", "trims"];

impl Detail {
    /// Reads and checks a detail file.
    pub fn parse(text: &str) -> Result<Detail, TemplateError> {
        let value: Value = serde_json::from_str(text)
            .map_err(|e| format_error("detail", format!("not valid JSON: {e}")))?;
        Detail::from_json(&value)
    }

    pub fn from_json(value: &Value) -> Result<Detail, TemplateError> {
        let root = Fields::object(value, "detail")?;
        if root.string("format")? != DETAIL_FORMAT {
            return Err(format_error("format", format!("not \"{DETAIL_FORMAT}\"")));
        }
        let format_version = root.uint("formatVersion")?;
        if format_version != DETAIL_FORMAT_VERSION {
            return Err(format_error(
                "formatVersion",
                format!(
                    "this engine reads detail format version {DETAIL_FORMAT_VERSION}, not {format_version}"
                ),
            ));
        }
        let id = root.string("id")?.to_owned();
        check_key(&id, "id")?;
        let version = u32::try_from(root.uint("version")?)
            .map_err(|_| format_error("version", "too large"))?;
        let attach = root.string("attach")?.to_owned();
        if !ATTACH_KINDS.contains(&attach.as_str()) {
            return Err(invalid(
                "attach",
                format!(
                    "'{attach}' is not an attach kind (they are {})",
                    ATTACH_KINDS.join(", ")
                ),
            ));
        }
        root.no_other(FIELDS)?;
        // The form of each part; the sources must parse.
        parse_sources(root.optional("sources"), "sources")?;
        for field in [
            "measurements",
            "options",
            "set",
            "values",
            "points",
            "splice",
            "pieces",
            "seams",
            "trims",
            "splits",
            "marks",
        ] {
            root.optional_array(field)?;
        }
        // The lists with those of the open and the closed variant.
        let mut all = value.as_object().cloned().unwrap_or_default();
        for variant in ["open", "closed"] {
            let Some(block) = root.optional(variant) else {
                continue;
            };
            let block = Fields::object(block, variant)?;
            block.no_other(VARIANT_FIELDS)?;
            for field in VARIANT_FIELDS {
                list_mut(&mut all, field).extend(block.optional_array(field)?.iter().cloned());
            }
        }
        let all = Value::Object(all);
        let all = Fields::object(&all, "detail")?;
        let names = |field: &str, key: &str| -> Result<Vec<String>, TemplateError> {
            all.optional_array(field)?
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    v.get(key)
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .ok_or_else(|| format_error(format!("{field}[{i}].{key}"), "a text"))
                })
                .collect()
        };
        let mut option_names = names("options", "name")?;
        let piece_keys = {
            let mut keys = Vec::new();
            for (i, piece) in all.optional_array("pieces")?.iter().enumerate() {
                let at = format!("pieces[{i}]");
                match piece.get("copies").and_then(Value::as_array) {
                    Some(copies) => {
                        for copy in copies {
                            keys.push(
                                copy.get("key")
                                    .and_then(Value::as_str)
                                    .ok_or_else(|| format_error(format!("{at}.copies"), "a key"))?
                                    .to_owned(),
                            );
                        }
                    }
                    None => keys.push(
                        piece
                            .get("key")
                            .and_then(Value::as_str)
                            .ok_or_else(|| format_error(format!("{at}.key"), "a text"))?
                            .to_owned(),
                    ),
                }
            }
            keys
        };
        let mut piece_keys: Vec<String> = piece_keys;
        for list in [&mut option_names, &mut piece_keys] {
            let mut seen = std::collections::BTreeSet::new();
            list.retain(|name| seen.insert(name.clone()));
        }
        Ok(Detail {
            id,
            version,
            attach,
            option_names,
            piece_keys,
            offered: root_offered(value)?,
            only_with: root_only_with(value)?,
            not_with: root_not_with(value)?,
            json: value.as_object().cloned().unwrap_or_default(),
        })
    }

    /// The catalog keys of the detail's texts: its name (`detail.<id>`), its options and
    /// choices, its pieces and the measurements it adds.
    pub fn text_keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        for variant in [None, Some("open"), Some("closed")] {
            keys.extend(self.variant_keys(variant));
        }
        keys.push(format!("detail.{}", self.id));
        let mut seen = std::collections::BTreeSet::new();
        keys.retain(|key| seen.insert(key.clone()));
        keys
    }

    fn variant_keys(&self, variant: Option<&str>) -> Vec<String> {
        let list = |field: &str| -> &[Value] { self.list_of(variant, field) };
        let mut keys = Vec::new();
        for option in list("options") {
            let Some(name) = option.get("name").and_then(Value::as_str) else {
                continue;
            };
            keys.push(format!("designOption.{name}"));
            for choice in option
                .get("choices")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                keys.push(format!("designChoice.{name}.{choice}"));
            }
        }
        keys.extend(self.piece_keys.iter().map(|k| format!("designPiece.{k}")));
        keys.extend(
            list("measurements")
                .iter()
                .filter_map(|m| m.as_str())
                .map(|m| format!("measurement.{m}")),
        );
        // The names that "How it is drafted" shows (ticket 14): values, pieces and edges.
        keys.extend(
            list("values")
                .iter()
                .filter_map(|v| v.get("name").and_then(Value::as_str))
                .map(|name| format!("designValue.{name}")),
        );
        keys.extend(
            list("trims")
                .iter()
                .filter_map(|t| t.get("key").and_then(Value::as_str))
                .map(|key| format!("designTrim.{key}")),
        );
        // The edges that a splice adds to a piece of the template (v2 ticket 18).
        for splice in list("splice") {
            let edges = splice.get("edges").and_then(Value::as_object);
            keys.extend(
                edges
                    .into_iter()
                    .flatten()
                    .map(|(name, _)| format!("designEdge.{name}")),
            );
        }
        // The named marks that seams sew onto (v2 ticket 26): the tech pack names them as edges.
        keys.extend(
            list("marks")
                .iter()
                .filter_map(|m| m.get("name").and_then(Value::as_str))
                .map(|name| format!("designEdge.{name}")),
        );
        for piece in list("pieces") {
            if let Some(key) = piece.get("key").and_then(Value::as_str) {
                keys.push(format!("designPiece.{key}"));
            }
            let edges = piece.get("edges").and_then(Value::as_object);
            keys.extend(
                edges
                    .into_iter()
                    .flatten()
                    .map(|(name, _)| format!("designEdge.{name}")),
            );
        }
        keys
    }

    /// The "worn" object of the cut piece `key` if it is worn round the neck (v2 ticket 21,
    /// [`crate::Engine::worn`]), in any variant of the detail.
    pub(crate) fn worn(&self, key: &str) -> Option<&Value> {
        [None, Some("open"), Some("closed")]
            .into_iter()
            .flat_map(|variant| self.list_of(variant, "pieces"))
            .filter(|piece| {
                let is_key = |p: &Value| p.get("key").and_then(Value::as_str) == Some(key);
                is_key(piece)
                    || piece
                        .get("copies")
                        .and_then(Value::as_array)
                        .is_some_and(|copies| copies.iter().any(is_key))
            })
            .find_map(|piece| piece.get("worn"))
    }

    fn list(&self, field: &str) -> &[Value] {
        self.list_of(None, field)
    }

    /// A list of the file, or of its `open` or `closed` block.
    fn list_of(&self, variant: Option<&str>, field: &str) -> &[Value] {
        let block = match variant {
            None => Some(&self.json),
            Some(name) => self.json.get(name).and_then(Value::as_object),
        };
        block
            .and_then(|block| block.get(field))
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }
}

impl Template {
    /// The attach point of a kind.
    pub fn attach_point(&self, kind: &str) -> Option<&super::AttachDef> {
        self.attach.iter().find(|a| a.kind == kind)
    }

    /// The template with these details merged in (at most one for each attach point), checked
    /// as a template. The details are merged in the order of the template's attach points, so
    /// the pieces and seams come in the same order whatever order they are given in.
    pub fn with_details(&self, details: &[&Detail]) -> Result<Template, TemplateError> {
        let mut ordered: Vec<&Detail> = details.to_vec();
        ordered.sort_by_key(|d| {
            self.attach
                .iter()
                .position(|a| a.kind == d.attach)
                .unwrap_or(usize::MAX)
        });
        for pair in ordered.windows(2) {
            if pair[0].attach == pair[1].attach {
                return Err(invalid(
                    format!("details.{}", pair[1].id),
                    format!(
                        "'{}' and '{}' go to the same attach point '{}'",
                        pair[0].id, pair[1].id, pair[0].attach
                    ),
                ));
            }
        }
        let taken: Vec<&str> = ordered.iter().map(|d| d.attach.as_str()).collect();
        let mut json = self.json.clone();
        for detail in ordered {
            self.merge(&mut json, detail, &taken)?;
        }
        Template::from_json(&json)
    }

    /// True if the template can take the detail: it has the attach point, and the merged
    /// template is a valid template (every name that the detail uses is the template's or its
    /// own, no cycle).
    pub fn offers(&self, detail: &Detail) -> bool {
        self.with_details(&[detail]).is_ok()
    }

    /// `taken`: the attach points that have a detail in this merge.
    fn merge(
        &self,
        json: &mut Value,
        detail: &Detail,
        taken: &[&str],
    ) -> Result<(), TemplateError> {
        let at = format!("details.{}", detail.id);
        let attach = self.attach_point(&detail.attach).ok_or_else(|| {
            invalid(
                &at,
                format!("the template has no attach point '{}'", detail.attach),
            )
        })?;
        // A detail drafted for some templates only (v2 ticket 18).
        if let Some(list) = detail.json.get("for") {
            let named = list
                .as_array()
                .is_some_and(|l| l.iter().any(|t| t.as_str() == Some(self.id.as_str())));
            if !named {
                return Err(invalid(&at, "the detail is not drafted for this template"));
            }
        }
        // The parts for a garment that is open there, or closed.
        let variant = if attach.opening { "open" } else { "closed" };
        let fits = match attach.opening {
            true => detail.json.contains_key("open"),
            false => detail.json.contains_key("closed") || !detail.json.contains_key("open"),
        };
        if !fits {
            return Err(invalid(
                &at,
                match attach.opening {
                    true => "the detail does not go on an open front",
                    false => "the detail needs an open front",
                },
            ));
        }
        let listed = |field: &str| -> Vec<Value> {
            let variant = detail.list_of(Some(variant), field);
            detail.list(field).iter().chain(variant).cloned().collect()
        };
        let root = json
            .as_object_mut()
            .ok_or_else(|| format_error("template", "an object"))?;

        // Sources: the detail's own; a key the template has with another content is an error.
        let sources = parse_sources(detail.json.get("sources"), &format!("{at}.sources"))?;
        if !sources.is_empty() {
            let map = object_mut(root, "sources");
            for (key, source) in detail.json["sources"].as_object().into_iter().flatten() {
                match map.get(key) {
                    Some(old) if old != source => {
                        return Err(invalid(
                            format!("{at}.sources.{key}"),
                            "the template has a source with this key and another content",
                        ));
                    }
                    _ => {
                        map.insert(key.clone(), source.clone());
                    }
                }
            }
        }

        // Measurements the template does not list yet.
        let measurements = list_mut(root, "measurements");
        for m in detail.list("measurements") {
            if !measurements.contains(m) {
                measurements.push(m.clone());
            }
        }

        // New formulas for values of the template.
        for (i, entry) in detail.list("set").iter().enumerate() {
            let at_set = format!("{at}.set[{i}]");
            let fields = Fields::object(entry, &at_set)?;
            let name = fields.string("name")?;
            fields.no_other(&["name", "value", "source"])?;
            if !attach.set.iter().any(|s| s == name) {
                return Err(invalid(
                    &at_set,
                    format!(
                        "a detail of the attach point '{}' cannot set '{name}' (it can set {})",
                        attach.kind,
                        attach.set.join(", ")
                    ),
                ));
            }
            let value = fields.get("value")?.clone();
            let source = fields.get("source")?.clone();
            let target = list_mut(root, "values")
                .iter_mut()
                .find(|v| v.get("name").and_then(Value::as_str) == Some(name))
                .and_then(Value::as_object_mut)
                .ok_or_else(|| invalid(&at_set, format!("'{name}' is not a value")))?;
            target.insert("value".to_owned(), value);
            target.insert("source".to_owned(), source);
        }

        // New things, in the template's own form.
        for field in ["options", "values", "points"] {
            list_mut(root, field).extend(listed(field));
        }

        for (i, splice) in detail.list("splice").iter().enumerate() {
            splice_edge(root, splice, &format!("{at}.splice[{i}]"))?;
        }

        for field in ["pieces", "trims"] {
            list_mut(root, field).extend(listed(field));
        }
        for mut seam in listed("seams") {
            let unless = seam.as_object_mut().and_then(|s| s.remove("unless"));
            if !unless.is_some_and(|u| u.as_str().is_some_and(|u| taken.contains(&u))) {
                list_mut(root, "seams").push(seam);
            }
        }
        list_mut(root, "splits").extend(detail.list("splits").iter().cloned());
        list_mut(root, "marks").extend(detail.list("marks").iter().cloned());
        Ok(())
    }
}

fn object_mut<'a>(root: &'a mut Map<String, Value>, field: &str) -> &'a mut Map<String, Value> {
    let value = root
        .entry(field.to_owned())
        .or_insert_with(|| Value::Object(Map::new()));
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    value.as_object_mut().expect("an object")
}

fn list_mut<'a>(root: &'a mut Map<String, Value>, field: &str) -> &'a mut Vec<Value> {
    let value = root
        .entry(field.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !value.is_array() {
        *value = Value::Array(Vec::new());
    }
    value.as_array_mut().expect("a list")
}

/// The point name of an outline entry (a text, or an object with `point`).
fn entry_point(entry: &Value) -> Option<&str> {
    match entry {
        Value::String(name) => Some(name),
        other => other.get("point").and_then(Value::as_str),
    }
}

/// Applies one `splice` to the JSON of the template (see the module documentation).
fn splice_edge(
    root: &mut Map<String, Value>,
    splice: &Value,
    at: &str,
) -> Result<(), TemplateError> {
    let fields = Fields::object(splice, at)?;
    let piece_key = fields.string("piece")?;
    let edge = fields.string("edge")?;
    fields.no_other(&[
        "piece",
        "edge",
        "curve",
        "through",
        "edges",
        "edgeAllowances",
        "pleats",
        "darts",
    ])?;
    let piece = list_mut(root, "pieces")
        .iter_mut()
        .find(|p| p.get("key").and_then(Value::as_str) == Some(piece_key))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid(at, format!("'{piece_key}' is not a piece of the template")))?;
    let ends: Vec<String> = piece
        .get("edges")
        .and_then(|e| e.get(edge))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let [from, to] = ends.as_slice() else {
        return Err(invalid(
            at,
            format!("'{edge}' is not an edge of '{piece_key}'"),
        ));
    };
    let outline = piece
        .get_mut("outline")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| format_error(at, "the piece has no outline"))?;
    let position =
        |outline: &[Value], name: &str| outline.iter().position(|e| entry_point(e) == Some(name));
    let (Some(from_index), Some(to_index)) = (position(outline, from), position(outline, to))
    else {
        return Err(invalid(at, "the edge's points are not in the outline"));
    };
    let n = outline.len();
    // The entries between the ends go; the new ones take their place.
    let mut between = Vec::new();
    let mut i = (from_index + 1) % n;
    while i != to_index {
        between.push(i);
        i = (i + 1) % n;
    }
    between.sort_unstable_by(|a, b| b.cmp(a));
    for index in between {
        outline.remove(index);
    }
    let from_index = position(outline, from).expect("the start stays");
    let through: Vec<Value> = match fields.optional("through") {
        None => Vec::new(),
        Some(Value::Array(list)) => list.clone(),
        Some(_) => return Err(format_error(format!("{at}.through"), "a list")),
    };
    // A dart on the changed edge goes with its points, if the new path does not name them.
    let kept: Vec<String> = outline
        .iter()
        .chain(&through)
        .filter_map(|e| entry_point(e).map(str::to_owned))
        .collect();
    outline.splice(from_index + 1..from_index + 1, through);
    if let Some(darts) = piece.get_mut("darts").and_then(Value::as_array_mut) {
        darts.retain(|dart| {
            dart.as_array().is_some_and(|names| {
                names
                    .iter()
                    .all(|n| n.as_str().is_some_and(|n| kept.iter().any(|k| k == n)))
            })
        });
    }
    // The pleats that a detail puts on the edge.
    if let Some(pleats) = fields.optional("pleats") {
        let pleats = pleats
            .as_array()
            .ok_or_else(|| format_error(format!("{at}.pleats"), "a list"))?;
        list_mut(piece, "pleats").extend(pleats.iter().cloned());
    }
    // And darts on the new path (v2 ticket 24: a pleated skirt keeps its shaping).
    if let Some(darts) = fields.optional("darts") {
        let darts = darts
            .as_array()
            .ok_or_else(|| format_error(format!("{at}.darts"), "a list"))?;
        list_mut(piece, "darts").extend(darts.iter().cloned());
    }
    // New named edges on the changed outline, and their seam allowances.
    for field in ["edges", "edgeAllowances"] {
        let Some(added) = fields.optional(field) else {
            continue;
        };
        let added = added
            .as_object()
            .ok_or_else(|| format_error(format!("{at}.{field}"), "an object"))?;
        let map = object_mut(piece, field);
        for (name, value) in added {
            if field == "edges" && map.contains_key(name) {
                return Err(invalid(at, format!("the piece has an edge '{name}'")));
            }
            map.insert(name.clone(), value.clone());
        }
    }
    let outline = piece
        .get_mut("outline")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| format_error(at, "the piece has no outline"))?;
    if let Some(curve) = fields.optional("curve") {
        let name = from.clone();
        outline[from_index] = match curve {
            Value::Null => Value::String(name),
            curve => {
                let mut map = Map::new();
                map.insert("point".to_owned(), Value::String(name));
                map.insert("curve".to_owned(), curve.clone());
                Value::Object(map)
            }
        };
    }
    Ok(())
}

/// `"onlyWith"` of a detail file: option name → the choice it needs.
fn root_only_with(value: &Value) -> Result<Vec<(String, String)>, TemplateError> {
    let Some(only) = value.get("onlyWith") else {
        return Ok(Vec::new());
    };
    only.as_object()
        .and_then(|only| {
            only.iter()
                .map(|(name, choice)| Some((name.clone(), choice.as_str()?.to_owned())))
                .collect()
        })
        .ok_or_else(|| format_error("onlyWith", "option names with a choice each"))
}

/// `"notWith"` of a detail file: ids of details.
fn root_not_with(value: &Value) -> Result<Vec<String>, TemplateError> {
    let Some(list) = value.get("notWith") else {
        return Ok(Vec::new());
    };
    list.as_array()
        .and_then(|list| {
            list.iter()
                .map(|id| Some(id.as_str()?.to_owned()))
                .collect()
        })
        .ok_or_else(|| format_error("notWith", "a list of detail ids"))
}

/// `"offered"` of a detail file: true without it.
fn root_offered(value: &Value) -> Result<bool, TemplateError> {
    let fields = Fields::object(value, "detail")?;
    Ok(fields.optional_bool("offered")?.unwrap_or(true))
}

/// Attach kind → the ids of the details that fit it.
pub type Offered = BTreeMap<String, Vec<&'static str>>;

/// The details that a template can take, for each of its attach points: kind → detail ids, in
/// the order of the built-in list. Made once for each built-in template.
pub fn offered(template: &Template) -> Offered {
    static CACHE: OnceLock<Mutex<HashMap<(String, u32), Offered>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = (template.id.clone(), template.version);
    if let Some(found) = cache.lock().expect("the cache").get(&key) {
        return found.clone();
    }
    let mut out = Offered::new();
    for attach in &template.attach {
        out.entry(attach.kind.clone()).or_default();
    }
    for detail in details() {
        if detail.offered
            && template.attach_point(&detail.attach).is_some()
            && template.offers(detail)
        {
            out.entry(detail.attach.clone())
                .or_default()
                .push(detail.id.as_str());
        }
    }
    cache.lock().expect("the cache").insert(key, out.clone());
    out
}
