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
                names: Default::default(),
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

#[test]
fn a_deleted_lining_fabric_leaves_a_file_that_opens() {
    let (mut engine, design) = dress("a-line-skirt", "M");
    line(&mut engine, design, Some(30.0));
    let fabric = engine
        .snapshot()
        .project
        .unwrap()
        .fabrics
        .iter()
        .find(|f| f.name == "Lining")
        .unwrap()
        .id;
    engine.apply(Command::DeleteFabric { fabric }).unwrap();
    for value in ["elastic", "zip"] {
        engine
            .apply(Command::SetDesignOption {
                design,
                option: "waistFinish".into(),
                value: Some(crate::template::OptionValue::Choice(value.into())),
                names: BTreeMap::new(),
            })
            .unwrap();
    }
    let bytes = engine.save().unwrap();
    Engine::new().load(&bytes).unwrap();
    // The new lining pieces have the lining's library fabric again.
    let snapshot = engine.snapshot().project.unwrap();
    let lining = engine
        .pieces()
        .find(|p| p.name() == "skirtFrontLining")
        .unwrap();
    let fabric = snapshot
        .fabrics
        .iter()
        .find(|f| Some(f.id) == lining.fabric())
        .expect("a fabric");
    assert_eq!(fabric.preset.as_deref(), Some(crate::lining::LINING_FABRIC));
}

#[test]
fn a_damaged_lining_in_a_file_is_refused() {
    let (mut engine, design) = dress("a-line-skirt", "M");
    line(&mut engine, design, Some(30.0));
    let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
    for (field, value) in [
        ("shorter", -500.0),
        ("shorter", 5000.0),
        ("fabric", 999999.0),
    ] {
        let mut damaged = file.clone();
        damaged["project"]["designs"][0]["recipe"]["lining"][field] = if field == "fabric" {
            serde_json::json!(999999)
        } else {
            serde_json::json!(value)
        };
        let bytes = serde_json::to_vec(&damaged).unwrap();
        assert!(Engine::new().load(&bytes).is_err(), "{field} {value}");
    }
}

#[test]
fn the_tech_pack_has_the_allowances_of_a_lining_piece() {
    let (mut engine, design) = dress("a-line-skirt", "M");
    line(&mut engine, design, Some(30.0));
    let pack = engine.tech_pack(design).unwrap();
    let of = |key: &str| {
        pack.pieces
            .iter()
            .find(|p| p.key == key)
            .unwrap()
            .edges
            .clone()
    };
    assert!(!of("skirtFront").is_empty());
    assert_eq!(of("skirtFrontLining"), of("skirtFront"));
}

#[test]
fn a_pleated_skirt_takes_no_lining_and_a_lined_one_no_pleats() {
    for pleats in ["pleats-box-skirt", "pleats-knife-skirt"] {
        let add = |design| Command::SetDesignDetail {
            design,
            attach: "waist".into(),
            detail: Some(pleats.into()),
            names: Default::default(),
        };
        let waist = |engine: &Engine| {
            let project = engine.snapshot().project.unwrap();
            let point = project.designs[0].attach.iter().find(|a| a.kind == "waist");
            point.unwrap().offered.clone()
        };

        let (mut engine, design) = dress("a-line-skirt", "M");
        line(&mut engine, design, Some(30.0));
        assert!(!waist(&engine).contains(&pleats.to_owned()), "{pleats}");
        assert!(engine.apply(add(design)).is_err(), "{pleats}");

        let (mut engine, design) = dress("a-line-skirt", "M");
        engine.apply(add(design)).unwrap();
        let project = engine.snapshot().project.unwrap();
        assert!(project.designs[0].lining.is_none(), "{pleats}");
        let refused = engine.apply(Command::SetDesignLining {
            design,
            shorter: Some(30.0),
            names: BTreeMap::new(),
            fabric_name: "Lining".into(),
        });
        assert!(refused.is_err(), "{pleats}");
        // Knife pleats are in no list any more; a design that has them keeps them.
        assert_eq!(
            waist(&engine).contains(&pleats.to_owned()),
            pleats == "pleats-box-skirt"
        );
    }
}

/// v2 ticket 25: the lining of a skirt is drafted from its pieces, which a turned hem makes
/// longer: it would hang below the hem. The two do not go together.
#[test]
fn a_turned_hem_takes_no_lining_and_a_lined_skirt_no_turned_hem() {
    let add = |design| Command::SetDesignDetail {
        design,
        attach: "hem".into(),
        detail: Some("hem-turned-skirt".into()),
        names: Default::default(),
    };

    let (mut engine, design) = dress("a-line-skirt", "M");
    line(&mut engine, design, Some(30.0));
    assert!(engine.apply(add(design)).is_err());

    let (mut engine, design) = dress("a-line-skirt", "M");
    engine.apply(add(design)).unwrap();
    let refused = engine.apply(Command::SetDesignLining {
        design,
        shorter: Some(30.0),
        names: BTreeMap::new(),
        fabric_name: "Lining".into(),
    });
    assert!(refused.is_err());
}
