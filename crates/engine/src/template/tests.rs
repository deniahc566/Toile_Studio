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
    assert_eq!((value, min, max), (59.0, 40.0, 70.0));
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

fn seam<'a>(drafted: &'a Drafted, a: &str, b: &str) -> Vec<&'a DraftedSeam> {
    drafted
        .seams
        .iter()
        .filter(|s| drafted.pieces[s.a.piece].key == a && drafted.pieces[s.b.piece].key == b)
        .collect()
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
    let chart = size_chart("vn-women").unwrap();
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
    for size in &chart.sizes {
        let measurements = chart.measurements(size).unwrap();
        for fit in ["fitted", "regular", "loose"] {
            for sleeve in sleeves {
                // Every neckline with this sleeve; the sleeveless shirt and the bare template too.
                for neckline in necklines {
                    let options =
                        BTreeMap::from([("fit".to_owned(), OptionValue::Choice(fit.into()))]);
                    let drafted = shirt(&[neckline, sleeve], &measurements, &options);
                    let at = format!("{size} {fit} {neckline} {sleeve}");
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
    assert!(matches!(length.kind, ResolvedOptionKind::Number { value, .. } if value == 64.0));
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
    assert_eq!(fitting["neckline"].len(), 4);
    assert_eq!(fitting["armhole"].len(), 6);
    for d in details() {
        assert!(t.offers(d), "{}", d.id);
        // Starts and defaults of every option are in their ranges (they draft).
        shirt(&[d.id.as_str()], &Measurements::DEFAULT, &BTreeMap::new());
    }
    // The template's starts are details that exist and fit.
    for attach in &t.attach {
        let start = attach.start.as_deref().unwrap();
        assert_eq!(detail(start).unwrap().attach, attach.kind);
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
