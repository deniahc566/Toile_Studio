//! The template format's errors, and the T-shirt at the four sizes of the Vietnamese women's
//! chart (v2 ticket 01).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use toile_avatar::{Measurement, Measurements};

use super::*;
use crate::geometry::{Point, cubic_length};
use crate::trim::{ButtonRow, TrimSpec};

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
    // A detail's option has its own range: a long sleeve is 40 cm or more.
    let merged = template
        .with_details(&[detail("sleeve-long").unwrap()])
        .unwrap();
    let drafted = merged.draft(m, &BTreeMap::new()).unwrap();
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
    let e = merged
        .draft(m, &options(&[("sleeveLength", OptionValue::Number(20.0))]))
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "options.sleeveLength: 20 is not a number from 40 to 70 cm"
    );
}

#[test]
fn every_built_in_template_and_chart_loads_and_names_its_texts() {
    let t = template("t-shirt").unwrap();
    let keys = t.text_keys();
    for key in [
        "template.t-shirt",
        "designOption.fit",
        "designChoice.fit.regular",
        "designPiece.front",
        "measurement.backLength",
    ] {
        assert!(keys.contains(&key.to_owned()), "{key}");
    }
    let detail_keys: Vec<String> = details().iter().flat_map(Detail::text_keys).collect();
    for key in [
        "detail.sleeve-long",
        "designOption.sleeveLength",
        "designPiece.sleeveRight",
        "designPiece.neckbandFront",
        "designPiece.facingBack",
        "designOption.neckDepth",
        "measurement.armLength",
    ] {
        assert!(detail_keys.contains(&key.to_owned()), "{key}");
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

/// The T-shirt with these details (by id) and the options, drafted.
fn shirt(
    ids: &[&str],
    measurements: &Measurements,
    options: &BTreeMap<String, OptionValue>,
) -> Drafted {
    let list: Vec<&Detail> = ids.iter().map(|id| detail(id).unwrap()).collect();
    template("t-shirt")
        .unwrap()
        .with_details(&list)
        .unwrap()
        .draft(measurements, options)
        .unwrap_or_else(|e| panic!("{ids:?}: {e}"))
}

#[test]
fn the_t_shirt_at_s_m_l_xl_has_closed_outlines_and_seams_of_equal_lengths() {
    let charts = ["vn-women", "vn-men"].map(|id| size_chart(id).unwrap());
    let necklines = [
        "neckline-round",
        "neckline-v",
        "neckline-boat",
        "neckline-square",
    ];
    let sleeves = [
        "sleeve-cap",
        "sleeve-short",
        "sleeve-three-quarter",
        "sleeve-long",
        "sleeve-puff",
    ];
    println!("size fit     detail                ease of the sleeve cap seams (mm)");
    let sizes = charts
        .iter()
        .flat_map(|chart| chart.sizes.iter().map(move |size| (chart, size)));
    for (chart, size) in sizes {
        let measurements = chart.measurements(size).unwrap();
        for fit in ["fitted", "regular", "loose"] {
            for sleeve in sleeves {
                // Every neckline with this sleeve; the sleeveless shirt and the bare template too.
                for neckline in necklines {
                    let options =
                        BTreeMap::from([("fit".to_owned(), OptionValue::Choice(fit.into()))]);
                    let drafted = shirt(&[neckline, sleeve], &measurements, &options);
                    let at = format!("{} {size} {fit} {neckline} {sleeve}", chart.id);
                    check_garment(&drafted, &at);
                    if neckline == "neckline-round" {
                        let caps: Vec<f64> = drafted
                            .seams
                            .iter()
                            .filter(|s| {
                                s.ease.is_some()
                                    && drafted.pieces[s.a.piece].key.starts_with("sleeve")
                            })
                            .map(|s| side_length(&drafted, &s.a) - side_length(&drafted, &s.b))
                            .collect();
                        println!(
                            "{size:<4} {fit:<8} {sleeve:<21} {:.1} {:.1}",
                            caps[0], caps[1]
                        );
                    }
                }
            }
        }
    }
}

/// Closed outlines and sound seams of a drafted T-shirt: the outlines are clockwise, the pieces
/// do not overlap on the pattern, a seam without planned ease has two sides of equal length
/// (within 1 mm), and the length difference of a seam with planned ease is in its range.
fn check_garment(drafted: &Drafted, at: &str) {
    let mut right = f64::NEG_INFINITY;
    for p in &drafted.pieces {
        let n = p.points.len();
        assert!(n >= 4 && p.curves.len() == n, "{at} {}", p.key);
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
    for s in &drafted.seams {
        let (a, b) = (side_length(drafted, &s.a), side_length(drafted, &s.b));
        let names = format!(
            "{at}: {} and {}",
            drafted.pieces[s.a.piece].key, drafted.pieces[s.b.piece].key
        );
        match s.ease {
            None => assert!((a - b).abs() < 1.0, "{names}: {a:.2} and {b:.2} mm"),
            Some((min, max)) => assert!(
                (min - 1e-6..=max + 1e-6).contains(&(a - b)),
                "{names}: {:.2} mm is not in {min:.2} to {max:.2}",
                a - b
            ),
        }
    }
    for s in drafted.seams.iter().filter(|s| {
        drafted.pieces[s.a.piece].key == "front" && drafted.pieces[s.b.piece].key == "back"
    }) {
        // Neck point to neck point, underarm to underarm: the same y.
        let (a, b) = (side_start(drafted, &s.a), side_start(drafted, &s.b));
        assert!((a.y - b.y).abs() < 1e-9, "{at}: {a:?} {b:?}");
    }
    // The two sleeves are mirror images: the same lengths.
    if let (Some(l), Some(r)) = (
        drafted.pieces.iter().find(|p| p.key == "sleeveLeft"),
        drafted.pieces.iter().find(|p| p.key == "sleeveRight"),
    ) {
        let full = |p: &DraftedPiece| -> f64 {
            let n = p.points.len();
            span_length(p, 0, n - 1) + span_length(p, n - 1, 0)
        };
        assert!((full(l) - full(r)).abs() < 1e-6, "{at}");
    }
}

#[test]
fn a_mirrored_copy_is_clockwise_and_keeps_its_point_names() {
    let drafted = shirt(
        &["neckline-round", "sleeve-short"],
        &Measurements::DEFAULT,
        &BTreeMap::new(),
    );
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
    // The defaults: regular fit, length = back length + 23.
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

#[test]
fn a_puff_sleeve_is_eased_within_its_range_at_each_option_value() {
    let chart = size_chart("vn-women").unwrap();
    for size in &chart.sizes {
        let measurements = chart.measurements(size).unwrap();
        for ease in [2.0, 3.0, 5.0, 8.0] {
            let options = BTreeMap::from([("puffEase".to_owned(), OptionValue::Number(ease))]);
            let drafted = shirt(&["neckline-round", "sleeve-puff"], &measurements, &options);
            check_garment(&drafted, &format!("{size} puffEase {ease}"));
        }
    }
}

#[test]
fn the_neckbands_are_shorter_than_the_necklines_and_the_facings_are_as_long() {
    let drafted = shirt(
        &["neckline-round", "sleeve-short"],
        &Measurements::DEFAULT,
        &BTreeMap::new(),
    );
    let keys: Vec<&str> = drafted.pieces.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "back",
            "front",
            "neckbandFront",
            "neckbandBack",
            "sleeveLeft",
            "sleeveRight"
        ]
    );
    // 85 % of the neckline: 15 % stretched on.
    for s in drafted
        .seams
        .iter()
        .filter(|s| s.ease.is_some() && drafted.pieces[s.a.piece].key.starts_with("neckband"))
    {
        let (band, neck) = (side_length(&drafted, &s.a), side_length(&drafted, &s.b));
        assert!((band / neck - 0.85).abs() < 1e-6, "{band} {neck}");
        let (min, max) = s.ease.unwrap();
        assert!(min < band - neck && band - neck < max);
    }
    let drafted = shirt(
        &["neckline-boat", "sleeve-sleeveless"],
        &Measurements::DEFAULT,
        &BTreeMap::new(),
    );
    let keys: Vec<&str> = drafted.pieces.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["back", "front", "facingFront", "facingBack"]);
    assert!(drafted.seams.iter().all(|s| s.ease.is_none()));
    assert_eq!(
        drafted.seams.len(),
        5,
        "shoulder, side, two necklines, the facings' shoulder"
    );
}

#[test]
fn a_neckline_changes_the_front_and_the_back_pieces() {
    let m = Measurements::DEFAULT;
    let depth = |neckline: &str| -> f64 {
        let drafted = shirt(&[neckline, "sleeve-short"], &m, &BTreeMap::new());
        let front = piece(&drafted, "front");
        let cf = front.points.iter().find(|(n, _)| n == "Cf").unwrap().1;
        let n = front.points.iter().find(|(n, _)| n == "N").unwrap().1;
        cf.y - n.y
    };
    let (round, v, boat, square) = (
        depth("neckline-round"),
        depth("neckline-v"),
        depth("neckline-boat"),
        depth("neckline-square"),
    );
    assert!(v > round && round > boat, "{v} {round} {boat}");
    assert!((square - 90.0).abs() < 1e-6, "{square}");
    // The square neck has a corner point; the V is a straight line (no curve on its start).
    let drafted = shirt(&["neckline-square"], &m, &BTreeMap::new());
    let front = piece(&drafted, "front");
    assert!(front.points.iter().any(|(n, _)| n == "Qf"));
    let drafted = shirt(&["neckline-v"], &m, &BTreeMap::new());
    let front = piece(&drafted, "front");
    let cf = front.points.iter().position(|(n, _)| n == "Cf").unwrap();
    assert!(front.curves[cf].is_none());
    let back = piece(&drafted, "back");
    let cb = back.points.iter().position(|(n, _)| n == "Cb").unwrap();
    assert!(
        back.curves[cb].is_some(),
        "the back neck of a V neck is still round"
    );
}

#[test]
fn every_built_in_detail_fits_the_t_shirt_and_only_where_it_attaches() {
    let t = template("t-shirt").unwrap();
    let fitting = offered(t);
    assert_eq!(fitting["neckline"].len(), 7);
    assert_eq!(fitting["armhole"].len(), 9);
    // All but the shirt collar, which needs a button front (v2 ticket 07).
    assert!(!t.offers(detail("collar-shirt").unwrap()));
    // And without the details of v2 ticket 18 that are for other templates (`EXTRAS`).
    let elsewhere = |id: &str| {
        EXTRAS
            .iter()
            .any(|(extra, fitting)| *extra == id && !fitting.contains(&"t-shirt"))
    };
    for d in details()
        .iter()
        .filter(|d| !["collar-shirt", "collar-camp"].contains(&d.id.as_str()) && !elsewhere(&d.id))
    {
        assert!(t.offers(d), "{}", d.id);
        // Starts and defaults of every option are in their ranges (they draft).
        shirt(&[d.id.as_str()], &Measurements::DEFAULT, &BTreeMap::new());
    }
    // The template's starts are details that exist and fit.
    for attach in &t.attach {
        match attach.start.as_deref() {
            Some(start) => assert_eq!(detail(start).unwrap().attach, attach.kind),
            // A pocket is optional: a new design has none (v2 ticket 18).
            None => assert_eq!(attach.kind, "chestPocket"),
        }
    }
    // A template without the attach point, or without the edges a sleeve needs, is not offered.
    let bare = load(small(json!([]))).unwrap();
    assert!(bare.attach.is_empty());
    assert!(details().iter().all(|d| !bare.offers(d)));
    assert!(offered(&bare).values().all(Vec::is_empty));
    // A template with an armhole attach point but not the armhole edges the sleeves are
    // drafted from: no sleeve fits, and the sleeveless detail (it only sets values the template
    // does not have) does not either.
    let mut value = small(json!([]));
    value["attach"] = json!([{ "kind": "armhole", "edges": ["square.top"] }]);
    let armhole_only = load(value).unwrap();
    assert!(details().iter().all(|d| !armhole_only.offers(d)));
}

#[test]
fn a_detail_that_does_not_fit_gets_a_clear_error() {
    let t = template("t-shirt").unwrap();
    let detail_json = |extra: Value| -> Detail {
        let mut value = json!({
            "format": "toile-detail", "formatVersion": 1, "id": "test-detail", "version": 1,
            "attach": "neckline"
        });
        for (k, v) in extra.as_object().unwrap() {
            value[k] = v.clone();
        }
        Detail::from_json(&value).unwrap()
    };
    let merge_error = |extra: Value| {
        t.with_details(&[&detail_json(extra)])
            .unwrap_err()
            .to_string()
    };
    // A value that the attach point does not let a detail set.
    let e = merge_error(
        json!({ "set": [{ "name": "chestWidth", "value": "1", "source": "assumed" }] }),
    );
    assert!(e.contains("cannot set 'chestWidth'"), "{e}");
    // A name the template does not have.
    let e = merge_error(
        json!({ "set": [{ "name": "frontNeckDepth", "value": "depth + 1", "source": "assumed" }] }),
    );
    assert!(e.contains("unknown name 'depth'"), "{e}");
    // A name the template has already.
    let e = merge_error(
        json!({ "values": [{ "name": "chestWidth", "value": 1, "source": "assumed" }] }),
    );
    assert!(e.contains("defined two times"), "{e}");
    // A formula without a source.
    let e = merge_error(json!({ "values": [{ "name": "bandX", "value": 1 }] }));
    assert!(e.contains("no source"), "{e}");
    // A cycle between the detail's values and the template's.
    let e = merge_error(json!({
        "set": [{ "name": "frontNeckDepth", "value": "loopA", "source": "assumed" }],
        "values": [{ "name": "loopA", "value": "frontNeckDepth + 1", "source": "assumed" }]
    }));
    assert!(e.contains("a cycle"), "{e}");
    // A splice of a piece or an edge that is not there.
    let e = merge_error(json!({ "splice": [{ "piece": "coat", "edge": "neckline" }] }));
    assert!(e.contains("'coat' is not a piece"), "{e}");
    let e = merge_error(json!({ "splice": [{ "piece": "front", "edge": "collar" }] }));
    assert!(e.contains("'collar' is not an edge"), "{e}");
    // A detail for an attach point the template does not have.
    let mut other = detail_json(json!({}));
    other.attach = "waist".into();
    let e = t.with_details(&[&other]).unwrap_err().to_string();
    assert!(e.contains("no attach point 'waist'"), "{e}");
    // Two details on one attach point.
    let (a, b) = (
        detail("neckline-v").unwrap(),
        detail("neckline-round").unwrap(),
    );
    let e = t.with_details(&[a, b]).unwrap_err().to_string();
    assert!(e.contains("same attach point"), "{e}");
    // The form of the file.
    let parse = |value: Value| Detail::from_json(&value).unwrap_err().to_string();
    assert!(parse(json!({ "format": "toile-template" })).contains("not \"toile-detail\""));
    let e = parse(
        json!({ "format": "toile-detail", "formatVersion": 1, "id": "x", "version": 1, "attach": "collar" }),
    );
    assert!(e.contains("not an attach kind"), "{e}");
    let e = parse(
        json!({ "format": "toile-detail", "formatVersion": 1, "id": "x", "version": 1, "attach": "neckline", "color": 1 }),
    );
    assert!(e.contains("unknown field"), "{e}");
}

#[test]
fn the_attach_points_of_a_template_are_checked() {
    let mut value: Value =
        serde_json::from_str(include_str!("../../templates/t-shirt.json")).unwrap();
    value["attach"][0]["kind"] = json!("collar");
    assert!(
        load(value.clone())
            .unwrap_err()
            .to_string()
            .contains("not an attach kind")
    );
    value["attach"][0]["kind"] = json!("neckline");
    value["attach"][0]["set"] = json!(["noSuchValue"]);
    assert!(
        load(value.clone())
            .unwrap_err()
            .to_string()
            .contains("not a value")
    );
    value["attach"][0]["set"] = json!(["neckWidth"]);
    value["attach"][0]["edges"] = json!(["front.collar"]);
    assert!(
        load(value.clone())
            .unwrap_err()
            .to_string()
            .contains("not an edge")
    );
    value["attach"][0]["edges"] = json!(["front.neckline"]);
    value["attach"][1]["kind"] = json!("neckline");
    assert!(
        load(value)
            .unwrap_err()
            .to_string()
            .contains("two attach points")
    );
}

#[test]
fn a_seam_ease_and_a_piece_shift_can_be_formulas() {
    let mut value = small(json!([]));
    value["pieces"][0]["placement"] = json!({ "point": "torso-front", "shift": [0, "side / 2"] });
    value["pieces"][0]["edgeAllowances"] = json!({ "top": "side / 10" });
    let t = load(value).unwrap();
    let drafted = t.draft(&Measurements::DEFAULT, &BTreeMap::new()).unwrap();
    let side = Measurements::DEFAULT.bust / 4.0;
    let p = &drafted.pieces[0];
    assert!((p.placement.as_ref().unwrap().shift.y - side * 5.0).abs() < 1e-9);
    assert!(
        p.segment_allowances
            .iter()
            .all(|(_, w)| (w - side).abs() < 1e-9)
    );
    let mut value = small(json!([]));
    value["pieces"][0]["edgeAllowances"] = json!({ "top": "side" });
    let e = load(value)
        .unwrap()
        .draft(&Measurements::DEFAULT, &BTreeMap::new())
        .unwrap_err();
    assert!(e.to_string().contains("from 0 to 10 cm"), "{e}");
}

// ---- v2 ticket 06: the A-line skirt and the shift dress ----

/// The sewn length of one side of a seam, mm: the legs of a dart on the edge are not part of it.
fn sewn_length(drafted: &Drafted, side: &DraftedSide) -> f64 {
    let piece = &drafted.pieces[side.piece];
    if let Some(line) = side.line {
        return piece.lines[line]
            .windows(2)
            .map(|w| w[0].distance(w[1]))
            .sum();
    }
    let n = piece.points.len();
    span(side.from, side.to, n)
        .into_iter()
        .filter(|i| !piece.darts.iter().any(|[s, a, _]| i == s || i == a))
        // The two layers under each knife pleat (v2 ticket 18): `Q F M P` sews `F M P` under the
        // rest, the reverse `P M F Q` sews `P M F`; a box pleat is two knife pleats.
        .filter(|i| {
            !piece.pleats.iter().any(|pleat| {
                let under = |p: &[usize], forward: bool| {
                    if forward {
                        [p[1], p[2]].contains(i)
                    } else {
                        [p[0], p[1]].contains(i)
                    }
                };
                match pleat.points.len() {
                    4 => under(&pleat.points, !pleat.reverse),
                    _ => {
                        under(&pleat.points[..4], pleat.reverse)
                            || under(&pleat.points[3..], !pleat.reverse)
                    }
                }
            })
        })
        .map(|i| {
            let (a, b) = (piece.points[i].1, piece.points[(i + 1) % n].1);
            match piece.curves[i] {
                None => a.distance(b),
                Some((c1, c2)) => cubic_length(a, c1, c2, b),
            }
        })
        .sum()
}

/// The outline as a polygon (each curve in 24 steps).
fn polygon(piece: &DraftedPiece) -> Vec<Point> {
    let n = piece.points.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (piece.points[i].1, piece.points[(i + 1) % n].1);
        match piece.curves[i] {
            None => out.push(a),
            Some((c1, c2)) => {
                for k in 0..24 {
                    let t = f64::from(k) / 24.0;
                    let u = 1.0 - t;
                    let at = |p: fn(Point) -> f64| {
                        u * u * u * p(a)
                            + 3.0 * u * u * t * p(c1)
                            + 3.0 * u * t * t * p(c2)
                            + t * t * t * p(b)
                    };
                    out.push(Point::new(at(|p| p.x), at(|p| p.y)));
                }
            }
        }
    }
    out
}

/// True if no two sides of the closed polygon cross or touch, except neighbours at their joint.
fn is_simple(points: &[Point]) -> bool {
    let n = points.len();
    let cross =
        |o: Point, a: Point, b: Point| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (c, d) = (points[j], points[(j + 1) % n]);
            let (d1, d2) = (cross(a, b, c), cross(a, b, d));
            let (d3, d4) = (cross(c, d, a), cross(c, d, b));
            if d1 * d2 <= 0.0
                && d3 * d4 <= 0.0
                && a.x.min(b.x) <= c.x.max(d.x)
                && c.x.min(d.x) <= a.x.max(b.x)
                && a.y.min(b.y) <= c.y.max(d.y)
                && c.y.min(d.y) <= a.y.max(b.y)
            {
                return false;
            }
        }
    }
    true
}

/// A drafted garment with darts: every outline closed, clockwise and simple (and on one side of
/// its fold); every dart with legs of one length; every seam without planned ease with two sides
/// of one sewn length (within 1 mm), and every planned ease in its range.
fn check_dress(drafted: &Drafted, at: &str) {
    for p in &drafted.pieces {
        let outline = polygon(p);
        let n = outline.len();
        let area: f64 = (0..n)
            .map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                assert!(a.is_finite(), "{at} {}", p.key);
                a.x * b.y - b.x * a.y
            })
            .sum();
        assert!(area > 0.0, "{at} {}: not clockwise", p.key);
        assert!(is_simple(&outline), "{at} {}: it crosses itself", p.key);
        if let Some(f) = p.fold {
            let x = p.points[f].1.x;
            assert!(
                outline.iter().all(|q| q.x >= x - 1e-6),
                "{at} {}: it crosses its fold",
                p.key
            );
        }
        for &[s, a, e] in &p.darts {
            let (s, a, e) = (p.points[s].1, p.points[a].1, p.points[e].1);
            assert!(
                (s.distance(a) - e.distance(a)).abs() < 0.1,
                "{at} {}: the dart's legs are {:.2} and {:.2} mm",
                p.key,
                s.distance(a),
                e.distance(a)
            );
            assert!(
                s.distance(e) > 5.0 && s.distance(a) > 30.0,
                "{at} {}",
                p.key
            );
        }
    }
    for s in &drafted.seams {
        let (a, b) = (sewn_length(drafted, &s.a), sewn_length(drafted, &s.b));
        let names = format!(
            "{at}: {} and {}",
            drafted.pieces[s.a.piece].key, drafted.pieces[s.b.piece].key
        );
        match s.ease {
            None => assert!((a - b).abs() < 1.0, "{names}: {a:.2} and {b:.2} mm"),
            Some((min, max)) => assert!(
                (min - 1e-6..=max + 1e-6).contains(&(a - b)),
                "{names}: {:.2} mm is not in {min:.2} to {max:.2}",
                a - b
            ),
        }
    }
}

/// The measurements at every end of the plausible ranges of `names`: the main measurements at the
/// ends of their ranges, the details at the ends of their bands for them.
fn ends(names: &[Measurement]) -> Vec<Measurements> {
    ends_of(Measurements::DEFAULT, names)
}

/// The same for a base body (its kind chooses the bands of the details).
fn ends_of(base: Measurements, names: &[Measurement]) -> Vec<Measurements> {
    let mains: Vec<Measurement> = Measurement::MAIN.to_vec();
    let details: Vec<Measurement> = names.iter().copied().filter(|m| !m.is_main()).collect();
    let mut out = Vec::new();
    for bits in 0..1u32 << (mains.len() + details.len()) {
        let mut measurements = base;
        for (i, m) in mains.iter().enumerate() {
            measurements.set_value(*m, m.range()[(bits >> i & 1) as usize]);
        }
        for (i, m) in details.iter().enumerate() {
            let band = m.band(measurements.kind);
            let value = if bits >> (mains.len() + i) & 1 == 0 {
                band.low(&measurements)
            } else {
                band.high(&measurements)
            };
            let [min, max] = m.range();
            measurements.set_value(*m, value.clamp(min, max));
        }
        out.push(measurements);
    }
    out
}

/// The sizes of the women's chart and the ends of the plausible measurements, with a name each.
fn bodies(template: &Template, extra: &[Measurement]) -> Vec<(String, Measurements)> {
    let chart = size_chart("vn-women").unwrap();
    let mut names = template.measurements.clone();
    names.extend_from_slice(extra);
    chart
        .sizes
        .iter()
        .map(|size| (size.clone(), chart.measurements(size).unwrap()))
        .chain(
            ends(&names)
                .into_iter()
                .enumerate()
                .map(|(i, m)| (format!("end {i}: {m:?}"), m)),
        )
        .collect()
}

fn choice(name: &str, value: &str) -> (String, OptionValue) {
    (name.to_owned(), OptionValue::Choice(value.to_owned()))
}

/// The options at their defaults, and each number option at the two ends of its range.
fn lengths(template: &Template, measurements: &Measurements) -> Vec<BTreeMap<String, OptionValue>> {
    let drafted = template.draft(measurements, &BTreeMap::new()).unwrap();
    let mut out = vec![BTreeMap::new()];
    for option in drafted.options {
        if let ResolvedOptionKind::Number { min, max, .. } = option.kind {
            for value in [min, max] {
                out.push(BTreeMap::from([(
                    option.name.clone(),
                    OptionValue::Number(value),
                )]));
            }
        }
    }
    out
}

#[test]
fn the_skirt_at_s_to_xl_and_at_the_ends_of_the_measurements_has_sound_pieces() {
    let skirt = template("a-line-skirt").unwrap();
    for (name, measurements) in bodies(skirt, &[]) {
        for finish in ["zip", "elastic"] {
            for mut options in lengths(skirt, &measurements) {
                options.extend([choice("waistFinish", finish)]);
                let drafted = skirt
                    .draft(&measurements, &options)
                    .unwrap_or_else(|e| panic!("{name} {finish}: {e}"));
                check_dress(&drafted, &format!("{name} {options:?}"));
                let keys: Vec<&str> = drafted.pieces.iter().map(|p| p.key.as_str()).collect();
                let darts: usize = drafted.pieces.iter().map(|p| p.darts.len()).sum();
                if finish == "zip" {
                    assert_eq!(
                        keys,
                        [
                            "skirtFront",
                            "skirtBackRight",
                            "skirtBackLeft",
                            "waistbandFront",
                            "waistbandBackRight",
                            "waistbandBackLeft"
                        ]
                    );
                    assert_eq!((darts, drafted.seams.len()), (3, 10), "{name}");
                } else {
                    assert_eq!(
                        keys,
                        [
                            "skirtFrontElastic",
                            "skirtBackElastic",
                            "elasticFront",
                            "elasticBack"
                        ]
                    );
                    assert_eq!((darts, drafted.seams.len()), (0, 8), "{name}");
                }
            }
        }
    }
}

#[test]
fn a_dart_and_a_condition_of_a_template_are_checked() {
    let with = |field: &str, value: Value| {
        let mut file = small(json!([]));
        file["pieces"][0][field] = value;
        file
    };
    // The points follow each other: A, B, C are a dart's (start, apex, end), but D, B, C are not.
    let error = load_error(with("darts", json!([["D", "B", "C"]])));
    assert!(error.to_string().contains("follow each other"), "{error}");
    let error = load_error(with("darts", json!([["A", "B"]])));
    assert!(error.to_string().contains("three point names"), "{error}");
    let error = load_error(with("when", json!({ "fit": "wide" })));
    assert!(
        error.to_string().contains("'wide' is not a choice"),
        "{error}"
    );
    let error = load_error(with("when", json!({ "side": "close" })));
    assert!(
        error.to_string().contains("choice option 'side'"),
        "{error}"
    );
    // A point off the straight line of its edge is an error when it drafts.
    let mut file = small(json!([]));
    file["points"] = json!([
        { "name": "A", "x": 0, "y": 0, "source": "assumed" },
        { "name": "S", "x": "side / 3", "y": 1, "source": "assumed" },
        { "name": "P", "x": "side / 2", "y": "side / 2", "source": "assumed" },
        { "name": "E", "x": "2 * side / 3", "y": 0, "source": "assumed" },
        { "name": "B", "x": "side", "y": 0, "source": "assumed" },
        { "name": "C", "x": "side", "y": "side", "source": "assumed" }
    ]);
    file["pieces"][0]["outline"] = json!(["A", "S", "P", "E", "B", "C"]);
    file["pieces"][0]["edges"] = json!({ "top": ["A", "B"] });
    file["pieces"][0]["darts"] = json!([["S", "P", "E"]]);
    let loaded = load(file).unwrap();
    let error = loaded
        .draft(&Measurements::DEFAULT, &BTreeMap::new())
        .unwrap_err();
    assert!(
        error.to_string().contains("not on a straight edge"),
        "{error}"
    );
}

#[test]
fn an_edge_length_is_without_the_legs_of_a_dart() {
    let skirt = template("a-line-skirt").unwrap();
    let drafted = skirt
        .draft(&Measurements::DEFAULT, &BTreeMap::new())
        .unwrap();
    let step = |name: &str| match drafted.steps.iter().find(|s| s.name == name).unwrap().value {
        StepValue::Number(n) => n,
        _ => unreachable!(),
    };
    // The waist line is as long as a quarter of the waist with its dart closed (the centre is
    // 0.7 cm lower, so the line is a little longer), and the waistband is as long.
    let quarter = Measurements::DEFAULT.waist / 4.0;
    assert!((step("skirtFront.waist") - quarter).abs() < 0.05);
}

#[test]
fn the_shift_dress_at_s_to_xl_and_at_the_ends_of_the_measurements_has_sound_pieces() {
    let dress = template("shift-dress").unwrap();
    for (name, measurements) in bodies(dress, &[]) {
        for fit in ["fitted", "regular", "loose"] {
            for mut options in lengths(dress, &measurements) {
                options.extend([choice("fit", fit)]);
                let drafted = dress
                    .draft(&measurements, &options)
                    .unwrap_or_else(|e| panic!("{name} {fit}: {e}"));
                check_dress(&drafted, &format!("{name} {options:?}"));
                let keys: Vec<&str> = drafted.pieces.iter().map(|p| p.key.as_str()).collect();
                assert_eq!(keys, ["back", "front", "skirtBack", "skirtFront"]);
                let darts: Vec<usize> = drafted.pieces.iter().map(|p| p.darts.len()).collect();
                // The front has a bust dart and a waist dart; the back and the skirt a waist dart.
                assert_eq!(darts, [1, 2, 1, 1]);
                assert_eq!(drafted.seams.len(), 5);
            }
        }
    }
}

#[test]
fn the_shift_dress_takes_every_neckline_and_sleeve_at_s_to_xl_and_at_the_ends() {
    let dress = template("shift-dress").unwrap();
    // Every detail that fits, also one that is not in the list yet.
    let ids = |kind: &str| -> Vec<&Detail> {
        let fits = |d: &&Detail| d.attach == kind && dress.offers(d);
        details().iter().filter(fits).collect()
    };
    let (necklines, sleeves) = (ids("neckline"), ids("armhole"));
    assert_eq!((necklines.len(), sleeves.len()), (7, 9));
    for neckline in &necklines {
        for sleeve in &sleeves {
            let merged = dress.with_details(&[neckline, sleeve]).unwrap();
            let names = [Measurement::ArmLength];
            for (name, measurements) in bodies(&merged, &names) {
                let drafted = merged
                    .draft(&measurements, &BTreeMap::new())
                    .unwrap_or_else(|e| panic!("{} {} {name}: {e}", neckline.id, sleeve.id));
                check_dress(&drafted, &format!("{} {} {name}", neckline.id, sleeve.id));
            }
        }
    }
}

// ---- v2 ticket 07: the shirt ----

/// S to XL of both charts, and the ends of the measurements for a woman and a man.
fn both_bodies(template: &Template) -> Vec<(String, Measurements)> {
    let mut out = Vec::new();
    for id in ["vn-women", "vn-men"] {
        let chart = size_chart(id).unwrap();
        for size in &chart.sizes {
            out.push((format!("{id} {size}"), chart.measurements(size).unwrap()));
        }
        let base = chart.measurements("M").unwrap();
        for (i, m) in ends_of(base, &template.measurements)
            .into_iter()
            .enumerate()
        {
            out.push((format!("{id} end {i}: {m:?}"), m));
        }
    }
    out
}

fn points_of<'a>(drafted: &'a Drafted, key: &str) -> &'a DraftedPiece {
    drafted
        .pieces
        .iter()
        .find(|p| p.key == key)
        .unwrap_or_else(|| panic!("no piece {key}"))
}

#[test]
fn the_shirt_drafts_with_every_sleeve_at_s_to_xl_and_at_the_ends() {
    let shirt = template("shirt").unwrap();
    let sleeves = offered(shirt)["armhole"].clone();
    assert!(sleeves.contains(&"sleeve-cuff"), "{sleeves:?}");
    // No neckline detail of a closed front goes on the open front.
    for id in [
        "neckline-round",
        "neckline-v",
        "neckline-boat",
        "neckline-square",
    ] {
        assert!(!shirt.offers(detail(id).unwrap()), "{id}");
    }
    for sleeve in sleeves.iter().map(Some).chain([None]) {
        let merged = match sleeve {
            Some(id) => shirt.with_details(&[detail(id).unwrap()]).unwrap(),
            None => shirt.clone(),
        };
        for (name, measurements) in both_bodies(&merged) {
            for yoke in ["yoke", "none"] {
                let at = format!("{sleeve:?} {yoke} {name}");
                let drafted = merged
                    .draft(&measurements, &BTreeMap::from([choice("yoke", yoke)]))
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
                check_dress(&drafted, &at);
            }
        }
    }
}

#[test]
fn the_shirt_takes_the_ends_of_its_options() {
    let shirt = template("shirt").unwrap();
    let merged = shirt
        .with_details(&[detail("sleeve-cuff").unwrap()])
        .unwrap();
    for (name, measurements) in both_bodies(&merged) {
        for mut options in lengths(&merged, &measurements) {
            for fit in ["fitted", "regular", "loose"] {
                let (k, v) = choice("fit", fit);
                options.insert(k, v);
                let at = format!("{fit} {options:?} {name}");
                let drafted = merged
                    .draft(&measurements, &options)
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
                check_dress(&drafted, &at);
            }
        }
    }
}

#[test]
fn the_shirt_fronts_have_a_placket_and_the_back_has_a_yoke() {
    let shirt = template("shirt").unwrap();
    let merged = shirt
        .with_details(&[detail("sleeve-cuff").unwrap()])
        .unwrap();
    let chart = size_chart("vn-women").unwrap();
    let m = chart.measurements("M").unwrap();
    let draft = |yoke: &str| {
        merged
            .draft(&m, &BTreeMap::from([choice("yoke", yoke)]))
            .unwrap()
    };
    let (yoked, plain) = (draft("yoke"), draft("none"));
    // Two fronts, each 1.5 cm past the center front (x = 0), sewn to each other there.
    let front = points_of(&yoked, "frontLeft");
    let x = |p: &DraftedPiece, name: &str| {
        let (_, point) = p.points.iter().find(|(n, _)| n == name).unwrap();
        point.x
    };
    let fold_back = front
        .segment_allowances
        .iter()
        .map(|&(_, width)| width)
        .fold(0.0, f64::max);
    assert!((fold_back - 40.0).abs() < 1e-6, "{fold_back}");
    assert!((x(front, "Eo") - x(front, "Cf") + 15.0).abs() < 1e-6);
    assert!(yoked.seams.iter().any(|s| {
        yoked.pieces[s.a.piece].key == "frontLeft" && yoked.pieces[s.b.piece].key == "frontRight"
    }));
    // The buttons are on the left front only, at the center front.
    let buttons = yoked
        .trims
        .iter()
        .find(|t| t.key == "frontButtons")
        .unwrap();
    assert_eq!(buttons.places.len(), 1);
    assert_eq!(yoked.pieces[buttons.places[0].piece].key, "frontLeft");
    assert!(matches!(
        buttons.spec,
        TrimSpec::Buttons { row: ButtonRow::Count(6), offset, .. } if (offset - 15.0).abs() < 1e-6
    ));
    // A button on each cuff.
    let cuffs = yoked.trims.iter().find(|t| t.key == "cuffButton").unwrap();
    assert_eq!(cuffs.places.len(), 2);
    // The yoke and the back under it take the back's edges: together they are as long.
    let yoke = points_of(&yoked, "backYoke");
    let lower = points_of(&yoked, "backLower");
    let back = points_of(&plain, "back");
    assert_eq!(yoke.cut, 2);
    assert!(yoked.pieces.iter().all(|p| p.key != "back"));
    assert!(plain.pieces.iter().all(|p| p.key != "backYoke"));
    let span_of = |p: &DraftedPiece, from: &str, to: &str| -> f64 {
        let index = |name: &str| p.points.iter().position(|(n, _)| n == name).unwrap();
        let side = DraftedSide {
            line: None,
            piece: 0,
            from: index(from),
            to: index(to),
            forward: true,
            mirrored: false,
        };
        let drafted = Drafted {
            pieces: vec![p.clone()],
            ..plain.clone()
        };
        sewn_length(&drafted, &side)
    };
    let armhole = span_of(yoke, "S", "G") + span_of(lower, "G", "U");
    let whole = span_of(back, "S", "U");
    // One curve through G against two: a few mm.
    assert!((armhole - whole).abs() < 8.0, "{armhole} and {whole}");
    // The sleeve cap has one more point where the yoke meets the armhole, and keeps its length.
    let (cap_yoked, cap_plain) = (
        points_of(&yoked, "sleeveLeft"),
        points_of(&plain, "sleeveLeft"),
    );
    assert_eq!(cap_yoked.points.len(), cap_plain.points.len() + 1);
    let cap = |p: &DraftedPiece, d: &Drafted| -> f64 {
        let n = p.points.len();
        let end = p.points.iter().position(|(n, _)| n == "Er").unwrap();
        let side = DraftedSide {
            line: None,
            piece: d.pieces.iter().position(|q| q.key == p.key).unwrap(),
            from: 0,
            to: end % n,
            forward: true,
            mirrored: false,
        };
        sewn_length(d, &side)
    };
    let (a, b) = (cap(cap_yoked, &yoked), cap(cap_plain, &plain));
    assert!((a - b).abs() < 8.0, "{a} and {b}");
}

/// The collars that go on each template with a neckline (v2 ticket 07). The shirt collar with its
/// stand buttons on a button front, so it is for the shirt only.
const COLLARS: [(&str, &[&str]); 3] = [
    (
        "shirt",
        &["collar-shirt", "collar-mandarin", "collar-peter-pan"],
    ),
    ("t-shirt", &["collar-mandarin", "collar-peter-pan"]),
    ("shift-dress", &["collar-mandarin", "collar-peter-pan"]),
];

#[test]
fn each_collar_is_offered_where_it_fits() {
    let all = ["collar-shirt", "collar-mandarin", "collar-peter-pan"];
    for (id, fitting) in COLLARS {
        let t = template(id).unwrap();
        for collar in all {
            let offered = t.offers(detail(collar).unwrap());
            assert_eq!(offered, fitting.contains(&collar), "{id} {collar}");
        }
    }
    let skirt = template("a-line-skirt").unwrap();
    assert!(all.iter().all(|c| !skirt.offers(detail(c).unwrap())));
    // The Details list has each collar that goes on the template (v2 ticket 21).
    for (id, fitting) in COLLARS {
        let listed = offered(template(id).unwrap())["neckline"].clone();
        let mut collars: Vec<_> = listed.into_iter().filter(|d| all.contains(d)).collect();
        collars.sort_by_key(|d| all.iter().position(|a| a == d));
        assert_eq!(collars, fitting, "{id}");
    }
}

#[test]
fn each_collar_drafts_on_each_template_at_s_to_xl_and_at_the_ends() {
    for (id, collars) in COLLARS {
        for collar in collars {
            let t = template(id).unwrap();
            let merged = t.with_details(&[detail(collar).unwrap()]).unwrap();
            for (name, measurements) in both_bodies(&merged) {
                for options in lengths(&merged, &measurements) {
                    let at = format!("{id} {collar} {options:?} {name}");
                    let drafted = merged
                        .draft(&measurements, &options)
                        .unwrap_or_else(|e| panic!("{at}: {e}"));
                    check_dress(&drafted, &at);
                }
            }
        }
    }
}

#[test]
fn a_collar_is_as_long_as_the_neckline_and_is_cut_two_times() {
    let merged = template("shirt")
        .unwrap()
        .with_details(&[detail("collar-shirt").unwrap()])
        .unwrap();
    let chart = size_chart("vn-women").unwrap();
    let drafted = merged
        .draft(&chart.measurements("M").unwrap(), &BTreeMap::new())
        .unwrap();
    let sewn = |a: &str| -> f64 {
        drafted
            .seams
            .iter()
            .filter(|s| drafted.pieces[s.a.piece].key == a)
            .map(|s| sewn_length(&drafted, &s.a))
            .sum()
    };
    // Both halves of the front neckline, the back half once (the engine sews its mirror image),
    // and the two button extensions of 1.5 cm; the leaf to the stand's top.
    let front = points_of(&drafted, "frontLeft");
    let stand = sewn("standCollar");
    assert!(stand > 300.0 && front.points.len() > 6, "{stand}");
    assert!(sewn("collarLeaf") > 150.0);
    for key in ["standCollar", "collarLeaf"] {
        assert_eq!(points_of(&drafted, key).cut, 2, "{key}");
    }
    // The stand is over the shirt, the leaf over the stand (v2 ticket 21).
    assert_eq!(points_of(&drafted, "standCollar").layer, 1);
    assert_eq!(points_of(&drafted, "collarLeaf").layer, 2);
    let button = drafted
        .trims
        .iter()
        .find(|t| t.key == "collarButton")
        .unwrap();
    assert_eq!(button.places.len(), 1);
}

/// The details of v2 ticket 18 and the templates that offer each one. A new one is a line here.
const EXTRAS: [(&str, &[&str]); 15] = [
    ("hem-turned-skirt", &["a-line-skirt"]),
    ("slit-side-skirt", &["a-line-skirt"]),
    ("slit-side-dress", &["shift-dress"]),
    ("ruffle-hem-skirt", &["a-line-skirt"]),
    ("ruffle-hem-dress", &["shift-dress"]),
    ("neckline-ruffle", &["t-shirt", "shift-dress"]),
    ("sleeve-ruffle", &["t-shirt", "shift-dress"]),
    ("pocket-chest-t-shirt", &["t-shirt"]),
    ("pocket-chest-shirt", &["shirt"]),
    ("pocket-inseam-skirt", &["a-line-skirt"]),
    ("pocket-inseam-dress", &["shift-dress"]),
    ("pocket-patch-skirt", &["a-line-skirt"]),
    ("pocket-patch-dress", &["shift-dress"]),
    ("pleats-knife-skirt", &["a-line-skirt"]),
    ("pleats-box-skirt", &["a-line-skirt"]),
];

/// The template with its start details, and `extra` instead of the start at its attach point.
fn with_extra(id: &str, extra: Option<&str>) -> Template {
    let t = template(id).unwrap();
    let extra = extra.map(|extra| detail(extra).unwrap());
    let mut all: Vec<&Detail> = t
        .attach
        .iter()
        .filter(|a| extra.is_none_or(|extra| a.kind != extra.attach))
        .filter_map(|a| a.start.as_deref())
        .map(|start| detail(start).unwrap())
        .collect();
    all.extend(extra);
    t.with_details(&all).unwrap()
}

#[test]
fn each_extra_detail_is_offered_only_where_it_fits() {
    for (extra, fitting) in EXTRAS {
        for t in templates() {
            let offers = t.offers(detail(extra).unwrap());
            assert_eq!(offers, fitting.contains(&t.id.as_str()), "{} {extra}", t.id);
        }
    }
}

#[test]
fn each_extra_detail_drafts_at_s_to_xl_and_at_the_ends() {
    for (extra, fitting) in EXTRAS {
        for &id in fitting {
            let merged = with_extra(id, Some(extra));
            let choices: &[&[(&str, &str)]] = match id {
                "a-line-skirt" => &[&[("waistFinish", "zip")], &[("waistFinish", "elastic")]],
                _ => &[&[]],
            };
            for (name, measurements) in both_bodies(&merged) {
                for chosen in choices {
                    for mut options in lengths(&merged, &measurements) {
                        options.extend(chosen.iter().map(|(o, c)| choice(o, c)));
                        let at = format!("{id} {extra} {options:?} {name}");
                        let drafted = merged
                            .draft(&measurements, &options)
                            .unwrap_or_else(|e| panic!("{at}: {e}"));
                        check_dress(&drafted, &at);
                    }
                }
            }
        }
    }
}

#[test]
fn a_side_slit_leaves_the_bottom_of_the_side_seam_open() {
    let m = size_chart("vn-women").unwrap().measurements("M").unwrap();
    for (id, extra, finish) in [
        ("a-line-skirt", "slit-side-skirt", Some("zip")),
        ("a-line-skirt", "slit-side-skirt", Some("elastic")),
        ("shift-dress", "slit-side-dress", None),
    ] {
        let merged = with_extra(id, Some(extra));
        let mut options = BTreeMap::new();
        if let Some(finish) = finish {
            options.extend([choice("waistFinish", finish)]);
        }
        let whole = with_extra(id, None).draft(&m, &options).unwrap();
        options.insert("slitLength".into(), OptionValue::Number(20.0));
        let drafted = merged.draft(&m, &options).unwrap();
        assert_eq!(drafted.pieces.len(), whole.pieces.len(), "{id}");
        assert_eq!(drafted.seams.len(), whole.seams.len(), "{id}");
        // Each side seam of the skirt is shorter by the slit: the two sides by the same.
        let sewn = |d: &Drafted| -> Vec<f64> {
            d.seams
                .iter()
                .filter(|s| d.pieces[s.a.piece].key.starts_with("skirtFront"))
                .filter(|s| d.pieces[s.b.piece].key.starts_with("skirtBack"))
                .flat_map(|s| [sewn_length(d, &s.a), sewn_length(d, &s.b)])
                .collect()
        };
        let (long, short) = (sewn(&whole), sewn(&drafted));
        assert!(!long.is_empty(), "{id}");
        for (long, short) in long.iter().zip(&short) {
            let slit = long - short;
            assert!((198.0..212.0).contains(&slit), "{id}: {slit:.1} mm open");
        }
        assert!(
            drafted
                .trims
                .iter()
                .any(|t| t.key == "slitStitch" && t.start)
        );
    }
}

#[test]
fn a_hem_ruffle_stops_at_a_side_slit() {
    let m = size_chart("vn-women").unwrap().measurements("M").unwrap();
    for (id, ruffle, slit) in [
        ("a-line-skirt", "ruffle-hem-skirt", "slit-side-skirt"),
        ("shift-dress", "ruffle-hem-dress", "slit-side-dress"),
    ] {
        let base = template(id).unwrap();
        // The seams that join the front strip to the back strip.
        let ends = |details: &[&str]| -> usize {
            let details: Vec<&Detail> = details.iter().map(|d| detail(d).unwrap()).collect();
            let drafted = base.with_details(&details).unwrap();
            let drafted = drafted.draft(&m, &BTreeMap::new()).unwrap();
            drafted
                .seams
                .iter()
                .filter(|s| drafted.pieces[s.a.piece].key == "ruffleFront")
                .filter(|s| drafted.pieces[s.b.piece].key == "ruffleBack")
                .count()
        };
        assert_eq!(ends(&[ruffle]), 1, "{id}: a ring without slits");
        assert_eq!(ends(&[ruffle, slit]), 0, "{id}: open at the slits");
    }
}

/// v2 ticket 24: cut and spread. The pleated skirt is the plain skirt with the pleats' cloth in
/// each panel (and 0.8 cm of ease): it keeps its dart and its side, and the sewn waist stays.
#[test]
fn pleats_add_their_cloth_to_the_skirt_and_the_sewn_waist_stays() {
    for (id, pleats_on_a_panel) in [("pleats-knife-skirt", 3), ("pleats-box-skirt", 2)] {
        let plain = with_extra("a-line-skirt", None);
        let pleated = with_extra("a-line-skirt", Some(id));
        for (name, measurements) in bodies(template("a-line-skirt").unwrap(), &[]) {
            let options = [choice("waistFinish", "zip")].into_iter().collect();
            let a = plain.draft(&measurements, &options).unwrap();
            let b = pleated.draft(&measurements, &options).unwrap();
            for key in ["waistbandFront", "waistbandBackRight"] {
                let length = |d: &Drafted| {
                    let piece = d.pieces.iter().find(|p| p.key == key).unwrap();
                    bounds_width(piece)
                };
                assert!(
                    (length(&a) - length(&b)).abs() < 0.5,
                    "{name} {id} {key}: {:.2} and {:.2} mm",
                    length(&a),
                    length(&b)
                );
            }
            for key in ["skirtFront", "skirtBackRight", "skirtBackLeft"] {
                let find = |d: &Drafted| d.pieces.iter().find(|p| p.key == key).unwrap().clone();
                let (before, piece) = (find(&a), find(&b));
                assert_eq!(piece.darts.len(), 1, "{name} {id} {key}");
                assert_eq!(piece.pleats.len(), pleats_on_a_panel, "{name} {id} {key}");
                // A pleat takes 2/3 of the stretch of its points (4 d of 6 d for a box).
                let takeup: f64 = piece
                    .pleats
                    .iter()
                    .map(|pleat| {
                        let at = |i: usize| piece.points[pleat.points[i]].1;
                        at(0).distance(at(pleat.points.len() - 1)) * 2.0 / 3.0
                    })
                    .sum();
                let added = bounds_width(&piece) - bounds_width(&before);
                assert!(
                    (added - takeup - 8.0).abs() < 0.5,
                    "{name} {id} {key}: {added:.1} mm wider for pleats of {takeup:.1} mm"
                );
                assert!(piece.pleats.iter().all(|p| p.pressed), "{name} {id}");
            }
        }
    }
}

/// The width of a drafted piece's points, mm.
fn bounds_width(piece: &DraftedPiece) -> f64 {
    let xs = piece.points.iter().map(|(_, p)| p.x);
    xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min)
}

/// v2 ticket 25: the share of the neckline that a worn piece leaves open is checked, as its slope.
#[test]
fn a_worn_piece_takes_no_share_over_the_whole_neckline() {
    let worn = |open: Value| {
        let mut value = small(json!([]));
        value["pieces"][0]["worn"] = json!({ "slope": 165, "open": open, "source": "assumed" });
        value
    };
    assert!(load(worn(json!(0.35))).is_ok());
    for wrong in [json!(1.5), json!(-0.1), json!("0.3")] {
        let e = load_error(worn(wrong));
        assert_eq!(e.at, "pieces.square.worn.open");
    }
}
