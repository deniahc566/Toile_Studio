//! The collection (v2 ticket 12): the design on screen, the mannequin of each design and Undo.

use std::collections::BTreeMap;

use toile_avatar::Measurements;

use crate::design::{DesignNames, DesignSize, DesignSnapshot};
use crate::geometry::Point;
use crate::id::DesignId;
use crate::{Command, Engine, Snapshot};

fn names(design: &str) -> DesignNames {
    DesignNames {
        design: design.into(),
        fabric: "Cotton jersey".into(),
        pieces: BTreeMap::new(),
    }
}

fn size(size: &str) -> DesignSize {
    DesignSize::Chart {
        chart: "vn-women".into(),
        size: size.into(),
    }
}

fn add(engine: &mut Engine, template: &str, name: &str, at: &str) -> Snapshot {
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: size(at),
            options: BTreeMap::new(),
            names: names(name),
        })
        .unwrap()
}

fn new_project() -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Summer".into(),
        })
        .unwrap();
    engine
}

fn designs(snapshot: &Snapshot) -> &[DesignSnapshot] {
    &snapshot.project.as_ref().unwrap().designs
}

fn shown(snapshot: &Snapshot) -> Vec<String> {
    designs(snapshot)
        .iter()
        .filter(|d| d.shown)
        .map(|d| d.name.clone())
        .collect()
}

/// A T-shirt in size M, then a skirt in size S.
fn two() -> (Engine, DesignId, DesignId) {
    let mut engine = new_project();
    add(&mut engine, "t-shirt", "T-shirt", "M");
    let snapshot = add(&mut engine, "a-line-skirt", "Skirt", "S");
    let ids = (designs(&snapshot)[0].id, designs(&snapshot)[1].id);
    (engine, ids.0, ids.1)
}

fn show(engine: &mut Engine, design: DesignId) -> Snapshot {
    engine.apply(Command::ShowDesign { design }).unwrap()
}

/// The pieces, seams and trims of the snapshot are those of the design with `id`.
fn holds_only(engine: &Engine, id: DesignId) {
    let snapshot = engine.snapshot();
    let project = snapshot.project.as_ref().unwrap();
    let design = project.designs.iter().find(|d| d.id == id).unwrap();
    let pieces: Vec<_> = project.pieces.iter().map(|p| p.id).collect();
    assert_eq!(pieces, design.pieces);
    assert_eq!(project.piece_count, design.pieces.len());
    assert_eq!(engine.pieces().count(), design.pieces.len());
    let seams: Vec<_> = project.seams.iter().map(|s| s.id).collect();
    assert_eq!(seams, design.seams);
    for seam in engine.sewn_seams() {
        assert!(design.pieces.contains(&seam.a.piece) && design.pieces.contains(&seam.b.piece));
    }
    for trim in &project.trims {
        assert!(trim.pieces.iter().all(|p| design.pieces.contains(p)));
    }
}

#[test]
fn one_design_at_a_time_is_on_screen_and_showing_one_is_not_an_undo_step() {
    let (mut engine, shirt, skirt) = two();
    assert_eq!(shown(&engine.snapshot()), ["Skirt"], "the new design");
    holds_only(&engine, skirt);
    let all = engine.all_pieces().count();
    assert!(all > engine.pieces().count());

    let before = engine.snapshot();
    let at_shirt = show(&mut engine, shirt);
    assert_eq!(shown(&at_shirt), ["T-shirt"]);
    assert_eq!(at_shirt.undo, before.undo);
    assert!(at_shirt.revision > before.revision);
    holds_only(&engine, shirt);
    assert_eq!(engine.all_pieces().count(), all);
    assert!(
        engine
            .apply(Command::ShowDesign {
                design: DesignId(9999)
            })
            .is_err()
    );
    assert!(!engine.detaches_design(&Command::ShowDesign { design: skirt }));
}

#[test]
fn undo_and_redo_go_to_the_design_that_the_step_changed() {
    let (mut engine, shirt, skirt) = two();
    show(&mut engine, shirt);
    engine
        .apply(Command::SetDesignSize {
            design: shirt,
            size: size("L"),
            names: Default::default(),
        })
        .unwrap();
    show(&mut engine, skirt);
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(shown(&undone), ["T-shirt"]);
    show(&mut engine, skirt);
    let redone = engine.apply(Command::Redo).unwrap();
    assert_eq!(shown(&redone), ["T-shirt"]);
    // Undo of the skirt's addition: the T-shirt is what is left.
    engine.apply(Command::Undo).unwrap();
    let without = engine.apply(Command::Undo).unwrap();
    assert_eq!(designs(&without).len(), 1);
    assert_eq!(shown(&without), ["T-shirt"]);
    assert_eq!(shown(&engine.apply(Command::Redo).unwrap()), ["Skirt"]);
}

#[test]
fn each_design_is_on_the_mannequin_of_its_size_until_the_user_sets_one() {
    let (mut engine, shirt, skirt) = two();
    let body = |size: &str| {
        crate::template::size_chart("vn-women")
            .unwrap()
            .measurements(size)
            .unwrap()
    };
    assert_eq!(engine.mannequin(), body("S"));
    assert_eq!(
        show(&mut engine, shirt).project.unwrap().mannequin,
        body("M")
    );
    show(&mut engine, skirt);
    let own = Measurements {
        height: 168.0,
        ..body("M")
    };
    engine
        .apply(Command::SetMannequin { mannequin: own })
        .unwrap();
    assert_eq!(engine.mannequin(), own);
    show(&mut engine, shirt);
    assert_eq!(engine.mannequin(), own, "every design");
}

#[test]
fn a_piece_drawn_beside_a_design_goes_into_it_when_the_next_one_is_added() {
    let mut engine = new_project();
    let triangle = vec![
        Point::new(0.0, 0.0),
        Point::new(100.0, 0.0),
        Point::new(0.0, 100.0),
    ];
    engine
        .apply(Command::AddPiece {
            points: triangle.clone(),
            name: "Pocket".into(),
        })
        .unwrap();
    // A project of drawn pieces, then a template: the drawn pieces are a design of their own.
    let added = add(&mut engine, "t-shirt", "T-shirt", "M");
    let names: Vec<_> = designs(&added).iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["Summer", "T-shirt"]);
    assert_eq!(designs(&added)[0].pieces.len(), 1);
    assert!(!designs(&added)[0].live);
    holds_only(&engine, designs(&added)[1].id);
    // A piece drawn beside the design that follows its template shows with every design.
    let drawn = engine
        .apply(Command::AddPiece {
            points: triangle.clone(),
            name: "Patch".into(),
        })
        .unwrap();
    let patch = drawn.project.unwrap().pieces.last().unwrap().id;
    show(&mut engine, designs(&added)[0].id);
    assert!(engine.is_shown(patch));
    // On a design that follows no template, a new piece is its piece.
    let drawn = engine
        .apply(Command::AddPiece {
            points: triangle,
            name: "Loop".into(),
        })
        .unwrap();
    let tab = drawn.project.as_ref().unwrap().pieces.last().unwrap().id;
    assert!(designs(&drawn)[0].pieces.contains(&tab));
    show(&mut engine, designs(&added)[1].id);
    assert!(!engine.is_shown(tab));
    assert!(engine.is_shown(patch));
    // A second design of a name takes a number.
    let again = add(&mut engine, "t-shirt", "T-shirt", "S");
    assert_eq!(designs(&again).last().unwrap().name, "T-shirt 2");
    assert!(
        !engine.is_shown(patch),
        "it went to the design it was drawn beside"
    );
}

#[test]
fn the_file_keeps_the_design_on_screen() {
    let (mut engine, shirt, _) = two();
    show(&mut engine, shirt);
    let saved = engine.save().unwrap();
    let mut copy = Engine::new();
    let opened = copy.load(&saved).unwrap();
    assert_eq!(shown(&opened), ["T-shirt"]);
    holds_only(&copy, shirt);
}

/// The designs of the snapshot as (name, shown, live, pieces).
fn list(snapshot: &Snapshot) -> Vec<(String, bool, bool, usize)> {
    designs(snapshot)
        .iter()
        .map(|d| (d.name.clone(), d.shown, d.live, d.pieces.len()))
        .collect()
}

fn item(name: &str, shown: bool, live: bool, pieces: usize) -> (String, bool, bool, usize) {
    (name.into(), shown, live, pieces)
}

#[test]
fn a_duplicated_design_is_a_variant_with_its_own_pieces_seams_and_colorways() {
    let mut engine = new_project();
    let added = add(&mut engine, "t-shirt", "T-shirt", "M");
    let shirt = designs(&added)[0].id;
    engine
        .apply(Command::AddColorway {
            name: "Colorway".into(),
        })
        .unwrap();
    let before = engine.snapshot();
    let original = before.project.as_ref().unwrap();

    let copied = engine
        .apply(Command::DuplicateDesign { design: shirt })
        .unwrap();
    assert_eq!(copied.undo.as_deref(), Some("undo.duplicateDesign"));
    assert_eq!(
        list(&copied),
        [
            item("T-shirt", false, true, 6),
            item("T-shirt 2", true, true, 6)
        ]
    );
    let project = copied.project.as_ref().unwrap();
    let copy = &designs(&copied)[1];
    holds_only(&engine, copy.id);
    assert_eq!(project.seams.len(), original.seams.len());
    for (a, b) in original.seams.iter().zip(&project.seams) {
        assert!(a.id != b.id && a.number != b.number);
        assert!((a.difference - b.difference).abs() < 1.0e-9);
    }
    for (a, b) in original.pieces.iter().zip(&project.pieces) {
        assert_eq!(
            (&a.name, &a.fabric, &a.placement),
            (&b.name, &b.fabric, &b.placement)
        );
        assert_ne!(a.id, b.id);
    }
    let names = |d: &DesignSnapshot| -> Vec<(String, bool)> {
        d.colorways
            .iter()
            .map(|c| (c.name.clone(), c.active))
            .collect()
    };
    assert_eq!(names(copy), names(&designs(&copied)[0]));
    assert_ne!(copy.colorways[0].id, designs(&copied)[0].colorways[0].id);
    assert!(
        copy.colorways[1]
            .pieces
            .iter()
            .all(|e| copy.pieces.contains(&e.piece))
    );
    // The copy follows its template, apart from the original.
    engine
        .apply(Command::SetDesignSize {
            design: copy.id,
            size: size("L"),
            names: Default::default(),
        })
        .unwrap();
    assert!(designs(&engine.snapshot()).iter().all(|d| d.live));
    // The next one takes the next number.
    let third = engine
        .apply(Command::DuplicateDesign { design: copy.id })
        .unwrap();
    assert_eq!(designs(&third)[2].name, "T-shirt 3");
    // The file has it all.
    let saved = engine.save().unwrap();
    let mut reopened = Engine::new();
    reopened.load(&saved).unwrap();
    assert_eq!(list(&reopened.snapshot()), list(&engine.snapshot()));

    // One step each.
    for _ in 0..3 {
        engine.apply(Command::Undo).unwrap();
    }
    assert_eq!(engine.snapshot().project, before.project);
}

#[test]
fn rename_move_and_delete_are_one_step_each_and_undo_brings_a_design_back() {
    let (mut engine, shirt, skirt) = two();
    let before = engine.snapshot();
    let renamed = engine
        .apply(Command::RenameDesign {
            design: shirt,
            name: " Tee ".into(),
        })
        .unwrap();
    assert_eq!(renamed.undo.as_deref(), Some("undo.renameDesign"));
    assert_eq!(designs(&renamed)[0].name, "Tee");
    assert_eq!(shown(&renamed), ["Skirt"]);
    let same = engine
        .apply(Command::RenameDesign {
            design: shirt,
            name: "Tee".into(),
        })
        .unwrap();
    assert_eq!(same.revision, renamed.revision);

    let moved = engine
        .apply(Command::MoveDesign {
            design: skirt,
            to: 0,
        })
        .unwrap();
    assert_eq!(moved.undo.as_deref(), Some("undo.moveDesign"));
    let order: Vec<_> = designs(&moved).iter().map(|d| d.id).collect();
    assert_eq!(order, [skirt, shirt]);
    assert_eq!(shown(&moved), ["Skirt"]);

    // Deleting a design asks no question, and keeps the other live.
    let delete = Command::DeleteDesign { design: skirt };
    assert!(!engine.detaches_design(&delete));
    engine
        .apply(Command::AddColorway {
            name: "Colorway".into(),
        })
        .unwrap();
    let with = engine.snapshot();
    let deleted = engine.apply(delete).unwrap();
    assert_eq!(deleted.undo.as_deref(), Some("undo.deleteDesign"));
    assert_eq!(list(&deleted), [item("Tee", true, true, 6)]);
    assert_eq!(engine.all_pieces().count(), 6);
    holds_only(&engine, shirt);

    // Undo shows the design that came back, as it was.
    let back = engine.apply(Command::Undo).unwrap();
    assert_eq!(back.project, with.project);
    assert_eq!(shown(&engine.apply(Command::Redo).unwrap()), ["Tee"]);
    for _ in 0..4 {
        engine.apply(Command::Undo).unwrap();
    }
    assert_eq!(engine.snapshot().project, before.project);
}

#[test]
fn each_design_has_its_colorways() {
    let (mut engine, shirt, skirt) = two();
    let add = || Command::AddColorway {
        name: "Colorway".into(),
    };
    let skirt_two = engine.apply(add()).unwrap();
    assert_eq!(designs(&skirt_two)[1].colorways.len(), 2);
    assert!(designs(&skirt_two)[0].colorways.is_empty());
    assert_eq!(skirt_two.project.as_ref().unwrap().colorways.len(), 2);
    let shown_shirt = show(&mut engine, shirt);
    assert!(shown_shirt.project.unwrap().colorways.is_empty());
    let shirt_two = engine.apply(add()).unwrap();
    // Each design counts its own colorways.
    assert_eq!(
        designs(&shirt_two)[0].colorways[0].name,
        designs(&shirt_two)[1].colorways[0].name
    );
    let skirt_first = designs(&shirt_two)[1].colorways[0].id;
    let fabric = engine
        .apply(Command::AddFabric {
            preset: "denim".into(),
            name: "Denim".into(),
            pieces: engine.pieces().map(crate::Piece::id).collect(),
        })
        .unwrap()
        .project
        .unwrap()
        .fabrics
        .last()
        .unwrap()
        .id;
    // A switch in the hidden design changes its pieces only.
    show(&mut engine, skirt);
    engine
        .apply(Command::SetColorway {
            colorway: skirt_first,
        })
        .unwrap();
    show(&mut engine, shirt);
    assert!(engine.pieces().all(|p| p.fabric() == Some(fabric)));
    let snapshot = engine.snapshot();
    let shirt_colorways = &designs(&snapshot)[0].colorways;
    assert!(
        shirt_colorways[1]
            .pieces
            .iter()
            .all(|e| e.fabric == Some(fabric))
    );
    assert!(
        shirt_colorways[0]
            .pieces
            .iter()
            .all(|e| e.fabric != Some(fabric))
    );
}

/// A version 18 file: two detached designs of one piece each and a loose piece, with the
/// project's colorways.
const VERSION_18_TWO_DESIGNS: &str = r#"{
  "format": "toile",
  "version": 18,
  "nextId": 40,
  "project": {
    "name": "Summer",
    "pieces": [
      { "id": 1, "name": "Front", "points": { "2": { "x": 0.0, "y": 0.0 }, "3": { "x": 100.0, "y": 0.0 }, "4": { "x": 100.0, "y": 100.0 } }, "outline": [{ "start": 2, "curve": { "type": "line" } }, { "start": 3, "curve": { "type": "line" } }, { "start": 4, "curve": { "type": "line" } }] },
      { "id": 5, "name": "Skirt", "points": { "6": { "x": 200.0, "y": 0.0 }, "7": { "x": 300.0, "y": 0.0 }, "8": { "x": 300.0, "y": 100.0 } }, "outline": [{ "start": 6, "curve": { "type": "line" } }, { "start": 7, "curve": { "type": "line" } }, { "start": 8, "curve": { "type": "line" } }] },
      { "id": 9, "name": "Loose", "points": { "10": { "x": 400.0, "y": 0.0 }, "11": { "x": 500.0, "y": 0.0 }, "12": { "x": 500.0, "y": 100.0 } }, "outline": [{ "start": 10, "curve": { "type": "line" } }, { "start": 11, "curve": { "type": "line" } }, { "start": 12, "curve": { "type": "line" } }] }
    ],
    "seams": [],
    "designs": [
      { "id": 13, "name": "Top", "pieces": [{ "piece": 1 }], "seams": [] },
      { "id": 14, "name": "Skirt", "pieces": [{ "piece": 5 }], "seams": [] }
    ],
    "colorways": [
      { "id": 15, "name": "Navy", "pieces": [{ "piece": 1 }, { "piece": 5 }, { "piece": 9 }] },
      { "id": 16, "name": "Sand", "pieces": [{ "piece": 1 }, { "piece": 5 }, { "piece": 9 }] }
    ],
    "colorway": 16
  }
}"#;

#[test]
fn a_version_18_file_opens_with_its_colorways_on_each_design() {
    let mut engine = Engine::new();
    let opened = engine.load(VERSION_18_TWO_DESIGNS.as_bytes()).unwrap();
    let designs = designs(&opened);
    let of = |i: usize| -> Vec<(u64, &str, bool, Vec<u64>)> {
        designs[i]
            .colorways
            .iter()
            .map(|c| {
                let pieces = c.pieces.iter().map(|e| e.piece.0).collect();
                (c.id.0, c.name.as_str(), c.active, pieces)
            })
            .collect()
    };
    assert_eq!(
        of(0),
        [
            (15, "Navy", false, vec![1, 9]),
            (16, "Sand", true, vec![1, 9])
        ]
    );
    assert_eq!(
        of(1),
        [
            (40, "Navy", false, vec![5, 9]),
            (41, "Sand", true, vec![5, 9])
        ]
    );
    // The newest design is on screen; no `shown` in the old file.
    assert_eq!(shown(&opened), ["Skirt"]);
    let saved: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
    assert_eq!(saved["version"], crate::FILE_VERSION);
    assert_eq!(saved["nextId"], 42);
    assert_eq!(saved["shown"], 14);
    assert!(saved["project"].get("colorways").is_none());
    assert_eq!(saved["project"]["designs"][0]["colorway"], 16);
}

#[test]
fn a_version_18_project_without_designs_keeps_its_colorways() {
    let file = r#"{ "format": "toile", "version": 18, "nextId": 20, "project": { "name": "Blank",
        "pieces": [], "colorways": [{ "id": 3, "name": "Navy", "pieces": [] }], "colorway": 3 } }"#;
    let mut engine = Engine::new();
    let opened = engine.load(file.as_bytes()).unwrap();
    assert_eq!(opened.project.unwrap().colorways.len(), 1);
    let saved: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
    assert_eq!(saved["project"]["colorway"], 3);
    assert!(saved.get("shown").is_none());
}

#[test]
fn the_handles_and_the_places_on_the_garment_are_those_of_the_design_on_screen() {
    let (mut engine, tee, skirt) = two();
    let of = |engine: &Engine| -> Vec<DesignId> {
        let mut ids: Vec<DesignId> = engine
            .design_handles()
            .iter()
            .map(|h| h.design)
            .chain(engine.design_places().iter().map(|p| p.design))
            .collect();
        ids.dedup();
        ids
    };
    assert_eq!(of(&engine), vec![skirt]);
    show(&mut engine, tee);
    assert_eq!(of(&engine), vec![tee]);
}
