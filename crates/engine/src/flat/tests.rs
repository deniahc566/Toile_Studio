use std::collections::{BTreeMap, BTreeSet};

use super::draw::LABEL_GAP;
use super::*;
use crate::design::{AppliedDetail, DesignSize, Recipe, draft_recipe, merged_template};
use crate::template::{OptionValue, Template, details, offered, size_chart, template, templates};

/// One garment to draw: a template with a detail at each attach point, its choices and a size.
struct Case {
    recipe: Recipe,
    size: String,
}

impl Case {
    fn name(&self) -> String {
        let mut name = self.recipe.template.clone();
        for detail in &self.recipe.details {
            name += &format!(" {}", detail.id);
        }
        for (option, value) in &self.recipe.options {
            if let OptionValue::Choice(value) = value {
                name += &format!(" {option}={value}");
            }
        }
        format!("{name} {}", self.size)
    }
}

/// Every combination of the details that a template can take (the ones that are offered and the
/// ones that are not yet but have a flat) and of its choice options, in one size. An attach point
/// that starts empty (a pocket, a slit, a hem ruffle) can stay empty too.
fn combinations(base: &Template, size: &str) -> Vec<Case> {
    let mut lists: Vec<Vec<Option<AppliedDetail>>> = vec![Vec::new()];
    for attach in &base.attach {
        let fitting: Vec<_> = details()
            .iter()
            .filter(|d| d.attach == attach.kind && base.offers(d))
            .filter(|d| d.offered || flat(&d.id).is_some())
            .collect();
        if fitting.is_empty() {
            continue;
        }
        lists = lists
            .iter()
            .flat_map(|list| {
                let empty = attach.start.is_none().then_some(None);
                fitting
                    .iter()
                    .map(|detail| {
                        Some(AppliedDetail {
                            id: detail.id.clone(),
                            options: BTreeMap::new(),
                        })
                    })
                    .chain(empty)
                    .map(|applied| {
                        let mut list = list.clone();
                        list.push(applied);
                        list
                    })
            })
            .collect();
    }
    let mut choices: Vec<BTreeMap<String, OptionValue>> = vec![BTreeMap::new()];
    for option in &base.options {
        let crate::template::OptionKind::Choice {
            choices: values, ..
        } = &option.kind
        else {
            continue;
        };
        choices = choices
            .iter()
            .flat_map(|map| {
                values.iter().map(|value| {
                    let mut map = map.clone();
                    map.insert(option.name.clone(), OptionValue::Choice(value.clone()));
                    map
                })
            })
            .collect();
    }
    let mut out = Vec::new();
    for details in &lists {
        for options in &choices {
            out.push(Case {
                recipe: Recipe {
                    template: base.id.clone(),
                    template_version: base.version,
                    size: DesignSize::Chart {
                        chart: "vn-women".into(),
                        size: size.into(),
                    },
                    options: options.clone(),
                    details: details.iter().flatten().cloned().collect(),
                    fabric: None,
                    trims: BTreeMap::new(),
                    lining: None,
                },
                size: size.into(),
            });
        }
    }
    out
}

fn draw(case: &Case) -> Option<(crate::template::Drafted, Vec<FlatView>, Vec<FlatMeasure>)> {
    let recipe = &case.recipe;
    let measurements = size_chart("vn-women")
        .unwrap()
        .measurements(&case.size)
        .unwrap();
    // A combination that does not draft is not a garment (the engine refuses it too).
    let drafted = draft_recipe(recipe, &measurements).ok()?;
    let base = template(&recipe.template).unwrap();
    let merged = merged_template(base, recipe).unwrap();
    let flats = flats_of(&base.id, recipe.details.iter().map(|d| d.id.as_str()))
        .unwrap_or_else(|id| panic!("{id} has no flat"));
    let trims = drafted
        .trims
        .iter()
        .filter(|t| t.start)
        .map(|t| FlatTrim {
            key: Some(t.key.clone()),
            spec: t.spec,
            places: t.places.clone(),
        })
        .collect();
    let input = FlatInput {
        template: &merged,
        drafted: &drafted,
        flats,
        open: base.attach.iter().any(|a| a.opening),
        trims,
        logos: Vec::new(),
    };
    let (views, measures) = build(&input).unwrap_or_else(|e| panic!("{}: {e}", case.name()));
    Some((drafted, views, measures))
}

#[test]
fn every_template_and_every_offered_detail_has_a_flat() {
    for base in templates() {
        assert!(
            flat(&base.id).is_some(),
            "the template {} has no flat",
            base.id
        );
        for id in offered(base).values().flatten() {
            assert!(
                flat(id).is_some(),
                "the detail {id} has no flat: add flats/{id}.json"
            );
        }
    }
}

/// v2 ticket 24: pressed pleats are closed in the flat. The sewn skirt is as wide at the waist
/// as the plain one, a little wider below (the pleats' ease), and each box has its two folds.
#[test]
fn a_skirt_with_box_pleats_is_drawn_with_its_pleats_closed() {
    let base = template("a-line-skirt").unwrap();
    let case = |details: &[&str]| {
        let mut case = combinations(base, "M").swap_remove(0);
        case.recipe.details = details
            .iter()
            .map(|id| AppliedDetail {
                id: (*id).to_owned(),
                options: BTreeMap::new(),
            })
            .collect();
        case.recipe.options = BTreeMap::new();
        draw(&case).unwrap()
    };
    let (_, plain, plain_measures) = case(&[]);
    let (_, pleated, measures) = case(&["pleats-box-skirt"]);
    let value = |measures: &[FlatMeasure], name: &str| {
        measures.iter().find(|m| m.name == name).unwrap().value
    };
    let waist = |m| value(m, "waistWidth");
    assert!(
        (waist(&measures) - waist(&plain_measures)).abs() < 0.11,
        "{} and {}",
        waist(&measures),
        waist(&plain_measures)
    );
    for name in ["hipWidth", "hemWidth"] {
        let ease = value(&measures, name) - value(&plain_measures, name);
        assert!((-0.1..=4.1).contains(&ease), "{name}: {ease}");
    }
    // The long straight lines: the folds. Two boxes on each quarter, two folds each.
    for (plain, pleated) in plain.iter().zip(&pleated) {
        let lines = |view: &FlatView| {
            view.shapes
                .iter()
                .filter(|s| s.stroke == Some("detail") && !s.dash && is_long_drop(&s.d))
                .count()
        };
        assert_eq!(lines(pleated) - lines(plain), 8, "{}", pleated.view);
    }
}

/// True for a path of one straight line that goes down 30 cm or more.
fn is_long_drop(d: &str) -> bool {
    let n: Vec<f64> = d
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|t| t.parse().ok())
        .collect();
    d.matches('L').count() == 1 && n.len() == 4 && n[3] - n[1] > 30.0
}

/// v2 ticket 35: a pocket marked on a piece stays at its place when the flat moves other points
/// of the piece (the waistcoat's side fronts are turned back to close the princess seams).
#[test]
fn the_waistcoats_welts_lie_at_the_same_height() {
    let base = template("waistcoat").unwrap();
    let case = combinations(base, "M")
        .into_iter()
        .find(|c| c.name().contains("fit=regular") && c.name().contains("shaping=princess"))
        .unwrap();
    let (_, views, _) = draw(&case).unwrap();
    let front = views.iter().find(|v| v.view == "front").unwrap();
    // The welts are the only closed four-corner outlines.
    let tops: Vec<f64> = front
        .shapes
        .iter()
        .filter(|s| s.fill == Some("paper") && s.d.matches('L').count() == 4 && !s.d.contains('C'))
        .map(|s| {
            let numbers: Vec<f64> =
                s.d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                    .filter_map(|w| w.parse().ok())
                    .collect();
            numbers
                .chunks(2)
                .map(|p| p[1])
                .fold(f64::INFINITY, f64::min)
        })
        .collect();
    assert_eq!(tops.len(), 2, "{tops:?}");
    assert!((tops[0] - tops[1]).abs() < 0.05, "{tops:?}");
}

/// v2 ticket 35: the front neck drop of the blazer goes to the break point of its lapels, as far
/// down as the neck depth, not to the top of the roll line.
#[test]
fn the_blazers_front_neck_drop_goes_to_the_break_point() {
    let base = template("jacket").unwrap();
    for neckline in ["lapel", "collarless"] {
        for size in ["S", "XL"] {
            let case = combinations(base, size)
                .into_iter()
                .find(|c| {
                    let name = c.name();
                    name.contains("fit=regular") && name.contains(&format!("neckline={neckline}"))
                })
                .unwrap();
            let (_, _, measures) = draw(&case).unwrap();
            let drop = measures.iter().find(|m| m.name == "frontNeckDrop").unwrap();
            // Regular: 6 cm less than the back waist level (the back length + 2 cm).
            let body = size_chart("vn-women").unwrap().measurements(size).unwrap();
            let depth = body.back_length + 2.0 - 6.0;
            assert!(
                (drop.value - depth).abs() < 0.05,
                "{neckline} {size}: {} of {depth}",
                drop.value
            );
        }
    }
}

#[test]
fn every_built_in_flat_parses() {
    for (id, _) in BUILT_IN {
        assert!(flat(id).is_some(), "{id}");
    }
}

#[test]
fn every_garment_draws_with_every_piece_and_no_letters_on_each_other() {
    for base in templates() {
        let cases = combinations(base, "M");
        let mut drawn_cases = 0;
        for case in &cases {
            let Some((drafted, views, measures)) = draw(case) else {
                continue;
            };
            drawn_cases += 1;
            let name = case.name();
            assert_eq!(views.len(), 2, "{name}");
            for view in &views {
                for shape in &view.shapes {
                    assert!(
                        shape.d.starts_with('M')
                            && !shape.d.contains("NaN")
                            && !shape.d.contains("inf"),
                        "{name}: {}",
                        shape.d
                    );
                }
            }
            // Every cut piece is in the flat, or the flat says that it does not show.
            let flats =
                flats_of(&base.id, case.recipe.details.iter().map(|d| d.id.as_str())).unwrap();
            let piece_of = |key: &str| {
                drafted
                    .pieces
                    .iter()
                    .find(|p| p.key == key || p.piece == key)
                    .map(|p| p.piece.clone())
                    .unwrap_or_else(|| key.to_owned())
            };
            let mut known = BTreeSet::new();
            for flat in flats {
                let variants = flat.open.iter().chain(flat.closed.iter());
                let elements = flat
                    .front
                    .iter()
                    .chain(&flat.back)
                    .chain(variants.flat_map(|v| v.front.iter().chain(&v.back)));
                for element in elements {
                    match element {
                        Element::Piece { piece, .. } => {
                            known.extend(piece.all().iter().map(|k| piece_of(k)));
                        }
                        Element::Sleeve {
                            piece,
                            cuff,
                            ruffle,
                            ..
                        } => {
                            known.insert(piece_of(piece));
                            known.extend(cuff.iter().chain(ruffle).map(|k| piece_of(k)));
                        }
                        _ => {}
                    }
                }
                known.extend(flat.shows.iter().chain(&flat.hidden).map(|k| piece_of(k)));
            }
            for piece in &drafted.pieces {
                assert!(
                    known.contains(&piece.piece),
                    "{name}: no flat of {}",
                    piece.piece
                );
            }
            assert!(!measures.is_empty(), "{name}");
            for (i, a) in measures.iter().enumerate() {
                assert!(a.value > 0.0 && a.value.is_finite(), "{name}: {}", a.name);
                for b in &measures[i + 1..] {
                    if a.view == b.view {
                        let gap = (a.label[0] - b.label[0]).hypot(a.label[1] - b.label[1]);
                        assert!(gap >= LABEL_GAP - 1e-6, "{name}: {} on {}", a.name, b.name);
                    }
                }
            }
        }
        assert!(drawn_cases * 2 > cases.len(), "{}", base.id);
    }
}

#[test]
fn every_offered_detail_of_a_template_draws() {
    for base in templates() {
        for id in offered(base).values().flatten() {
            let drew = combinations(base, "M")
                .iter()
                .filter(|c| c.recipe.details.iter().any(|d| d.id == *id))
                .any(|c| draw(c).is_some());
            assert!(drew, "{} {id}", base.id);
        }
    }
}

#[test]
fn every_size_of_the_chart_draws() {
    for base in templates() {
        for size in ["S", "M", "L", "XL"] {
            for case in combinations(base, size).iter().take(3) {
                draw(case);
            }
        }
    }
}

/// Writes each garment as an SVG, to look at: `TOILE_FLATS=<dir> cargo test -p toile-engine
/// write_the_flats -- --ignored`.
#[test]
#[ignore = "writes files to look at"]
fn write_the_flats() {
    let dir = std::env::var("TOILE_FLATS").expect("TOILE_FLATS");
    std::fs::create_dir_all(&dir).unwrap();
    for base in templates() {
        for case in combinations(base, "M") {
            let Some((_, views, measures)) = draw(&case) else {
                println!("no draft: {}", case.name());
                continue;
            };
            let name = case.name().replace(' ', "_");
            std::fs::write(format!("{dir}/{name}.svg"), svg_of(&views, &measures)).unwrap();
        }
    }
}

/// The two views side by side, 12 units for 1 cm.
fn svg_of(views: &[FlatView], measures: &[FlatMeasure]) -> String {
    let margin = 4.0;
    let mut x = margin;
    let mut height: f64 = 0.0;
    let mut body = String::new();
    for view in views {
        let [x0, y0, x1, y1] = view.bounds;
        body += &format!("<g transform=\"translate({} {})\">", x - x0, margin - y0);
        for shape in &view.shapes {
            let fill = match shape.fill {
                Some("paper") => "#ffffff",
                Some("inside") => "#dddddd",
                _ => "none",
            };
            let (stroke, width) = match shape.stroke {
                Some("outline") => ("#111111", 0.28),
                Some("detail") => ("#111111", 0.12),
                _ => ("none", 0.0),
            };
            let dash = if shape.dash {
                " stroke-dasharray=\"0.6 0.4\""
            } else {
                ""
            };
            body += &format!(
                "<path d=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{width}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"{dash}/>",
                shape.d
            );
        }
        for (i, m) in measures.iter().enumerate() {
            if m.view != view.view {
                continue;
            }
            let [a, b, c, d] = m.line;
            let letter = char::from(b'A' + i as u8);
            body += &format!(
                "<line x1=\"{a}\" y1=\"{b}\" x2=\"{c}\" y2=\"{d}\" stroke=\"#c0392b\" stroke-width=\"0.1\"/><circle cx=\"{0}\" cy=\"{1}\" r=\"1.4\" fill=\"#ffffff\" stroke=\"#c0392b\" stroke-width=\"0.1\"/><text x=\"{0}\" y=\"{2}\" font-size=\"1.8\" text-anchor=\"middle\" fill=\"#c0392b\">{letter}</text>",
                m.label[0],
                m.label[1],
                m.label[1] + 0.65
            );
        }
        body += "</g>";
        x += x1 - x0 + margin;
        height = height.max(y1 - y0 + 2.0 * margin);
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {x} {height}\" width=\"{}\" height=\"{}\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>{body}</svg>",
        x * 12.0,
        height * 12.0
    )
}

#[test]
fn a_misspelled_key_of_a_flat_file_is_an_error() {
    let file = |element: &str| {
        format!(r#"{{"format":"toile-flat","formatVersion":1,"id":"x","front":[{element}]}}"#)
    };
    assert!(super::parse::flat(&file(r#"{"type":"inside","from":"a","to":"b"}"#)).is_ok());
    for wrong in [
        r#"{"type":"inside","from":"a","too":"b"}"#,
        r#"{"type":"gather","edge":"a","depth":1,"tick":true}"#,
        r#"{"type":"nothing"}"#,
    ] {
        assert!(super::parse::flat(&file(wrong)).is_err(), "{wrong}");
    }
}
