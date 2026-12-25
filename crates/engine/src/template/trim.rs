//! The trims that a template or a detail declares (v2 ticket 17, `crate::trim`): buttons, a zip or
//! topstitch on edges of cut pieces.
//!
//! ```json
//! "trims": [
//!   { "key": "frontButtons", "kind": "buttons", "on": ["front.center"], "start": false,
//!     "size": 1.2, "count": 5, "first": 3, "last": 8, "offset": 0, "source": "assumed" },
//!   { "key": "centerZip", "kind": "zip", "on": ["back.center"], "start": true,
//!     "length": "length / 2", "invisible": true, "source": "assumed" },
//!   { "key": "hems", "kind": "topstitch", "on": ["front.hem", "back.hem"], "start": false,
//!     "offset": 1.5, "rows": 2, "source": "assumed" }
//! ]
//! ```
//!
//! - Lengths are cm, numbers or formulas; `count` and `rows` are whole numbers. Buttons have
//!   `count` or `spacing`, not both.
//! - `on`: edges (`piece.edge`, the key of a cut piece). On a folded piece the edge is on both
//!   halves (the fold line itself once); `{ "edge": "stand.end", "mirrored": false }` takes one
//!   half only (v2 ticket 07: the one button of a collar stand).
//! - `start`: a new design has the trim (default false: it is offered only).
//! - Entries with the same `key` are one trim (a sleeve detail adds its hems to the template's):
//!   the same kind; the values and `start` of the first entry.

use serde_json::Value;

use super::{
    Fields, PieceDef, Quantity, SideDef, TemplateError, check_name, format_error, invalid,
};

/// The fields of a `trims` entry that every kind has.
const COMMON: [&str; 5] = ["key", "kind", "on", "start", "source"];

/// The values of a declared trim (cm).
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // a few in a template
pub enum TrimDefKind {
    Buttons {
        size: Quantity,
        /// `Ok`: a count; `Err`: a spacing.
        row: Result<u32, Quantity>,
        first: Quantity,
        last: Quantity,
        offset: Quantity,
    },
    Zip {
        length: Quantity,
        invisible: bool,
    },
    Topstitch {
        offset: Quantity,
        rows: u8,
    },
}

impl TrimDefKind {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Buttons { .. } => "buttons",
            Self::Zip { .. } => "zip",
            Self::Topstitch { .. } => "topstitch",
        }
    }
}

/// A trim that a template declares.
#[derive(Debug, Clone, PartialEq)]
pub struct TrimDef {
    pub key: String,
    pub kind: TrimDefKind,
    /// The edges, each as a seam side (its cut piece and edge), and for a folded piece the one
    /// half that the trim is on (`Some(true)`: the mirrored one); `None`: both.
    pub on: Vec<(SideDef, Option<bool>)>,
    pub start: bool,
}

/// Parses `trims`. `quantity` reads a number or a formula (it checks the names), `source` the
/// entry's source, `side` an edge of a cut piece.
pub(super) fn parse(
    list: &[Value],
    pieces: &[PieceDef],
    mut quantity: impl FnMut(&Value, &str) -> Result<Quantity, TemplateError>,
    source: impl Fn(Option<&Value>, &str) -> Result<(), TemplateError>,
) -> Result<Vec<TrimDef>, TemplateError> {
    let mut out: Vec<TrimDef> = Vec::new();
    for (i, value) in list.iter().enumerate() {
        let at = format!("trims[{i}]");
        let fields = Fields::object(value, &at)?;
        let key = fields.string("key")?.to_owned();
        let at = format!("trims.{key}");
        let fields = fields.at(&at);
        check_name(&key, &at)?;
        let kind = fields.string("kind")?;
        let mut length = |name: &str, default: Option<f64>| -> Result<Quantity, TemplateError> {
            match fields.optional(name) {
                Some(v) => quantity(v, &format!("{at}.{name}")),
                None => match default {
                    Some(d) => quantity(&Value::from(d), &format!("{at}.{name}")),
                    None => Err(format_error(format!("{at}.{name}"), "a number (cm)")),
                },
            }
        };
        let (kind, own): (TrimDefKind, &[&str]) = match kind {
            "buttons" => {
                let row = match (fields.optional("count"), fields.optional("spacing")) {
                    (Some(n), None) => Ok(n
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or_else(|| format_error(format!("{at}.count"), "a whole number"))?),
                    (None, Some(_)) => Err(length("spacing", None)?),
                    _ => return Err(invalid(&at, "buttons have \"count\" or \"spacing\"")),
                };
                (
                    TrimDefKind::Buttons {
                        size: length("size", None)?,
                        row,
                        first: length("first", Some(0.0))?,
                        last: length("last", Some(0.0))?,
                        offset: length("offset", Some(0.0))?,
                    },
                    &["size", "count", "spacing", "first", "last", "offset"],
                )
            }
            "zip" => (
                TrimDefKind::Zip {
                    length: length("length", None)?,
                    invisible: fields.optional_bool("invisible")?.unwrap_or(false),
                },
                &["length", "invisible"],
            ),
            "topstitch" => (
                TrimDefKind::Topstitch {
                    offset: length("offset", None)?,
                    rows: fields
                        .optional("rows")
                        .map_or(Some(1), Value::as_u64)
                        .filter(|r| (1..=2).contains(r))
                        .ok_or_else(|| format_error(format!("{at}.rows"), "1 or 2"))?
                        as u8,
                },
                &["offset", "rows"],
            ),
            other => {
                return Err(invalid(
                    format!("{at}.kind"),
                    format!("'{other}' is not a trim (they are buttons, zip, topstitch)"),
                ));
            }
        };
        let known: Vec<&str> = COMMON.iter().chain(own).copied().collect();
        fields.no_other(&known)?;
        let on = fields.array("on")?;
        if on.is_empty() {
            return Err(format_error(format!("{at}.on"), "a list of edges"));
        }
        let on = on
            .iter()
            .map(|edge| {
                // `{ "edge": "stand.end", "mirrored": false }`: one half of a folded piece.
                let half = edge.get("mirrored").and_then(Value::as_bool);
                if !edge.is_string() && half.is_none() {
                    return Err(format_error(
                        format!("{at}.on"),
                        "\"piece.edge\" or { \"edge\": …, \"mirrored\": … }",
                    ));
                }
                Ok((super::side(edge, pieces, &[], &format!("{at}.on"))?, half))
            })
            .collect::<Result<Vec<_>, _>>()?;
        source(fields.optional("source"), &format!("{at}.source"))?;
        let start = fields.optional_bool("start")?.unwrap_or(false);
        if let Some(first) = out.iter().find(|t| t.key == key)
            && first.kind.name() != kind.name()
        {
            return Err(invalid(&at, "two trims with this key and another kind"));
        }
        out.push(TrimDef {
            key,
            kind,
            on,
            start,
        });
    }
    Ok(out)
}
