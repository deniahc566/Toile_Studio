//! The outfit (v2 ticket 34): which designs are worn together, from inside to outside.

use std::collections::BTreeMap;

use crate::design::{DesignNames, DesignSize};
use crate::id::DesignId;
use crate::{Command, Engine, Snapshot};

fn add(engine: &mut Engine, template: &str, name: &str, size: &str) -> DesignId {
    let snapshot = engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: size.into(),
            },
            options: BTreeMap::new(),
            names: DesignNames {
                design: name.into(),
                fabric: "Cotton jersey".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    snapshot.project.unwrap().designs.last().unwrap().id
}

/// A T-shirt in M, a skirt in XL and a dress in S; the dress is on screen.
fn three() -> (Engine, [DesignId; 3]) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Summer".into(),
        })
        .unwrap();
    let ids = [
        add(&mut engine, "t-shirt", "T-shirt", "M"),
        add(&mut engine, "a-line-skirt", "Skirt", "XL"),
        add(&mut engine, "shift-dress", "Dress", "S"),
    ];
    (engine, ids)
}

fn outfit(snapshot: &Snapshot) -> Vec<DesignId> {
    snapshot.project.as_ref().unwrap().outfit.clone()
}

fn wear(engine: &mut Engine, designs: &[DesignId]) -> Snapshot {
    engine
        .apply(Command::SetOutfit {
            designs: designs.to_vec(),
        })
        .unwrap()
}

fn show(engine: &mut Engine, design: DesignId) -> Snapshot {
    engine.apply(Command::ShowDesign { design }).unwrap()
}

#[test]
fn choosing_the_outfit_is_one_undo_step() {
    let (mut engine, [shirt, skirt, _]) = three();
    let worn = wear(&mut engine, &[shirt, skirt]);
    assert_eq!(outfit(&worn), [shirt, skirt]);
    assert_eq!(worn.undo.as_deref(), Some("undo.outfit"));
    let swapped = wear(&mut engine, &[skirt, shirt]);
    assert_eq!(outfit(&swapped), [skirt, shirt]);
    let back = engine.apply(Command::Undo).unwrap();
    assert_eq!(outfit(&back), [shirt, skirt]);
    assert_eq!(outfit(&engine.apply(Command::Undo).unwrap()), []);
    assert_eq!(
        outfit(&engine.apply(Command::Redo).unwrap()),
        [shirt, skirt]
    );
    // The same again is no step.
    let same = wear(&mut engine, &[shirt, skirt]);
    assert_eq!(same.revision, wear(&mut engine, &[shirt, skirt]).revision);
}

#[test]
fn an_outfit_is_two_designs_of_the_project_or_none() {
    let (mut engine, [shirt, skirt, dress]) = three();
    for bad in [
        vec![shirt],
        vec![shirt, shirt],
        vec![shirt, skirt, dress],
        vec![shirt, DesignId(999_999)],
    ] {
        let refused = engine.apply(Command::SetOutfit {
            designs: bad.clone(),
        });
        assert!(refused.is_err(), "{bad:?}");
    }
    wear(&mut engine, &[shirt, skirt]);
    assert_eq!(outfit(&wear(&mut engine, &[])), []);
}

#[test]
fn a_deleted_design_leaves_the_outfit_and_a_copy_is_not_in_it() {
    let (mut engine, [shirt, skirt, dress]) = three();
    wear(&mut engine, &[shirt, skirt]);
    let renamed = engine
        .apply(Command::RenameDesign {
            design: shirt,
            name: "Tee".into(),
        })
        .unwrap();
    assert_eq!(outfit(&renamed), [shirt, skirt]);
    let copied = engine
        .apply(Command::DuplicateDesign { design: shirt })
        .unwrap();
    assert_eq!(outfit(&copied), [shirt, skirt]);
    let other = engine
        .apply(Command::DeleteDesign { design: dress })
        .unwrap();
    assert_eq!(outfit(&other), [shirt, skirt]);
    let deleted = engine
        .apply(Command::DeleteDesign { design: skirt })
        .unwrap();
    assert_eq!(outfit(&deleted), []);
    assert_eq!(
        outfit(&engine.apply(Command::Undo).unwrap()),
        [shirt, skirt]
    );
}

/// One person wears the outfit: each garment of it is on the outer one's mannequin.
#[test]
fn the_garments_of_an_outfit_are_on_the_outer_ones_mannequin() {
    let (mut engine, [shirt, skirt, dress]) = three();
    let body = |engine: &mut Engine, design| show(engine, design).project.unwrap().mannequin;
    let (m, xl, s) = (
        body(&mut engine, shirt),
        body(&mut engine, skirt),
        body(&mut engine, dress),
    );
    assert_ne!(m, xl);
    wear(&mut engine, &[shirt, skirt]);
    assert_eq!(body(&mut engine, shirt), xl);
    assert_eq!(body(&mut engine, skirt), xl);
    assert_eq!(body(&mut engine, dress), s);
    wear(&mut engine, &[]);
    assert_eq!(body(&mut engine, shirt), m);
}

#[test]
fn the_file_keeps_the_outfit_and_refuses_a_damaged_one() {
    let (mut engine, [shirt, skirt, _]) = three();
    wear(&mut engine, &[skirt, shirt]);
    let bytes = engine.save().unwrap();
    let mut opened = Engine::new();
    assert_eq!(outfit(&opened.load(&bytes).unwrap()), [skirt, shirt]);

    let file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(file["version"], serde_json::json!(crate::FILE_VERSION));
    for bad in [
        serde_json::json!([shirt]),
        serde_json::json!([shirt, shirt]),
        serde_json::json!([shirt, 999_999]),
        serde_json::json!("shirt"),
    ] {
        let mut damaged = file.clone();
        damaged["project"]["outfit"] = bad.clone();
        let bytes = serde_json::to_vec(&damaged).unwrap();
        assert!(Engine::new().load(&bytes).is_err(), "{bad}");
    }
    // A file of an older version has no outfit.
    let mut old = file.clone();
    old["version"] = serde_json::json!(26);
    old["project"].as_object_mut().unwrap().remove("outfit");
    let bytes = serde_json::to_vec(&old).unwrap();
    assert_eq!(outfit(&Engine::new().load(&bytes).unwrap()), []);
}
