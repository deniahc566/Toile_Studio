//! The design model (v2 ticket 01): a design made from the T-shirt template, its remakes as one
//! undo step, the edits that detach it, and the project file (version 14 and its migration).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::*;
use crate::{Command, Engine, LoadError, Snapshot};

fn names() -> DesignNames {
    DesignNames {
        design: "T-shirt".into(),
        fabric: "Cotton jersey".into(),
        pieces: BTreeMap::from([
            ("back".into(), "Back".into()),
            ("front".into(), "Front".into()),
            ("sleeveLeft".into(), "Left sleeve".into()),
            ("sleeveRight".into(), "Right sleeve".into()),
        ]),
    }
}

fn size(size: &str) -> DesignSize {
    DesignSize::Chart {
        chart: "vn-women".into(),
        size: size.into(),
    }
}

fn add_t_shirt(engine: &mut Engine, at: &str) -> Snapshot {
    engine
        .apply(Command::AddDesign {
            template: "t-shirt".into(),
            size: size(at),
            options: BTreeMap::new(),
            names: names(),
        })
        .unwrap()
}

/// An engine with a new project and a T-shirt in size M.
fn t_shirt() -> (Engine, DesignId) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let snapshot = add_t_shirt(&mut engine, "M");
    let id = design(&snapshot).id;
    (engine, id)
}

fn design(snapshot: &Snapshot) -> &DesignSnapshot {
    &snapshot.project.as_ref().unwrap().designs[0]
}

fn option(engine: &mut Engine, design: DesignId, name: &str, value: OptionValue) -> Snapshot {
    engine
        .apply(Command::SetDesignOption {
            design,
            option: name.into(),
            value: Some(value),
        })
        .unwrap()
}

fn choice(text: &str) -> OptionValue {
    OptionValue::Choice(text.into())
}

/// The value of a number option in the snapshot.
fn number(snapshot: &Snapshot, name: &str) -> f64 {
    let option = design(snapshot)
        .options
        .iter()
        .find(|o| o.name == name)
        .unwrap();
    match option.kind {
        crate::template::ResolvedOptionKind::Number { value, .. } => value,
        _ => panic!("{name} is a choice"),
    }
}

/// A size of the full piece named `name`, mm.
fn piece_size(snapshot: &Snapshot, name: &str) -> (f64, f64) {
    let project = snapshot.project.as_ref().unwrap();
    let piece = project.pieces.iter().find(|p| p.name == name).unwrap();
    (piece.width, piece.height)
}

fn width(snapshot: &Snapshot, name: &str) -> f64 {
    piece_size(snapshot, name).0
}

fn area(snapshot: &Snapshot, name: &str) -> f64 {
    let project = snapshot.project.as_ref().unwrap();
    project.pieces.iter().find(|p| p.name == name).unwrap().area
}

/// The start and the end of each side of a seam, as it is sewn (side B from its start), mm.
fn ends(engine: &Engine, seam: &Seam) -> [(Point, Point); 2] {
    let a = engine.span(&seam.a).unwrap();
    let b = engine.span(&seam.b).unwrap();
    let (b0, b1) = (b.at_length(0.0).0, b.at_length(b.length).0);
    [
        (a.at_length(0.0).0, a.at_length(a.length).0),
        if seam.reversed { (b0, b1) } else { (b1, b0) },
    ]
}

#[test]
fn a_t_shirt_design_is_its_pieces_seams_fabric_and_placements() {
    let (engine, _) = t_shirt();
    let snapshot = engine.snapshot();
    let project = snapshot.project.as_ref().unwrap();
    let names: Vec<&str> = project.pieces.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Back", "Front", "Left sleeve", "Right sleeve"]);
    let design = design(&snapshot);
    assert!(design.live);
    assert_eq!(design.template.as_deref(), Some("t-shirt"));
    assert_eq!(design.pieces.len(), 4);
    assert_eq!(design.seams.len(), 8);
    assert_eq!(snapshot.undo.as_deref(), Some("undo.addDesign"));
    // The template's fabric, on every piece.
    assert_eq!(project.fabrics.len(), 1);
    assert_eq!(project.fabrics[0].preset.as_deref(), Some("cotton-jersey"));
    assert_eq!(project.fabrics[0].name, "Cotton jersey");
    assert!(project.pieces.iter().all(|p| p.fabric == design.fabric));
    // Placed on the avatar; the front and back on the fold.
    let points: Vec<&str> = project
        .pieces
        .iter()
        .map(|p| p.placement.as_ref().unwrap().point.as_str())
        .collect();
    assert_eq!(
        points,
        ["torso-back", "torso-front", "arm-left", "arm-right"]
    );
    assert!(project.pieces[0].fold.is_some() && project.pieces[1].fold.is_some());
    // The mannequin is size M.
    let m = size_chart("vn-women").unwrap().measurements("M").unwrap();
    assert_eq!(project.mannequin, m);
    // Options: every option of the template with its default.
    let options: Vec<&str> = design.options.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(options, ["fit", "length", "sleeve", "sleeveLength"]);
    assert!(design.options.iter().all(|o| !o.set));
}

#[test]
fn the_seams_of_the_t_shirt_sew_sides_of_equal_length_end_to_end() {
    for at in ["S", "M", "L", "XL"] {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "T".into() })
            .unwrap();
        add_t_shirt(&mut engine, at);
        assert_eq!(engine.seams().len(), 8);
        // The mirrors of the shoulder and side seams sew the other side of the body.
        assert_eq!(engine.mirror_seams().len(), 2);
        for seam in engine.seams() {
            let a = engine.span(&seam.a).unwrap().length;
            let b = engine.span(&seam.b).unwrap().length;
            let folded = |p: PieceId| engine.piece(p).unwrap().fold().is_some();
            let sleeve_cap = folded(seam.a.piece) != folded(seam.b.piece);
            if sleeve_cap {
                // The cap is longer than its half of the armhole: the ease.
                assert!(
                    (0.0..=10.0).contains(&(a - b)),
                    "{at} S{}: {a} {b}",
                    seam.number
                );
            } else {
                assert!((a - b).abs() < 1.0, "{at} S{}: {a} {b}", seam.number);
            }
            // Each seam of the T-shirt sews two sides that run down the body (neck to shoulder,
            // armhole to hem, cap top to underarm) or both up: start to start.
            let [(a0, a1), (b0, b1)] = ends(&engine, seam);
            assert!(
                (a1.y - a0.y).signum() == (b1.y - b0.y).signum(),
                "{at} S{}: {a0:?} → {a1:?}, {b0:?} → {b1:?}",
                seam.number
            );
            // The shoulder and side seams: their two ends at the same height of the pattern.
            if !sleeve_cap && seam.a.piece != seam.b.piece {
                let [(a0, a1), (b0, b1)] = ends(&engine, seam);
                assert!((a0.y - b0.y).abs() < 1e-6 && (a1.y - b1.y).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn a_change_of_the_recipe_makes_the_pieces_again_in_one_undo_step() {
    let (mut engine, id) = t_shirt();
    let before = engine.snapshot();
    let pieces_before: Vec<Piece> = engine.pieces().cloned().collect();
    let seams_before = engine.seams().to_vec();
    let m_width = width(&before, "Front");

    let larger = engine
        .apply(Command::SetDesignSize {
            design: id,
            size: size("XL"),
        })
        .unwrap();
    assert_eq!(larger.undo.as_deref(), Some("undo.changeDesignSize"));
    assert!(width(&larger, "Front") > m_width + 30.0);
    let xl = size_chart("vn-women").unwrap().measurements("XL").unwrap();
    assert_eq!(larger.project.as_ref().unwrap().mannequin, xl);
    // The same pieces and seams (IDs, names, tags), made again.
    let ids = |s: &Snapshot| -> Vec<PieceId> {
        s.project
            .as_ref()
            .unwrap()
            .pieces
            .iter()
            .map(|p| p.id)
            .collect()
    };
    assert_eq!(ids(&larger), ids(&before));
    let tags: Vec<(SeamId, u32)> = engine.seams().iter().map(|s| (s.id, s.number)).collect();
    let tags_before: Vec<(SeamId, u32)> = seams_before.iter().map(|s| (s.id, s.number)).collect();
    assert_eq!(tags, tags_before);
    // Laid out from the same top-left corner.
    let corner = bounds(engine.pieces()).unwrap().min;
    assert!(corner.distance(bounds(pieces_before.iter()).unwrap().min) < 1e-6);

    // Undo: size M again, the same pieces as before; redo: XL.
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(undone.project, before.project);
    assert_eq!(engine.pieces().cloned().collect::<Vec<_>>(), pieces_before);
    let redone = engine.apply(Command::Redo).unwrap();
    assert_eq!(redone.project, larger.project);

    // The same size again: no change, no undo step.
    let same = engine
        .apply(Command::SetDesignSize {
            design: id,
            size: size("XL"),
        })
        .unwrap();
    assert_eq!(same.revision, redone.revision);
}

#[test]
fn the_body_kind_of_a_design_is_one_undo_step_and_drafts_the_pieces_for_the_man() {
    let (mut engine, id) = t_shirt();
    let woman = engine.snapshot();
    let man = engine
        .apply(Command::SetDesignSize {
            design: id,
            size: DesignSize::Chart {
                chart: "vn-men".into(),
                size: "M".into(),
            },
        })
        .unwrap();
    assert_eq!(man.undo.as_deref(), Some("undo.changeDesignSize"));
    let body = size_chart("vn-men").unwrap().measurements("M").unwrap();
    assert_eq!(man.project.as_ref().unwrap().mannequin, body);
    // The men's M has a larger chest than the women's M: a wider front.
    assert!(width(&man, "Front") > width(&woman, "Front") + 5.0);
    // Undo: the woman's body and pieces; redo: the man's.
    assert_eq!(engine.apply(Command::Undo).unwrap().project, woman.project);
    assert_eq!(engine.apply(Command::Redo).unwrap().project, man.project);
    // A man's own measurements (kind male) keep the kind in the design.
    let own = engine
        .apply(Command::SetDesignSize {
            design: id,
            size: DesignSize::Body {
                measurements: toile_avatar::Measurements {
                    height: 180.0,
                    ..body
                },
            },
        })
        .unwrap();
    let DesignSize::Body { measurements } = design(&own).size.clone().unwrap() else {
        panic!("a body")
    };
    assert_eq!(measurements.kind, toile_avatar::BodyKind::Male);
}

#[test]
fn options_change_the_pieces_and_a_value_the_template_does_not_take_is_refused() {
    let (mut engine, id) = t_shirt();
    let regular = engine.snapshot();
    let loose = option(&mut engine, id, "fit", choice("loose"));
    assert_eq!(loose.undo.as_deref(), Some("undo.changeDesignOption"));
    assert!(area(&loose, "Front") > area(&regular, "Front") + 5000.0);
    let longer = option(&mut engine, id, "length", OptionValue::Number(70.0));
    assert_eq!(number(&longer, "length"), 70.0);
    let grown = piece_size(&longer, "Front").1 - piece_size(&loose, "Front").1;
    assert!(
        (grown - (700.0 - number(&loose, "length") * 10.0)).abs() < 1e-6,
        "{grown}"
    );
    // A short sleeve 25 cm long, then long sleeves: the length goes back to the long sleeve's
    // default (the arm length), as the template's range for long sleeves starts at 40 cm.
    option(&mut engine, id, "sleeveLength", OptionValue::Number(25.0));
    let long = option(&mut engine, id, "sleeve", choice("long"));
    let arm = size_chart("vn-women").unwrap().measurements("M").unwrap();
    assert_eq!(number(&long, "sleeveLength"), arm.arm_length);
    let sleeve = piece_size(&long, "Left sleeve").1;
    assert!(sleeve > arm.arm_length * 10.0 - 1.0, "{sleeve}");
    // Out of range, an unknown option, a choice that is not one: refused, nothing changes.
    for (name, value) in [
        ("length", OptionValue::Number(200.0)),
        ("collar", choice("round")),
        ("fit", choice("baggy")),
    ] {
        let error = engine
            .apply(Command::SetDesignOption {
                design: id,
                option: name.into(),
                value: Some(value),
            })
            .unwrap_err();
        assert_eq!(error, CommandError::DesignOptionNotValid(name.into()));
    }
    assert_eq!(engine.snapshot(), long);
    // Back to the default: `value: None`.
    let back = engine
        .apply(Command::SetDesignOption {
            design: id,
            option: "fit".into(),
            value: None,
        })
        .unwrap();
    assert!(area(&back, "Front") < area(&long, "Front") - 5000.0);
    assert!(
        !design(&back)
            .options
            .iter()
            .find(|o| o.name == "fit")
            .unwrap()
            .set
    );
    // Undo goes back one option at a time.
    engine.apply(Command::Undo).unwrap();
    assert_eq!(engine.snapshot().project, long.project);
}

#[test]
fn a_remake_keeps_what_the_user_set_on_a_piece() {
    let (mut engine, id) = t_shirt();
    let front = engine.snapshot().project.unwrap().pieces[1].id;
    let mut placement = crate::Placement::at("torso-front");
    placement.offset = 45.0;
    engine
        .apply(Command::SetPlacement {
            piece: front,
            placement: placement.clone(),
        })
        .unwrap();
    engine
        .apply(Command::RenamePiece {
            piece: front,
            name: "Front panel".into(),
        })
        .unwrap();
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![front],
            length: 15.0,
        })
        .unwrap();
    // A move of the whole piece does not detach.
    let points: Vec<PointId> = engine
        .piece(front)
        .unwrap()
        .outline()
        .iter()
        .map(|s| s.start)
        .collect();
    let moved = engine
        .apply(Command::MovePoints {
            points,
            delta: Point::new(30.0, -12.0),
        })
        .unwrap();
    assert!(design(&moved).live);
    let snapshot = option(&mut engine, id, "fit", choice("fitted"));
    assert!(design(&snapshot).live);
    let piece = engine.piece(front).unwrap();
    assert_eq!(piece.name(), "Front panel");
    assert_eq!(piece.placement(), Some(&placement));
    assert_eq!(piece.mesh_edge_length(), 15.0);
}

#[test]
fn a_remake_keeps_the_print_and_the_logo_of_a_piece() {
    // v2 ticket 11 on a design of v2 ticket 01: a change of the size makes the pieces again; the
    // print stays on its piece and the logo on its piece, at its place from the top middle.
    let (mut engine, id) = t_shirt();
    let front = engine.snapshot().project.unwrap().pieces[1].id;
    let add = |usage| Command::AddImage {
        name: "Flowers".into(),
        bytes: crate::image::ImageBytes::new(crate::image::tests::png(256, 128, 10)),
        usage,
        pieces: vec![front],
    };
    let snapshot = engine.apply(add(crate::print::ImageUsage::Print)).unwrap();
    let print = snapshot.project.as_ref().unwrap().prints[0].id;
    let snapshot = engine.apply(add(crate::print::ImageUsage::Logo)).unwrap();
    let logo = snapshot.project.as_ref().unwrap().logos[0].clone();
    let snapshot = engine
        .apply(Command::SetDesignSize {
            design: id,
            size: size("L"),
        })
        .unwrap();
    assert!(design(&snapshot).live);
    let project = snapshot.project.as_ref().unwrap();
    let piece = project.pieces.iter().find(|p| p.id == front).unwrap();
    assert_eq!(piece.print, Some(print));
    assert_eq!(project.logos.len(), 1);
    assert_eq!(project.logos[0].piece, front);
    assert_eq!((project.logos[0].x, project.logos[0].y), (logo.x, logo.y));
}

#[test]
fn an_edit_that_a_remake_would_undo_detaches_the_design_in_the_same_step() {
    let (mut engine, id) = t_shirt();
    let front = engine.snapshot().project.unwrap().pieces[1].id;
    let point = engine.piece(front).unwrap().outline()[1].start;
    let moved = engine
        .apply(Command::MovePoints {
            points: vec![point],
            delta: Point::new(5.0, 0.0),
        })
        .unwrap();
    assert!(!design(&moved).live);
    assert!(design(&moved).options.is_empty());
    assert_eq!(moved.undo.as_deref(), Some("undo.movePoint"));
    let error = engine
        .apply(Command::SetDesignSize {
            design: id,
            size: size("L"),
        })
        .unwrap_err();
    assert_eq!(error, CommandError::DesignDetached);
    // Undo: the point back and the design live again.
    let undone = engine.apply(Command::Undo).unwrap();
    assert!(design(&undone).live);

    // A seam deleted or flipped detaches it too.
    let seam = engine.seams()[0].id;
    let flipped = engine.apply(Command::FlipSeam { seam }).unwrap();
    assert!(!design(&flipped).live);
    engine.apply(Command::Undo).unwrap();
    // Deleting a piece detaches it; deleting them all deletes it.
    let pieces: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
    let one = engine
        .apply(Command::DeletePieces {
            pieces: vec![pieces[3]],
        })
        .unwrap();
    assert!(!design(&one).live);
    assert_eq!(design(&one).pieces.len(), 3);
    assert_eq!(design(&one).seams.len(), 5);
    let all = engine
        .apply(Command::DeletePieces {
            pieces: pieces[..3].to_vec(),
        })
        .unwrap();
    assert!(all.project.unwrap().designs.is_empty());
    // A design that does not exist.
    assert_eq!(
        engine
            .apply(Command::SetDesignSize {
                design: DesignId(9999),
                size: size("L"),
            })
            .unwrap_err(),
        CommandError::DesignNotFound(DesignId(9999))
    );
}

#[test]
fn a_new_design_goes_to_the_right_of_the_pieces_and_takes_the_fabric_of_its_preset() {
    let (mut engine, _) = t_shirt();
    let right = bounds(engine.pieces()).unwrap().max.x;
    let second = add_t_shirt(&mut engine, "S");
    let project = second.project.as_ref().unwrap();
    assert_eq!(project.designs.len(), 2);
    assert_eq!(project.fabrics.len(), 1, "the jersey of the first design");
    let left = bounds(engine.pieces().skip(4)).unwrap().min.x;
    assert!(
        (left - right - NEW_DESIGN_GAP).abs() < 1e-6,
        "{left} {right}"
    );
    // Errors: a template or a size that does not exist.
    for (template, at, error) in [
        (
            "coat",
            size("M"),
            CommandError::TemplateNotFound("coat".into()),
        ),
        (
            "t-shirt",
            size("XXL"),
            CommandError::SizeNotFound("vn-women XXL".into()),
        ),
    ] {
        let got = engine
            .apply(Command::AddDesign {
                template: template.into(),
                size: at,
                options: BTreeMap::new(),
                names: names(),
            })
            .unwrap_err();
        assert_eq!(got, error);
    }
}

#[test]
fn a_design_saves_its_recipe_and_opens_again() {
    let (mut engine, id) = t_shirt();
    option(&mut engine, id, "fit", choice("loose"));
    option(&mut engine, id, "length", OptionValue::Number(62.0));
    let bytes = engine.save().unwrap();
    let file: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(file["version"], json!(crate::FILE_VERSION));
    let saved = &file["project"]["designs"][0];
    assert_eq!(saved["id"], json!(id.0));
    assert_eq!(saved["name"], json!("T-shirt"));
    assert_eq!(
        saved["recipe"],
        json!({
            "template": "t-shirt",
            "templateVersion": 1,
            "size": { "type": "chart", "chart": "vn-women", "size": "M" },
            "options": { "fit": "loose", "length": 62.0 },
            "fabric": engine.fabrics()[0].id.0
        })
    );
    assert_eq!(saved["pieces"][1]["key"], json!("front"));
    assert!(saved.get("detached").is_none());
    let mut again = Engine::new();
    let opened = again.load(&bytes).unwrap();
    let (a, b) = (opened.project.unwrap(), engine.snapshot().project.unwrap());
    assert_eq!(a.designs, b.designs);
    // The positions within the rounding of the JSON numbers.
    for (p, q) in a.pieces.iter().zip(&b.pieces) {
        for (u, v) in p.points.iter().zip(&q.points) {
            assert!(u.id == v.id && (u.x - v.x).abs() < 1e-9 && (u.y - v.y).abs() < 1e-9);
        }
    }
    // The recipe still makes the pieces: the same pieces as a remake in the first engine.
    let size_l = Command::SetDesignSize {
        design: id,
        size: size("L"),
    };
    engine.apply(size_l.clone()).unwrap();
    again.apply(size_l).unwrap();
    let shapes = |e: &Engine| -> Vec<Vec<Point>> {
        e.pieces()
            .map(|p| {
                p.outline()
                    .iter()
                    .map(|s| p.point(s.start).unwrap())
                    .collect()
            })
            .collect()
    };
    for (p, q) in shapes(&again)
        .iter()
        .flatten()
        .zip(shapes(&engine).iter().flatten())
    {
        assert!(p.distance(*q) < 1e-9);
    }

    // A design of a template that this engine does not have opens detached.
    let unknown = String::from_utf8(bytes.clone())
        .unwrap()
        .replace("\"template\": \"t-shirt\"", "\"template\": \"coat\"");
    let opened = Engine::new().load(unknown.as_bytes()).unwrap();
    assert!(!design(&opened).live);
    // Damaged: a design with a piece that does not exist, a piece in two designs.
    let mut missing = file.clone();
    missing["project"]["designs"][0]["pieces"][0]["piece"] = json!(999_999);
    let text = serde_json::to_vec(&missing).unwrap();
    assert!(matches!(
        Engine::new().load(&text),
        Err(LoadError::Damaged(_))
    ));
    let mut twice = file.clone();
    let copy = json!({ "id": 999_998, "name": "Copy", "pieces": [file["project"]["designs"][0]["pieces"][0]] });
    twice["project"]["designs"]
        .as_array_mut()
        .unwrap()
        .push(copy);
    let text = serde_json::to_vec(&twice).unwrap();
    assert!(matches!(
        Engine::new().load(&text),
        Err(LoadError::Damaged(_))
    ));
}

/// A version 13 file: two pieces sewn at one seam, no designs.
const VERSION_13: &str = r#"{
  "format": "toile",
  "version": 13,
  "nextId": 12,
  "project": {
    "name": "Bodice",
    "pieces": [
      {
        "id": 1, "name": "Front",
        "points": { "2": { "x": 0.0, "y": 0.0 }, "3": { "x": 100.0, "y": 0.0 }, "4": { "x": 100.0, "y": 200.0 }, "5": { "x": 0.0, "y": 200.0 } },
        "outline": [{ "start": 2, "curve": { "type": "line" } }, { "start": 3, "curve": { "type": "line" } }, { "start": 4, "curve": { "type": "line" } }, { "start": 5, "curve": { "type": "line" } }]
      },
      {
        "id": 6, "name": "Back",
        "points": { "7": { "x": 200.0, "y": 0.0 }, "8": { "x": 300.0, "y": 0.0 }, "9": { "x": 300.0, "y": 200.0 }, "10": { "x": 200.0, "y": 200.0 } },
        "outline": [{ "start": 7, "curve": { "type": "line" } }, { "start": 8, "curve": { "type": "line" } }, { "start": 9, "curve": { "type": "line" } }, { "start": 10, "curve": { "type": "line" } }]
      }
    ],
    "seams": [{ "id": 11, "number": 1, "a": { "piece": 1, "from": 3, "to": 4 }, "b": { "piece": 6, "from": 10, "to": 7 } }],
    "mannequin": { "height": 168.0, "bust": 92.0, "waist": 74.0, "hip": 100.0 }
  }
}"#;

#[test]
fn a_version_13_file_opens_as_one_detached_design_with_its_pieces() {
    let mut engine = Engine::new();
    let snapshot = engine.load(VERSION_13.as_bytes()).unwrap();
    let project = snapshot.project.as_ref().unwrap();
    assert_eq!(project.designs.len(), 1);
    let design = &project.designs[0];
    assert_eq!(design.name, "Bodice");
    assert!(!design.live);
    assert_eq!(design.template, None);
    assert_eq!(design.pieces, [PieceId(1), PieceId(6)]);
    assert_eq!(design.seams, [SeamId(11)]);
    // It gets the next free ID; new IDs continue after it.
    assert_eq!(design.id, DesignId(12));
    assert_eq!(engine.ids.next(), 13);
    // The mannequin: the file's four measurements, the default's details in proportion (v2
    // ticket 02).
    let m = project.mannequin;
    assert_eq!(m.height, 168.0);
    assert_eq!(
        m,
        Measurements::proportional(m.height, m.bust, m.waist, m.hip)
    );
    // Saved as the current version with the design; it opens the same.
    let bytes = engine.save().unwrap();
    let file: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(file["version"], json!(crate::FILE_VERSION));
    assert_eq!(
        file["project"]["designs"],
        json!([{ "id": 12, "name": "Bodice", "pieces": [{ "piece": 1 }, { "piece": 6 }], "seams": [11] }])
    );
    let again = Engine::new().load(&bytes).unwrap();
    assert_eq!(again.project, snapshot.project);
    // Deleting its pieces deletes it.
    engine
        .apply(Command::DeletePieces {
            pieces: vec![PieceId(1), PieceId(6)],
        })
        .unwrap();
    assert!(engine.snapshot().project.unwrap().designs.is_empty());

    // A version 13 file without pieces has no design.
    let empty = r#"{ "format": "toile", "version": 13, "nextId": 1, "project": { "name": "Empty", "pieces": [] } }"#;
    let snapshot = Engine::new().load(empty.as_bytes()).unwrap();
    assert!(snapshot.project.unwrap().designs.is_empty());
}

/// v2 ticket 15: the app asks before the first change of a live design's pieces or seams, so the
/// engine says which commands take the design off its template, and changes nothing.
#[test]
fn detaches_design_says_which_commands_leave_the_template() {
    let (engine, id) = t_shirt();
    let before = engine.snapshot();
    let pieces = before.project.as_ref().unwrap().pieces.clone();
    let (back, front) = (pieces[0].id, pieces[1].id);
    let outline: Vec<PointId> = engine
        .piece(front)
        .unwrap()
        .outline()
        .iter()
        .map(|s| s.start)
        .collect();
    let seam = engine.seams()[0].id;
    for command in [
        Command::MovePoints {
            points: vec![outline[1]],
            delta: Point::new(5.0, 0.0),
        },
        Command::InsertPoint {
            segment: outline[1],
            t: 0.5,
        },
        Command::AddNotch {
            segment: outline[1],
            fraction: 0.5,
        },
        Command::SetAllowance {
            pieces: vec![front],
            width: 25.0,
        },
        Command::FlipSeam { seam },
        Command::DeleteSeams { seams: vec![seam] },
        Command::DeletePieces { pieces: vec![back] },
        Command::DeletePieces {
            pieces: engine.pieces().map(Piece::id).collect(),
        },
        Command::AddPiece {
            points: vec![
                Point::new(0.0, 0.0),
                Point::new(100.0, 0.0),
                Point::new(0.0, 100.0),
            ],
            name: "Piece".into(),
        },
    ] {
        assert!(engine.detaches_design(&command), "{command:?}");
    }
    // What a remake keeps, a refused command and a command that changes nothing: no question.
    for command in [
        Command::RenamePiece {
            piece: front,
            name: "Front panel".into(),
        },
        Command::MovePoints {
            points: outline.clone(),
            delta: Point::new(30.0, 0.0),
        },
        Command::SetPieceLayer {
            pieces: vec![front],
            layer: 1,
        },
        Command::SetDesignSize {
            design: id,
            size: size("L"),
        },
        Command::DeleteSeams { seams: Vec::new() },
        Command::DeletePieces {
            pieces: vec![PieceId(9999)],
        },
        Command::Undo,
    ] {
        assert!(!engine.detaches_design(&command), "{command:?}");
    }
    assert_eq!(engine.snapshot(), before, "a question changes nothing");
}

#[test]
fn a_new_seam_takes_the_design_off_its_template_in_one_step() {
    let (mut engine, _) = t_shirt();
    let span = |piece: &Piece, segment: usize| {
        let outline = piece.outline();
        crate::EdgeSpan {
            piece: piece.id(),
            from: outline[segment].start,
            to: outline[(segment + 1) % outline.len()].start,
            mirrored: false,
        }
    };
    // Two edges that the template does not sew: found by trying each pair of the back and front.
    let pieces: Vec<&Piece> = engine.pieces().take(2).collect();
    let (a, b) = (0..pieces[0].outline().len())
        .flat_map(|i| (0..pieces[1].outline().len()).map(move |j| (i, j)))
        .map(|(i, j)| (span(pieces[0], i), span(pieces[1], j)))
        .find(|(a, b)| engine.detaches_design(&Command::AddSeam { a: *a, b: *b }))
        .expect("two edges that are not sewn");
    let sewn = engine.apply(Command::AddSeam { a, b }).unwrap();
    assert!(!design(&sewn).live);
    assert_eq!(sewn.undo.as_deref(), Some("undo.sewEdges"));
    assert!(design(&engine.apply(Command::Undo).unwrap()).live);
}

#[test]
fn a_new_piece_keeps_the_design_live_until_the_user_confirms() {
    let (mut engine, _) = t_shirt();
    let draw = Command::AddPiece {
        points: vec![
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(0.0, 100.0),
        ],
        name: "Piece".into(),
    };
    // A remake keeps a piece outside the design.
    let drawn = engine.apply(draw.clone()).unwrap();
    assert!(design(&drawn).live);
    engine.apply(Command::Undo).unwrap();
    // Confirmed in the app: the piece and the detach are one step.
    let confirmed = engine.apply_off_template(draw).unwrap();
    assert!(!design(&confirmed).live);
    assert_eq!(design(&confirmed).pieces.len(), 4, "it joins no design");
    assert_eq!(confirmed.undo.as_deref(), Some("undo.addPiece"));
    let undone = engine.apply(Command::Undo).unwrap();
    assert!(design(&undone).live);
    assert_eq!(undone.project.unwrap().pieces.len(), 4);
    assert!(!design(&engine.apply(Command::Redo).unwrap()).live);
}

#[test]
fn a_confirmed_edit_takes_only_its_design_off() {
    let (mut engine, first) = t_shirt();
    let second = add_t_shirt(&mut engine, "S").project.unwrap().designs[1].id;
    let point = engine.pieces().next().unwrap().outline()[1].start;
    let moved = engine
        .apply_off_template(Command::MovePoints {
            points: vec![point],
            delta: Point::new(5.0, 0.0),
        })
        .unwrap();
    let live: Vec<(DesignId, bool)> = (moved.project.unwrap().designs.iter())
        .map(|d| (d.id, d.live))
        .collect();
    assert_eq!(live, [(first, false), (second, true)]);
}

#[test]
fn a_drag_back_to_the_start_keeps_the_design_on_its_template() {
    let (mut engine, _) = t_shirt();
    let front = engine.snapshot().project.unwrap().pieces[1].id;
    let point = engine.piece(front).unwrap().outline()[1].start;
    engine.apply(Command::BeginGesture).unwrap();
    for dx in [16.0, -16.0] {
        engine
            .apply(Command::MovePoints {
                points: vec![point],
                delta: Point::new(dx, 0.0),
            })
            .unwrap();
    }
    let done = engine.apply(Command::CommitGesture).unwrap();
    assert!(design(&done).live);
    assert_eq!(done.undo.as_deref(), Some("undo.addDesign"), "no step");
}
