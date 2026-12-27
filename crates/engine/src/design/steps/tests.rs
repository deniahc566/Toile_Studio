//! The formula view's steps (v2 ticket 14): every detail merged in, the formula that was used,
//! the values after a change, and the map from a step to the points of the design's pieces.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::template::{OptionValue, details, offered, templates};
use crate::{Command, DesignNames, DesignSize, Snapshot};

fn design_of(template: &str) -> (Engine, DesignId) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: size("M"),
            options: BTreeMap::new(),
            names: DesignNames {
                design: "Design".into(),
                fabric: "Fabric".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    let id = engine.snapshot().project.unwrap().designs[0].id;
    (engine, id)
}

fn size(size: &str) -> DesignSize {
    DesignSize::Chart {
        chart: "vn-women".into(),
        size: size.into(),
    }
}

fn step<'a>(drafting: &'a Drafting, id: &str) -> &'a DraftingStep {
    drafting
        .steps
        .iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no step {id}"))
}

fn number(drafting: &Drafting, id: &str) -> f64 {
    match step(drafting, id).value {
        Some(StepValue::Number(n)) => n,
        ref other => panic!("{id}: {other:?}"),
    }
}

/// The names (piece key and point number) of the pieces that have these point IDs.
fn pieces_of(snapshot: &Snapshot, points: &[PointId]) -> BTreeSet<String> {
    let project = snapshot.project.as_ref().unwrap();
    project
        .pieces
        .iter()
        .filter(|p| p.segments.iter().any(|s| points.contains(&s.start)))
        .map(|p| p.name.clone())
        .collect()
}

#[test]
fn each_template_and_detail_shows_its_steps() {
    for base in templates() {
        let (mut engine, id) = design_of(&base.id);
        for (attach, ids) in offered(base) {
            for detail in ids {
                let add = |engine: &mut Engine, id: DesignId| {
                    engine.apply(Command::SetDesignDetail {
                        design: id,
                        attach: attach.clone(),
                        detail: Some(detail.to_owned()),
                        names: BTreeMap::new(),
                    })
                };
                // One that does not go with the details so far (`notWith`, v2 ticket 24) is
                // checked on a design of its own.
                if add(&mut engine, id).is_ok() {
                    check_steps(&engine, id, detail);
                } else {
                    let (mut alone, id) = design_of(&base.id);
                    add(&mut alone, id).unwrap();
                    check_steps(&alone, id, detail);
                }
            }
        }
    }
    assert!(details().len() >= 10);
}

/// Every value, point, option and curve of the merged template is a step with its formulas, and
/// every point of the design's pieces is drawn by a point step.
fn check_steps(engine: &Engine, id: DesignId, at: &str) {
    let drafting = engine.drafting(id).unwrap();
    let ids: BTreeSet<&str> = drafting.steps.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids.len(), drafting.steps.len(), "{at}: a step two times");
    for step in &drafting.steps {
        let formulas = match step.kind {
            "value" => 1..=1,
            "point" => 2..=2,
            "curve" => 2..=4,
            "option" => 0..=1,
            _ => 0..=0,
        };
        assert!(
            formulas.contains(&step.formulas.len()),
            "{at}: {} has {} formulas",
            step.id,
            step.formulas.len()
        );
        if matches!(step.kind, "value" | "point" | "curve") {
            let source = step.source.as_ref();
            assert!(source.is_some(), "{at}: {} has no source", step.id);
            if let Some(SourceRef::Source { key, .. }) = source {
                assert!(drafting.sources.contains_key(key), "{at}: {key}");
            }
        }
        // A point has no name in the catalogs: the view shows its letters, so it has to be short.
        if step.kind == "point" {
            let mut letters = step.name.chars();
            assert!(
                letters.next().is_some_and(|c| c.is_ascii_uppercase())
                    && step.name.len() <= 3
                    && letters.all(|c| c.is_ascii_alphanumeric()),
                "{at}: a point has 1 to 3 letters, not {}",
                step.name
            );
        }
        // Every name of every formula is a step: the view has a label for it.
        for formula in &step.formulas {
            let expr = crate::template::Expr::parse(&formula.text).unwrap();
            for name in expr.names() {
                let found = if let Some(point) =
                    name.strip_suffix(".x").or_else(|| name.strip_suffix(".y"))
                {
                    ids.contains(format!("point:{point}").as_str())
                } else {
                    ["measurement", "option", "value", "edge"]
                        .iter()
                        .any(|kind| ids.contains(format!("{kind}:{name}").as_str()))
                };
                assert!(found, "{at}: {}: no step for {name}", step.id);
            }
        }
    }
    let drawn: BTreeSet<PointId> = drafting
        .steps
        .iter()
        .filter(|s| s.kind == "point")
        .flat_map(|s| s.points.iter().copied())
        .collect();
    let all: BTreeSet<PointId> = (engine.snapshot().project.unwrap().pieces.iter())
        .flat_map(|p| p.segments.iter().map(|s| s.start))
        .collect();
    assert_eq!(drawn, all, "{at}");
}

#[test]
fn a_change_of_the_size_or_an_option_changes_the_values_and_the_formula() {
    let (mut engine, id) = design_of("t-shirt");
    let medium = engine.drafting(id).unwrap();
    let chest = step(&medium, "value:chestWidth");
    assert_eq!(chest.formulas[0].text, "bust / 4 + chestEase");
    assert_eq!(
        number(&medium, "value:chestWidth"),
        number(&medium, "measurement:bust") / 4.0 + 2.0
    );
    // A table shows the entry of the chosen option, with its own source.
    let ease = step(&medium, "value:chestEase");
    assert_eq!(ease.formulas[0].text, "2");
    assert_eq!(ease.chosen.as_ref().unwrap().choice, "regular");
    assert!(!ease.source.as_ref().unwrap().is_assumed());

    engine
        .apply(Command::SetDesignOption {
            design: id,
            option: "fit".into(),
            value: Some(OptionValue::Choice("loose".into())),
            names: BTreeMap::new(),
        })
        .unwrap();
    let loose = engine.drafting(id).unwrap();
    assert_eq!(step(&loose, "value:chestEase").formulas[0].text, "4");
    assert!(
        step(&loose, "value:chestEase")
            .source
            .as_ref()
            .unwrap()
            .is_assumed()
    );
    assert_eq!(
        number(&loose, "value:chestWidth"),
        number(&medium, "value:chestWidth") + 2.0
    );

    engine
        .apply(Command::SetDesignSize {
            design: id,
            size: size("XL"),
            names: Default::default(),
        })
        .unwrap();
    let large = engine.drafting(id).unwrap();
    assert!(number(&large, "measurement:bust") > number(&loose, "measurement:bust"));
    assert!(number(&large, "value:chestWidth") > number(&loose, "value:chestWidth"));

    // The length option: its default formula, then the user's value.
    let length = step(&large, "option:length");
    assert!(!length.set);
    assert_eq!(length.formulas[0].text, "backLength + 23");
    engine
        .apply(Command::SetDesignOption {
            design: id,
            option: "length".into(),
            value: Some(OptionValue::Number(50.0)),
            names: BTreeMap::new(),
        })
        .unwrap();
    let short = engine.drafting(id).unwrap();
    assert!(step(&short, "option:length").set);
    assert_eq!(number(&short, "option:length"), 50.0);
}

#[test]
fn a_step_highlights_the_points_and_lines_that_use_it() {
    let (engine, id) = design_of("t-shirt");
    let snapshot = engine.snapshot();
    let drafting = engine.drafting(id).unwrap();

    // The underarm point U is in the front and the back: one point each, and its two lines.
    let under = step(&drafting, "point:U");
    assert_eq!(under.points.len(), 2);
    assert_eq!(under.segments.len(), 4);
    // The chest width draws U, and the hem's side point where the hip is not wider.
    let chest = step(&drafting, "value:chestWidth");
    assert!(under.points.iter().all(|p| chest.points.contains(p)));
    // Through other values: the chest ease draws the same points as the chest width.
    assert_eq!(step(&drafting, "value:chestEase").points, chest.points);
    // Not through points: the back neck depth draws the back's centre only.
    assert_eq!(step(&drafting, "value:backNeckDepth").points.len(), 1);
    // An edge of the front: its segments, on the front only.
    let armhole = step(&drafting, "edge:front.armhole");
    assert_eq!(armhole.piece.as_deref(), Some("front"));
    assert_eq!(armhole.segments.len(), 2);
    assert_eq!(
        pieces_of(&snapshot, &armhole.segments),
        ["front".to_owned()].into()
    );
    // An edge of the sleeve piece: in both sleeves, the mirrored one too.
    let curve = step(&drafting, "curve:back.S");
    assert_eq!(curve.segments.len(), 1);
    assert_eq!(curve.points.len(), 2);
    // The sleeve's underarm point is in the left and the right sleeve.
    assert_eq!(
        pieces_of(&snapshot, &step(&drafting, "point:Er").points),
        ["sleeveLeft".to_owned(), "sleeveRight".to_owned()].into()
    );
}

#[test]
fn a_detached_design_has_no_steps() {
    let (mut engine, id) = design_of("t-shirt");
    let piece = engine.snapshot().project.unwrap().pieces[0].clone();
    engine
        .apply(Command::MovePoints {
            points: vec![piece.points[0].id],
            delta: crate::geometry::Point::new(-5.0, 0.0),
        })
        .unwrap();
    assert!(engine.drafting(id).is_none());
    assert!(engine.drafting(DesignId(9999)).is_none());
}
