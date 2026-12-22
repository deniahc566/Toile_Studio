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
