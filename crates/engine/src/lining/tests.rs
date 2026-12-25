use std::collections::BTreeMap;

use crate::design::{DesignNames, DesignSize};
use crate::{Command, DesignId, Engine};

fn dress(template: &str, size: &str) -> (Engine, DesignId) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: chart(size),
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

fn chart(size: &str) -> DesignSize {
    DesignSize::Chart {
        chart: "vn-women".into(),
        size: size.into(),
    }
}

fn line(engine: &mut Engine, design: DesignId, shorter: Option<f64>) {
    engine
        .apply(Command::SetDesignLining {
            design,
            shorter,
            names: BTreeMap::new(),
            fabric_name: "Lining".into(),
        })
        .unwrap();
}

fn names(engine: &Engine) -> Vec<String> {
    engine.pieces().map(|p| p.name().to_owned()).collect()
}

fn height(engine: &Engine, name: &str) -> f64 {
    let piece = engine.pieces().find(|p| p.name() == name).unwrap();
    let ys = piece
        .outline()
        .iter()
        .map(|s| piece.point(s.start).unwrap().y);
    ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min)
}

#[test]
fn a_lining_is_the_pieces_again_shorter_in_its_own_fabric_and_one_undo_step() {
    let (mut engine, design) = dress("shift-dress", "M");
    let before = engine.snapshot().project.unwrap();
    assert_eq!(before.designs[0].lining.unwrap().shorter, None);
    line(&mut engine, design, Some(30.0));
    let after = engine.snapshot().project.unwrap();
    assert_eq!(after.designs[0].lining.unwrap().shorter, Some(30.0));
    let added: Vec<String> = names(&engine)
        .into_iter()
        .filter(|n| n.ends_with("Lining"))
        .collect();
    assert_eq!(
        added,
        [
            "backLining",
            "frontLining",
            "skirtBackLining",
            "skirtFrontLining"
        ]
    );
    let short = height(&engine, "skirtFront") - height(&engine, "skirtFrontLining");
    assert!((short - 30.0).abs() < 0.5, "{short}");
    assert!((height(&engine, "front") - height(&engine, "frontLining")).abs() < 0.5);
    let piece = engine.pieces().find(|p| p.name() == "frontLining").unwrap();
    let source = engine.pieces().find(|p| p.name() == "front").unwrap();
    assert!(piece.is_lining() && piece.traced_from() == ["front"]);
    assert_ne!(piece.fabric(), source.fabric());
    assert!(piece.placement().unwrap().offset < source.placement().unwrap().offset);
    assert!(after.seams.len() > before.seams.len());
    engine.apply(Command::Undo).unwrap();
    let undone = engine.snapshot().project.unwrap();
    assert_eq!(
        (undone.pieces.len(), undone.seams.len()),
        (before.pieces.len(), before.seams.len())
    );
    assert_eq!(undone.fabrics.len(), before.fabrics.len());
}

#[test]
fn a_lining_follows_the_size_and_can_go_again() {
    for template in ["a-line-skirt", "shift-dress"] {
        let (mut engine, design) = dress(template, "S");
        let plain = names(&engine);
        line(&mut engine, design, Some(40.0));
        let small = height(&engine, "skirtFrontLining");
        engine
            .apply(Command::SetDesignSize {
                design,
                size: chart("XL"),
            })
            .unwrap();
        assert!(
            height(&engine, "skirtFrontLining") > small + 5.0,
            "{template}"
        );
        let short = height(&engine, "skirtFront") - height(&engine, "skirtFrontLining");
        assert!((short - 40.0).abs() < 0.5, "{template}: {short}");
        line(&mut engine, design, None);
        assert_eq!(names(&engine), plain, "{template}");
    }
}

#[test]
fn a_lining_is_in_the_file() {
    let (mut engine, design) = dress("a-line-skirt", "M");
    line(&mut engine, design, Some(30.0));
    let file = engine.save().unwrap();
    let mut again = Engine::new();
    again.load(&file).unwrap();
    assert_eq!(
        again.snapshot().project.unwrap().designs[0]
            .lining
            .unwrap()
            .shorter,
        Some(30.0)
    );
    assert!(again.pieces().any(|p| p.is_lining()));
}

#[test]
fn a_garment_without_a_piece_for_it_takes_no_lining() {
    let (mut engine, design) = dress("t-shirt", "M");
    assert!(
        engine.snapshot().project.unwrap().designs[0]
            .lining
            .is_none()
    );
    let refused = engine.apply(Command::SetDesignLining {
        design,
        shorter: Some(30.0),
        names: BTreeMap::new(),
        fabric_name: "Lining".into(),
    });
    assert!(refused.is_err());
}
