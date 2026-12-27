//! Reads a flat file. Written by hand on `serde_json::Value`: a derived reader of these types
//! added some 30 KB (after gzip) to the engine's wasm. A key that an object does not have in its
//! list is an error, so a misspelled key does not pass without a message.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::{
    At, Element, FLAT_FORMAT, Flat, Measure, MeasureKind, Names, Num, PathItem, SleevePart, Toward,
    Variant, ViewName, Weight,
};
use crate::template::Expr;

type Read<T> = Result<T, String>;

pub(super) fn flat(text: &str) -> Read<Flat> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let o = object(&value)?;
    known(
        o,
        &[
            "format",
            "formatVersion",
            "id",
            "front",
            "back",
            "measures",
            "replaces",
            "open",
            "closed",
            "shows",
            "hidden",
        ],
    )?;
    if string(o, "format")? != FLAT_FORMAT || need(o, "formatVersion")?.as_u64() != Some(1) {
        return Err(format!("not a {FLAT_FORMAT} of version 1"));
    }
    let lists = lists(o)?;
    Ok(Flat {
        id: string(o, "id")?,
        front: lists.front,
        back: lists.back,
        measures: lists.measures,
        replaces: strings(o.get("replaces"))?,
        open: o.get("open").map(variant).transpose()?,
        closed: o.get("closed").map(variant).transpose()?,
        shows: strings(o.get("shows"))?,
        hidden: strings(o.get("hidden"))?,
    })
}

fn variant(value: &Value) -> Read<Variant> {
    let o = object(value)?;
    known(o, &["front", "back", "measures"])?;
    lists(o)
}

fn lists(o: &Map<String, Value>) -> Read<Variant> {
    Ok(Variant {
        front: each(o.get("front"), element)?,
        back: each(o.get("back"), element)?,
        measures: each(o.get("measures"), measure)?,
    })
}

fn element(value: &Value) -> Read<Element> {
    let o = object(value)?;
    let kind = string(o, "type")?;
    Ok(match kind.as_str() {
        "piece" => {
            known(o, &["type", "piece", "move", "turned", "at"])?;
            let mut moves = BTreeMap::new();
            if let Some(value) = o.get("move") {
                for (name, place) in object(value)? {
                    moves.insert(name.clone(), at(place)?);
                }
            }
            let mut turned = BTreeMap::new();
            if let Some(value) = o.get("turned") {
                for (name, place) in object(value)? {
                    turned.insert(name.clone(), at(place)?);
                }
            }
            Element::Piece {
                piece: names(need(o, "piece")?)?,
                moves,
                turned,
                at: o.get("at").map(at).transpose()?,
            }
        }
        "inside" => {
            known(o, &["type", "from", "to"])?;
            Element::Inside {
                from: names(need(o, "from")?)?,
                to: names(need(o, "to")?)?,
            }
        }
        "band" => {
            known(o, &["type", "edge", "width", "toward", "round", "extend"])?;
            Element::Band {
                edge: names(need(o, "edge")?)?,
                width: num(need(o, "width")?)?,
                toward: toward(o)?,
                round: o.get("round").map(num).transpose()?,
                extend: o.get("extend").map(num).transpose()?,
            }
        }
        "sleeve" => {
            known(
                o,
                &[
                    "type", "piece", "armhole", "cuff", "puff", "ruffle", "turn", "under",
                ],
            )?;
            Element::Sleeve {
                piece: string(o, "piece")?,
                armhole: each(Some(need(o, "armhole")?), |chain| strings(Some(chain)))?,
                cuff: o.get("cuff").map(|_| string(o, "cuff")).transpose()?,
                turn: o.get("turn").map(num).transpose()?,
                puff: o.get("puff").map(num).transpose()?,
                ruffle: o.get("ruffle").map(|_| string(o, "ruffle")).transpose()?,
                under: o.get("under").map(|_| string(o, "under")).transpose()?,
            }
        }
        "gather" => {
            known(o, &["type", "edge", "offset", "depth", "ticks"])?;
            Element::Gather {
                edge: names(need(o, "edge")?)?,
                offset: o.get("offset").map(num).transpose()?,
                depth: num(need(o, "depth")?)?,
                ticks: flag(o, "ticks")?,
            }
        }
        "line" => {
            known(
                o,
                &[
                    "type", "path", "weight", "dash", "mirror", "fill", "inside", "behind", "with",
                ],
            )?;
            Element::Line {
                path: each(Some(need(o, "path")?), path_item)?,
                weight: match o.get("weight").and_then(Value::as_str) {
                    None | Some("outline") => Weight::Outline,
                    Some("detail") => Weight::Detail,
                    Some(other) => return Err(format!("weight '{other}'")),
                },
                dash: flag(o, "dash")?,
                mirror: flag(o, "mirror")?,
                fill: flag(o, "fill")?,
                inside: flag(o, "inside")?,
                behind: flag(o, "behind")?,
                with: o.get("with").map(|_| string(o, "with")).transpose()?,
            }
        }
        "button" => {
            known(o, &["type", "at", "trim", "mirror"])?;
            Element::Button {
                at: at(need(o, "at")?)?,
                trim: string(o, "trim")?,
                mirror: flag(o, "mirror")?,
            }
        }
        "ruffle" => {
            known(o, &["type", "edge", "piece", "toward", "flare"])?;
            Element::Ruffle {
                edge: names(need(o, "edge")?)?,
                piece: string(o, "piece")?,
                toward: toward(o)?,
                flare: o.get("flare").map(num).transpose()?,
            }
        }
        "slit" => {
            known(o, &["type", "edge"])?;
            Element::Slit {
                edge: names(need(o, "edge")?)?,
            }
        }
        "pocket" => {
            known(o, &["type", "piece", "mirror"])?;
            Element::Pocket {
                piece: names(need(o, "piece")?)?,
                mirror: flag(o, "mirror")?,
            }
        }
        "mouth" => {
            known(o, &["type", "edge", "from", "to"])?;
            Element::Mouth {
                edge: names(need(o, "edge")?)?,
                from: num(need(o, "from")?)?,
                to: num(need(o, "to")?)?,
            }
        }
        other => return Err(format!("element '{other}'")),
    })
}

fn toward(o: &Map<String, Value>) -> Read<Toward> {
    match o.get("toward").and_then(Value::as_str) {
        None | Some("out") => Ok(Toward::Out),
        Some("in") => Ok(Toward::In),
        Some(other) => Err(format!("toward '{other}'")),
    }
}

fn path_item(value: &Value) -> Read<PathItem> {
    if value.is_array() {
        return Ok(PathItem::Line(at(value)?));
    }
    let o = object(value)?;
    if let Some(curve) = o.get("c") {
        known(o, &["c"])?;
        return Ok(PathItem::Curve { c: three(curve)? });
    }
    known(o, &["edge", "reverse"])?;
    Ok(PathItem::Edge {
        edge: names(need(o, "edge")?)?,
        reverse: flag(o, "reverse")?,
    })
}

fn measure(value: &Value) -> Read<Measure> {
    let o = object(value)?;
    let kind = string(o, "kind")?;
    let both =
        || -> Read<(Names, Names)> { Ok((names(need(o, "from")?)?, names(need(o, "to")?)?)) };
    let (kind, keys): (MeasureKind, &[&str]) = match kind.as_str() {
        "width" => (
            MeasureKind::Width {
                at: names(need(o, "at")?)?,
            },
            &["at"],
        ),
        "height" => {
            let (from, to) = both()?;
            let plus = o.get("plus").map(num).transpose()?;
            (
                MeasureKind::Height { from, to, plus },
                &["from", "to", "plus"],
            )
        }
        "value" => (
            MeasureKind::Value {
                value: num(need(o, "value")?)?,
            },
            &["value"],
        ),
        "mouth" => (
            MeasureKind::Mouth {
                below: flag(o, "below")?,
            },
            &["below"],
        ),
        "straight" => {
            let (from, to) = both()?;
            (MeasureKind::Straight { from, to }, &["from", "to"])
        }
        "edges" => (
            MeasureKind::Edges {
                edges: each(Some(need(o, "edges")?), names)?,
                times: o.get("times").map(number).transpose()?,
            },
            &["edges", "times"],
        ),
        "sleeve" => (
            MeasureKind::Sleeve {
                part: match string(o, "part")?.as_str() {
                    "length" => SleevePart::Length,
                    "upper" => SleevePart::Upper,
                    "opening" => SleevePart::Opening,
                    "cuffHeight" => SleevePart::CuffHeight,
                    "cuffLength" => SleevePart::CuffLength,
                    "ruffleHeight" => SleevePart::RuffleHeight,
                    other => return Err(format!("sleeve part '{other}'")),
                },
            },
            &["part"],
        ),
        other => return Err(format!("measure kind '{other}'")),
    };
    if let Some(key) = o.keys().find(|key| {
        !["name", "view", "kind", "shift", "line"].contains(&key.as_str())
            && !keys.contains(&key.as_str())
    }) {
        return Err(format!("unknown key '{key}'"));
    }
    Ok(Measure {
        name: string(o, "name")?,
        view: match string(o, "view")?.as_str() {
            "front" => ViewName::Front,
            "back" => ViewName::Back,
            other => return Err(format!("view '{other}'")),
        },
        kind,
        shift: o.get("shift").map(at).transpose()?,
        line: o
            .get("line")
            .map(|value| match value.as_array().map(Vec::as_slice) {
                Some([a, b]) => Ok([at(a)?, at(b)?]),
                _ => Err(format!("not two places: {value}")),
            })
            .transpose()?,
    })
}

fn object(value: &Value) -> Read<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| format!("not an object: {value}"))
}

fn known(o: &Map<String, Value>, keys: &[&str]) -> Read<()> {
    match o.keys().find(|key| !keys.contains(&key.as_str())) {
        Some(key) => Err(format!("unknown key '{key}'")),
        None => Ok(()),
    }
}

fn need<'a>(o: &'a Map<String, Value>, key: &str) -> Read<&'a Value> {
    o.get(key).ok_or_else(|| format!("no '{key}'"))
}

fn string(o: &Map<String, Value>, key: &str) -> Read<String> {
    text(need(o, key)?)
}

fn text(value: &Value) -> Read<String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("not a text: {value}"))
}

/// The items of an array; none if there is no array.
fn each<T>(value: Option<&Value>, read: impl Fn(&Value) -> Read<T>) -> Read<Vec<T>> {
    match value {
        None => Ok(Vec::new()),
        Some(value) => value
            .as_array()
            .ok_or_else(|| format!("not a list: {value}"))?
            .iter()
            .map(read)
            .collect(),
    }
}

fn strings(value: Option<&Value>) -> Read<Vec<String>> {
    each(value, text)
}

fn flag(o: &Map<String, Value>, key: &str) -> Read<bool> {
    o.get(key).map_or(Ok(false), |value| {
        value
            .as_bool()
            .ok_or_else(|| format!("'{key}' is not true or false"))
    })
}

fn number(value: &Value) -> Read<f64> {
    value
        .as_f64()
        .ok_or_else(|| format!("not a number: {value}"))
}

fn num(value: &Value) -> Read<Num> {
    let expr = match value.as_str() {
        Some(formula) => Expr::parse(formula).map_err(|e| format!("'{formula}': {e}"))?,
        None => Expr::Number(number(value)?),
    };
    Ok(Num { expr })
}

fn at(value: &Value) -> Read<At> {
    match value.as_array().map(Vec::as_slice) {
        Some([x, y]) => Ok([num(x)?, num(y)?]),
        _ => Err(format!("not a place [x, y]: {value}")),
    }
}

fn three(value: &Value) -> Read<[At; 3]> {
    match value.as_array().map(Vec::as_slice) {
        Some([a, b, c]) => Ok([at(a)?, at(b)?, at(c)?]),
        _ => Err(format!("not three places: {value}")),
    }
}

fn names(value: &Value) -> Read<Names> {
    Ok(match value {
        Value::Array(_) => Names::Any(strings(Some(value))?),
        _ => Names::One(text(value)?),
    })
}
