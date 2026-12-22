//! The template format's errors, and the T-shirt at the four sizes of the Vietnamese women's
//! chart (v2 ticket 01).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use toile_avatar::Measurements;

use super::*;
use crate::geometry::{Point, cubic_length};

/// A small template: one square piece of side `values.side` (cm), with these values added.
fn small(values: Value) -> Value {
    let mut list = values.as_array().cloned().unwrap_or_default();
    if !list.iter().any(|v| v["name"] == "side") {
        list.push(json!({ "name": "side", "value": "bust / 4", "source": "assumed" }));
    }
    json!({
        "format": "toile-template", "formatVersion": 1, "id": "square", "version": 1,
        "measurements": ["bust"],
        "options": [{ "name": "fit", "choices": ["close", "loose"], "default": "close" }],
        "values": list,
        "points": [
            { "name": "A", "x": 0, "y": 0, "source": "assumed" },
            { "name": "B", "x": "side", "y": 0, "source": "assumed" },
            { "name": "C", "x": "side", "y": "side", "source": "assumed" },
            { "name": "D", "x": 0, "y": "side", "source": "assumed" }
        ],
        "pieces": [{ "key": "square", "outline": ["A", "B", "C", "D"], "source": "assumed",
                     "edges": { "top": ["A", "B"] } }]
    })
}

fn load(value: Value) -> Result<Template, TemplateError> {
    Template::from_json(&value)
}

fn load_error(value: Value) -> TemplateError {
    load(value).expect_err("the template is not valid")
}

#[test]
fn a_syntax_error_says_where_and_what() {
    let e = load_error(small(json!([
        { "name": "side", "value": "bust / / 4", "source": "assumed" }
    ])));
    assert_eq!(e.at, "values.side.value");
    assert!(matches!(e.kind, TemplateErrorKind::Syntax(_)), "{e:?}");
    assert_eq!(
        e.to_string(),
        "values.side.value: syntax error at character 8: expected a number, a name or '(', found '/'"
    );
}

#[test]
fn an_unknown_name_says_which() {
    let e = load_error(small(json!([
        { "name": "side", "value": "bust / 4 + ease", "source": "assumed" }
    ])));
    assert_eq!(e.at, "values.side.value");
    assert_eq!(e.kind, TemplateErrorKind::UnknownName("ease".into()));
    assert!(
        e.to_string()
            .starts_with("values.side.value: unknown name 'ease'"),
        "{e}"
    );
    // A measurement the template does not list is unknown too, and so is a point without .x/.y.
    let e = load_error(small(
        json!([{ "name": "side", "value": "waist / 4", "source": "assumed" }]),
    ));
    assert_eq!(e.kind, TemplateErrorKind::UnknownName("waist".into()));
    let e = load_error(small(json!([
        { "name": "w", "value": "B", "source": "assumed" }
    ])));
    assert_eq!(
        e.to_string(),
        "values.w.value: 'B' is a point: use B.x or B.y"
    );
}

#[test]
fn a_cycle_names_its_values_in_order() {
    let e = load_error(small(json!([
        { "name": "a", "value": "b + 1", "source": "assumed" },
        { "name": "b", "value": "c * 2", "source": "assumed" },
        { "name": "c", "value": "a - 1", "source": "assumed" }
    ])));
    assert_eq!(
        e.kind,
        TemplateErrorKind::Cycle(vec!["a".into(), "b".into(), "c".into(), "a".into()])
    );
    assert_eq!(
        e.to_string(),
        "values.a: a cycle: a → b → c → a (a value cannot depend on itself)"
    );
    // Through a point and an edge length: the side depends on the top edge, which is drawn from
    // the side.
    let e = load_error(small(
        json!([{ "name": "side", "value": "square.top + 1", "source": "assumed" }]),
    ));
    let TemplateErrorKind::Cycle(names) = e.kind else {
        panic!("{e:?}")
    };
    assert_eq!(names.first(), names.last());
    assert!(
        names.contains(&"square.top".to_owned()) && names.contains(&"side".to_owned()),
        "{names:?}"
    );
}

#[test]
fn other_mistakes_give_clear_errors() {
    // A choice used as a number.
    let e = load_error(small(
        json!([{ "name": "x", "value": "fit + 1", "source": "assumed" }]),
    ));
    assert_eq!(
        e.to_string(),
        "values.x.value: 'fit' is a choice, not a number: use it as \"by\" of a table"
    );
    // No source.
    let e = load_error(small(json!([{ "name": "x", "value": 1 }])));
    assert_eq!(e.at, "values.x.source");
    assert!(e.to_string().contains("no source"), "{e}");
    // A source that the file does not list.
    let e = load_error(small(
        json!([{ "name": "x", "value": 1, "source": "book" }]),
    ));
    assert!(
        e.to_string().contains("'book' is not a key of \"sources\""),
        "{e}"
    );
    // An unknown field.
    let e = load_error(small(
        json!([{ "name": "x", "value": 1, "source": "assumed", "colour": 2 }]),
    ));
    assert_eq!(e.at, "values.x.colour");
    // A table without a value for a choice.
    let e = load_error(small(
        json!([{ "name": "x", "value": { "by": "fit", "close": 1 }, "source": "assumed" }]),
    ));
    assert_eq!(
        e.to_string(),
        "values.x.value: the table has no value for 'loose'"
    );
    // A name defined two times.
    let e = load_error(small(
        json!([{ "name": "A", "value": 1, "source": "assumed" }]),
    ));
    assert!(e.to_string().contains("defined two times"), "{e}");
    // An outline drawn counterclockwise, and one with two points at the same place, are found
    // when the template drafts.
    let mut value = small(json!([]));
    value["pieces"][0]["outline"] = json!(["A", "D", "C", "B"]);
    let template = load(value).unwrap();
    let e = template
        .draft(&Measurements::DEFAULT, &BTreeMap::new())
        .unwrap_err();
    assert!(e.to_string().contains("counterclockwise"), "{e}");
    let mut value = small(json!([]));
    value["points"][1]["x"] = json!(0);
    let e = load(value)
        .unwrap()
        .draft(&Measurements::DEFAULT, &BTreeMap::new())
        .unwrap_err();
    assert!(e.to_string().contains("same place"), "{e}");
}

#[test]
fn a_formula_without_a_value_is_an_error_when_it_drafts() {
    let template = load(small(json!([
        { "name": "side", "value": "sqrt(20 - bust / 4)", "source": "assumed" }
    ])))
    .unwrap();
    let e = template
        .draft(&Measurements::DEFAULT, &BTreeMap::new())
        .unwrap_err();
    assert_eq!(e.at, "values.side.value");
    assert!(matches!(e.kind, TemplateErrorKind::Math(_)), "{e:?}");
}

#[test]
fn options_take_only_their_values() {
    let template = template("t-shirt").unwrap();
    let m = &Measurements::DEFAULT;
    let options = |list: &[(&str, OptionValue)]| -> BTreeMap<String, OptionValue> {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    };
    let e = template
        .draft(m, &options(&[("fit", OptionValue::Choice("baggy".into()))]))
        .unwrap_err();
    assert_eq!(e.at, "options.fit");
    assert_eq!(
        e.to_string(),
        "options.fit: 'baggy' is not a choice of 'fit' (fitted, regular, loose)"
    );
    let e = template
        .draft(m, &options(&[("length", OptionValue::Number(120.0))]))
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "options.length: 120 is not a number from 40 to 80 cm"
    );
    let e = template
        .draft(m, &options(&[("colour", OptionValue::Number(1.0))]))
        .unwrap_err();
    assert_eq!(e.at, "options.colour");
    // The range of an option can depend on a choice: a long sleeve is 40 cm or more.
    let drafted = template
        .draft(
            m,
            &options(&[("sleeve", OptionValue::Choice("long".into()))]),
        )
        .unwrap();
    let sleeve_length = drafted
        .options
        .iter()
        .find(|o| o.name == "sleeveLength")
        .unwrap();
    let ResolvedOptionKind::Number {
        value, min, max, ..
    } = sleeve_length.kind
    else {
        panic!()
    };
    assert_eq!((value, min, max), (59.1, 40.0, 70.0));
    assert!(!sleeve_length.set);
}

#[test]
fn every_built_in_template_and_chart_loads_and_names_its_texts() {
    let t = template("t-shirt").unwrap();
    let keys = t.text_keys();
    for key in [
        "template.t-shirt",
        "designOption.fit",
        "designChoice.fit.regular",
        "designOption.sleeveLength",
        "designPiece.front",
        "designPiece.sleeveRight",
        "measurement.backLength",
    ] {
        assert!(keys.contains(&key.to_owned()), "{key}");
    }
    assert_eq!(t.fabric_presets(), ["cotton-jersey"]);
    let chart = size_chart("vn-women").unwrap();
    assert_eq!(chart.sizes, ["S", "M", "L", "XL"]);
    let m = chart.measurements("M").unwrap();
    assert_eq!(
        (m.height, m.bust, m.waist, m.hip),
        (162.5, 88.0, 70.0, 94.0)
    );
    assert!(chart.measurements("XXL").is_none());
}

/// The arc length of segments `from..to` of a drafted piece (in outline order), mm.
fn span_length(piece: &DraftedPiece, from: usize, to: usize) -> f64 {
    let n = piece.points.len();
    span(from, to, n)
        .into_iter()
        .map(|i| {
            let (a, b) = (piece.points[i].1, piece.points[(i + 1) % n].1);
            match piece.curves[i] {
                None => a.distance(b),
                Some((c1, c2)) => cubic_length(a, c1, c2, b),
            }
        })
        .sum()
}

fn side_length(drafted: &Drafted, side: &DraftedSide) -> f64 {
    span_length(&drafted.pieces[side.piece], side.from, side.to)
}

/// The point where a side starts (mirrored across the fold for a mirrored side), mm.
fn side_start(drafted: &Drafted, side: &DraftedSide) -> Point {
    let piece = &drafted.pieces[side.piece];
    let index = if side.forward { side.from } else { side.to };
    let p = piece.points[index].1;
    if side.mirrored {
        let f = piece.fold.unwrap();
        let (a, b) = (
            piece.points[f].1,
            piece.points[(f + 1) % piece.points.len()].1,
        );
        // The fold is a vertical line here (the centre line).
        assert!((a.x - b.x).abs() < 1e-9);
        Point::new(2.0 * a.x - p.x, p.y)
    } else {
        p
    }
}

fn piece<'a>(drafted: &'a Drafted, key: &str) -> &'a DraftedPiece {
    drafted.pieces.iter().find(|p| p.key == key).unwrap()
}

fn seam<'a>(drafted: &'a Drafted, a: &str, b: &str) -> Vec<&'a DraftedSeam> {
    drafted
        .seams
        .iter()
        .filter(|s| drafted.pieces[s.a.piece].key == a && drafted.pieces[s.b.piece].key == b)
        .collect()
}

#[test]
fn the_t_shirt_at_s_m_l_xl_has_closed_outlines_and_seams_of_equal_lengths() {
    let template = template("t-shirt").unwrap();
    let chart = size_chart("vn-women").unwrap();
    println!("size fit     sleeve  cap − armhole (mm)");
    for size in &chart.sizes {
        let measurements = chart.measurements(size).unwrap();
        for fit in ["fitted", "regular", "loose"] {
            for sleeve in ["short", "long"] {
                let options = BTreeMap::from([
                    ("fit".to_owned(), OptionValue::Choice(fit.into())),
                    ("sleeve".to_owned(), OptionValue::Choice(sleeve.into())),
                ]);
                let drafted = template.draft(&measurements, &options).unwrap();
                let at = format!("{size} {fit} {sleeve}");
                let keys: Vec<&str> = drafted.pieces.iter().map(|p| p.key.as_str()).collect();
                assert_eq!(keys, ["back", "front", "sleeveLeft", "sleeveRight"], "{at}");
                // Closed outlines: points in order, none at the same place as the next, clockwise,
                // and a curve's handles near its segment; the pieces do not overlap on the pattern.
                let mut right = f64::NEG_INFINITY;
                for p in &drafted.pieces {
                    let n = p.points.len();
                    assert!(n >= 5 && p.curves.len() == n, "{at} {}", p.key);
                    let area: f64 = (0..n)
                        .map(|i| {
                            let (a, b) = (p.points[i].1, p.points[(i + 1) % n].1);
                            assert!(a.is_finite() && a.distance(b) > 1.0, "{at} {} {i}", p.key);
                            a.x * b.y - b.x * a.y
                        })
                        .sum();
                    assert!(area > 0.0, "{at} {}", p.key);
                    let xs = || p.points.iter().map(|(_, q)| q.x);
                    let (mut left, max) = (
                        xs().fold(f64::INFINITY, f64::min),
                        xs().fold(f64::NEG_INFINITY, f64::max),
                    );
                    if let Some(f) = p.fold {
                        // The fold is the centre line (x = its x): the mirrored half is on its left.
                        left = 2.0 * p.points[f].1.x - max;
                    }
                    assert!(left > right, "{at} {} overlaps the piece before it", p.key);
                    right = max;
                }
                // The shoulder, side and underarm seams: sides of equal length (within 1 mm),
                // sewn start to start at matching points.
                assert_eq!(drafted.seams.len(), 8, "{at}");
                for s in [
                    seam(&drafted, "front", "back"),
                    seam(&drafted, "sleeveLeft", "sleeveLeft"),
                    seam(&drafted, "sleeveRight", "sleeveRight"),
                ]
                .concat()
                {
                    let (a, b) = (side_length(&drafted, &s.a), side_length(&drafted, &s.b));
                    assert!((a - b).abs() < 1.0, "{at}: {a:.2} and {b:.2} mm");
                }
                for s in seam(&drafted, "front", "back") {
                    // Neck point to neck point, underarm to underarm: the same y.
                    let (a, b) = (side_start(&drafted, &s.a), side_start(&drafted, &s.b));
                    assert!((a.y - b.y).abs() < 1e-9, "{at}: {a:?} {b:?}");
                }
                // The sleeve cap is 0 to 15 mm longer than the armhole it is sewn into (ease).
                for sleeve_key in ["sleeveLeft", "sleeveRight"] {
                    let cap: f64 = drafted
                        .seams
                        .iter()
                        .filter(|s| {
                            drafted.pieces[s.a.piece].key == sleeve_key
                                && drafted.pieces[s.b.piece].key != sleeve_key
                        })
                        .map(|s| side_length(&drafted, &s.a))
                        .sum();
                    let armhole: f64 = drafted
                        .seams
                        .iter()
                        .filter(|s| {
                            drafted.pieces[s.a.piece].key == sleeve_key
                                && drafted.pieces[s.b.piece].key != sleeve_key
                        })
                        .map(|s| side_length(&drafted, &s.b))
                        .sum();
                    let ease = cap - armhole;
                    assert!(
                        (0.0..=15.0).contains(&ease),
                        "{at} {sleeve_key}: ease {ease:.2} mm"
                    );
                    if sleeve_key == "sleeveLeft" {
                        println!("{size:<4} {fit:<8} {sleeve:<7} {ease:.1}");
                    }
                }
                // The two sleeves are mirror images: the same lengths.
                let (l, r) = (
                    piece(&drafted, "sleeveLeft"),
                    piece(&drafted, "sleeveRight"),
                );
                let full = |p: &DraftedPiece| -> f64 {
                    let n = p.points.len();
                    span_length(p, 0, n - 1) + span_length(p, n - 1, 0)
                };
                assert!((full(l) - full(r)).abs() < 1e-6, "{at}");
            }
        }
    }
}

#[test]
fn a_mirrored_copy_is_clockwise_and_keeps_its_point_names() {
    let template = template("t-shirt").unwrap();
    let drafted = template
        .draft(&Measurements::DEFAULT, &BTreeMap::new())
        .unwrap();
    let (l, r) = (
        piece(&drafted, "sleeveLeft"),
        piece(&drafted, "sleeveRight"),
    );
    let names = |p: &DraftedPiece| p.points.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    assert_eq!(names(l), ["T", "Er", "Wr", "Wl", "El"]);
    assert_eq!(names(r), ["T", "El", "Wl", "Wr", "Er"]);
    assert!(r.mirror && !l.mirror);
    // The right sleeve's back cap is on its left (the pattern's −x), sewn to the back's drawn
    // half; the left sleeve's to the back's mirrored half.
    let cap_back = |key: &str| {
        drafted
            .seams
            .iter()
            .find(|s| {
                drafted.pieces[s.a.piece].key == key && drafted.pieces[s.b.piece].key == "back"
            })
            .unwrap()
    };
    assert!(cap_back("sleeveLeft").b.mirrored && !cap_back("sleeveRight").b.mirrored);
    let s = cap_back("sleeveRight");
    let start = r.points[if s.a.forward { s.a.from } else { s.a.to }]
        .0
        .clone();
    assert_eq!(start, "T");
    // The defaults: regular fit, short sleeve, length = back length + 23.
    let length = drafted.options.iter().find(|o| o.name == "length").unwrap();
    assert!(
        matches!(length.kind, ResolvedOptionKind::Number { value, .. } if value == 44.5 + 23.0)
    );
    // The steps for the formula view: each value with its formula and source.
    let step = drafted
        .steps
        .iter()
        .find(|s| s.name == "chestWidth")
        .unwrap();
    assert_eq!(step.formulas, ["bust / 4 + chestEase"]);
    assert_eq!(step.value, StepValue::Number(24.0));
    let ease = drafted
        .steps
        .iter()
        .find(|s| s.name == "chestEase")
        .unwrap();
    assert!(matches!(&ease.source, Some(SourceRef::Source { key, .. }) if key == "thietkerap"));
}
