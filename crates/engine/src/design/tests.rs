//! The design model (v2 ticket 01): a design made from the T-shirt template, its remakes as one
//! undo step, the edits that detach it, and the project file (version 14 and its migration).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::*;
use crate::template::ResolvedOptionKind;
use crate::{Command, Engine, LoadError, Snapshot};
use toile_avatar::Measurement;

fn names() -> DesignNames {
    DesignNames {
        design: "T-shirt".into(),
        fabric: "Cotton jersey".into(),
        pieces: BTreeMap::from([
            ("back".into(), "Back".into()),
            ("front".into(), "Front".into()),
            ("neckbandFront".into(), "Front neckband".into()),
            ("neckbandBack".into(), "Back neckband".into()),
            ("facingFront".into(), "Front facing".into()),
            ("facingBack".into(), "Back facing".into()),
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
            names: BTreeMap::new(),
        })
        .unwrap()
}

fn set_detail(
    engine: &mut Engine,
    design: DesignId,
    attach: &str,
    detail: Option<&str>,
) -> Snapshot {
    engine
        .apply(Command::SetDesignDetail {
            design,
            attach: attach.into(),
            detail: detail.map(Into::into),
            names: BTreeMap::new(),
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

fn id_of(engine: &Engine) -> DesignId {
    design(&engine.snapshot()).id
}

/// The value of a number option of the detail on an attach point.
fn detail_number(snapshot: &Snapshot, attach: &str, name: &str) -> f64 {
    let attach = design(snapshot)
        .attach
        .iter()
        .find(|a| a.kind == attach)
        .unwrap();
    let option = attach.options.iter().find(|o| o.name == name).unwrap();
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
    assert_eq!(
        names,
        [
            "Back",
            "Front",
            "Front neckband",
            "Back neckband",
            "Left sleeve",
            "Right sleeve"
        ]
    );
    let design = design(&snapshot);
    assert!(design.live);
    assert_eq!(design.template.as_deref(), Some("t-shirt"));
    assert_eq!(design.pieces.len(), 6);
    // Shoulder and side; the two neckbands to the necklines and to each other; four caps and two
    // underarms.
    assert_eq!(design.seams.len(), 11);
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
        [
            "torso-back",
            "torso-front",
            "torso-front",
            "torso-back",
            "arm-left",
            "arm-right"
        ]
    );
    assert!(project.pieces[0].fold.is_some() && project.pieces[1].fold.is_some());
    // The mannequin is size M.
    let m = size_chart("vn-women").unwrap().measurements("M").unwrap();
    assert_eq!(project.mannequin, m);
    // Options: every option of the template with its default.
    let options: Vec<&str> = design.options.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(options, ["fit", "length"]);
    assert!(design.options.iter().all(|o| !o.set));
    // The details: the start of each attach point, with its options and the details that fit.
    let attach: Vec<(&str, Option<&str>, usize)> = design
        .attach
        .iter()
        .map(|a| (a.kind.as_str(), a.detail.as_deref(), a.offered.len()))
        .collect();
    assert_eq!(
        attach,
        [
            ("neckline", Some("neckline-round"), 7),
            ("armhole", Some("sleeve-short"), 9),
            ("chestPocket", None, 1)
        ]
    );
    let neck_options: Vec<&str> = design.attach[0]
        .options
        .iter()
        .map(|o| o.name.as_str())
        .collect();
    assert_eq!(neck_options, ["neckDepth", "bandWidth"]);
}

#[test]
fn the_seams_of_the_t_shirt_sew_sides_of_equal_length_end_to_end() {
    for at in ["S", "M", "L", "XL"] {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "T".into() })
            .unwrap();
        add_t_shirt(&mut engine, at);
        assert_eq!(engine.seams().len(), 11);
        // The mirrors of the shoulder, side, neckband and neckband shoulder seams sew the other
        // side of the body.
        assert_eq!(engine.mirror_seams().len(), 5);
        for seam in engine.seams() {
            let a = engine.span(&seam.a).unwrap().length;
            let b = engine.span(&seam.b).unwrap().length;
            let folded = |p: PieceId| engine.piece(p).unwrap().fold().is_some();
            let sleeve_cap = folded(seam.a.piece) != folded(seam.b.piece);
            match seam.ease {
                // The cap is longer than its half of the armhole, the band is shorter than the
                // neckline: the planned ease.
                Some(ease) => {
                    assert!(
                        ease.contains(a - b),
                        "{at} S{}: {a} {b} {ease:?}",
                        seam.number
                    );
                }
                None => assert!((a - b).abs() < 1.0, "{at} S{}: {a} {b}", seam.number),
            }
            if seam.ease.is_some() && sleeve_cap {
                assert!(
                    (0.0..=10.0).contains(&(a - b)),
                    "{at} S{}: {a} {b}",
                    seam.number
                );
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
            if seam.ease.is_none() && seam.a.piece != seam.b.piece {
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
            names: Default::default(),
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
            names: Default::default(),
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
            names: Default::default(),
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
            names: Default::default(),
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
    // A short sleeve 25 cm long (the option of the sleeve detail), then long sleeves: the length
    // goes to the long sleeve's default (the arm length), as its range starts at 40 cm.
    let sleeve = |engine: &mut Engine, id: &str, length: Option<f64>| {
        if !id.is_empty() {
            engine
                .apply(Command::SetDesignDetail {
                    design: id_of(engine),
                    attach: "armhole".into(),
                    detail: Some(id.into()),
                    names: BTreeMap::new(),
                })
                .unwrap();
        }
        length.map(|value| {
            engine
                .apply(Command::SetDetailOption {
                    design: id_of(engine),
                    attach: "armhole".into(),
                    option: "sleeveLength".into(),
                    value: Some(OptionValue::Number(value)),
                })
                .unwrap()
        })
    };
    let short = sleeve(&mut engine, "", Some(25.0)).unwrap();
    let arm = size_chart("vn-women").unwrap().measurements("M").unwrap();
    assert_eq!(detail_number(&short, "armhole", "sleeveLength"), 25.0);
    assert_eq!(short.undo.as_deref(), Some("undo.changeDetailOption"));
    let long = engine
        .apply(Command::SetDesignDetail {
            design: id,
            attach: "armhole".into(),
            detail: Some("sleeve-long".into()),
            names: BTreeMap::new(),
        })
        .unwrap();
    assert_eq!(long.undo.as_deref(), Some("undo.setDesignDetail"));
    assert_eq!(
        detail_number(&long, "armhole", "sleeveLength"),
        arm.arm_length
    );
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
                names: BTreeMap::new(),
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
            names: BTreeMap::new(),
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
fn a_piece_the_user_did_not_move_takes_the_new_placement_of_the_template() {
    let (mut engine, id) = t_shirt();
    let placement = |engine: &Engine, name: &str| {
        let piece = engine.pieces().find(|p| p.name() == name).unwrap();
        (piece.id(), piece.placement().unwrap().clone())
    };
    let (_, short) = placement(&engine, "Left sleeve");
    assert_eq!(short.shift, Point::default());
    let set_sleeve = |engine: &mut Engine, detail: &str| {
        engine
            .apply(Command::SetDesignDetail {
                design: id,
                attach: "armhole".into(),
                detail: Some(detail.into()),
                names: names().pieces,
            })
            .unwrap();
    };
    // A long sleeve goes further down the arm than the short one that it replaces.
    set_sleeve(&mut engine, "sleeve-long");
    let (_, long) = placement(&engine, "Left sleeve");
    assert_eq!(long.offset, 20.0);
    assert!(long.shift.y < -150.0, "{:?}", long.shift);
    // A change of its length moves it again.
    engine
        .apply(Command::SetDetailOption {
            design: id,
            attach: "armhole".into(),
            option: "sleeveLength".into(),
            value: Some(OptionValue::Number(40.0)),
        })
        .unwrap();
    assert_eq!(placement(&engine, "Left sleeve").1.shift.y, -110.0);
    // A piece that the user moved stays where the user put it.
    let (left, mut moved) = placement(&engine, "Left sleeve");
    moved.offset = 45.0;
    engine
        .apply(Command::SetPlacement {
            piece: left,
            placement: moved.clone(),
        })
        .unwrap();
    set_sleeve(&mut engine, "sleeve-short");
    assert_eq!(placement(&engine, "Left sleeve").1, moved);
    assert_eq!(placement(&engine, "Right sleeve").1.shift, Point::default());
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
            names: Default::default(),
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
            names: Default::default(),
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
            pieces: vec![pieces[5]],
        })
        .unwrap();
    assert!(!design(&one).live);
    assert_eq!(design(&one).pieces.len(), 5);
    assert_eq!(design(&one).seams.len(), 8);
    let all = engine
        .apply(Command::DeletePieces {
            pieces: pieces[..5].to_vec(),
        })
        .unwrap();
    assert!(all.project.unwrap().designs.is_empty());
    // A design that does not exist.
    assert_eq!(
        engine
            .apply(Command::SetDesignSize {
                design: DesignId(9999),
                size: size("L"),
                names: Default::default(),
            })
            .unwrap_err(),
        CommandError::DesignNotFound(DesignId(9999))
    );
}

#[test]
fn a_new_design_goes_to_the_right_of_the_pieces_and_takes_the_fabric_of_its_preset() {
    let (mut engine, _) = t_shirt();
    let right = bounds(engine.pieces()).unwrap().max.x;
    // The new design is the one on screen (v2 ticket 12).
    let second = add_t_shirt(&mut engine, "S");
    let project = second.project.as_ref().unwrap();
    assert_eq!(project.designs.len(), 2);
    assert_eq!(project.fabrics.len(), 1, "the jersey of the first design");
    let left = bounds(engine.all_pieces().skip(6)).unwrap().min.x;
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
            "templateVersion": 3,
            "size": { "type": "chart", "chart": "vn-women", "size": "M" },
            "options": { "fit": "loose", "length": 62.0 },
            "details": [{ "id": "neckline-round" }, { "id": "sleeve-short" }],
            "fabric": engine.fabrics()[0].id.0
        })
    );
    assert_eq!(saved["pieces"][1]["key"], json!("front"));
    assert_eq!(saved["seams"].as_array().unwrap().len(), 11);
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
        names: Default::default(),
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
            names: Default::default(),
        },
        Command::SetDesignDetail {
            design: id,
            attach: "armhole".into(),
            detail: Some("sleeve-long".into()),
            names: Default::default(),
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
    assert_eq!(design(&confirmed).pieces.len(), 6, "it joins no design");
    assert_eq!(confirmed.undo.as_deref(), Some("undo.addPiece"));
    let undone = engine.apply(Command::Undo).unwrap();
    assert!(design(&undone).live);
    assert_eq!(undone.project.unwrap().pieces.len(), 6);
    assert!(!design(&engine.apply(Command::Redo).unwrap()).live);
}

#[test]
fn a_confirmed_edit_takes_only_its_design_off() {
    let (mut engine, first) = t_shirt();
    let second = add_t_shirt(&mut engine, "S").project.unwrap().designs[1].id;
    let point = engine.all_pieces().next().unwrap().outline()[1].start;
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

/// A version 16 file: a T-shirt design as ticket 01 made it (its sleeves were options of the
/// template), on two pieces.
const VERSION_16_T_SHIRT: &str = r#"{
  "format": "toile",
  "version": 16,
  "nextId": 20,
  "project": {
    "name": "T-shirt",
    "pieces": [
      {
        "id": 1, "name": "Back",
        "points": { "2": { "x": 0.0, "y": 0.0 }, "3": { "x": 100.0, "y": 0.0 }, "4": { "x": 100.0, "y": 200.0 }, "5": { "x": 0.0, "y": 200.0 } },
        "outline": [{ "start": 2, "curve": { "type": "line" } }, { "start": 3, "curve": { "type": "line" } }, { "start": 4, "curve": { "type": "line" } }, { "start": 5, "curve": { "type": "line" } }]
      }
    ],
    "designs": [{
      "id": 12, "name": "T-shirt",
      "recipe": {
        "template": "t-shirt", "templateVersion": 1,
        "size": { "type": "chart", "chart": "vn-women", "size": "L" },
        "options": { "fit": "loose", "sleeve": "long", "sleeveLength": 58.0 }
      },
      "pieces": [{ "piece": 1, "key": "back" }]
    }],
    "mannequin": { "height": 168.0, "bust": 92.0, "waist": 74.0, "hip": 100.0 }
  }
}"#;

#[test]
fn a_version_16_t_shirt_design_is_detached_and_records_its_sleeve_as_a_detail() {
    let mut engine = Engine::new();
    let snapshot = engine.load(VERSION_16_T_SHIRT.as_bytes()).unwrap();
    let project = snapshot.project.as_ref().unwrap();
    // It is detached: its pieces have no neckband.
    assert_eq!(project.designs.len(), 1);
    let design = &project.designs[0];
    assert!(!design.live);
    assert_eq!(design.template.as_deref(), Some("t-shirt"));
    assert_eq!(design.pieces, [PieceId(1)]);
    // Saved: version 17, the recipe with the sleeve as a detail and no sleeve option.
    let file: Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
    assert_eq!(file["version"], json!(crate::FILE_VERSION));
    let saved = &file["project"]["designs"][0];
    assert_eq!(saved["detached"], json!(true));
    assert_eq!(saved["recipe"]["options"], json!({ "fit": "loose" }));
    assert_eq!(
        saved["recipe"]["details"],
        json!([
            { "id": "neckline-round" },
            { "id": "sleeve-long", "options": { "sleeveLength": 58.0 } }
        ])
    );
    // It opens again the same, and its size cannot change: it is detached.
    let mut again = Engine::new();
    again.load(&engine.save().unwrap()).unwrap();
    assert_eq!(again.snapshot().project, snapshot.project);
    assert_eq!(
        again
            .apply(Command::SetDesignSize {
                design: DesignId(12),
                size: size("S"),
                names: Default::default(),
            })
            .unwrap_err(),
        CommandError::DesignDetached
    );
}

#[test]
fn a_detail_is_applied_changed_and_removed_in_one_undo_step_each() {
    let (mut engine, id) = t_shirt();
    let ids = |s: &Snapshot| -> Vec<(String, PieceId)> {
        s.project
            .as_ref()
            .unwrap()
            .pieces
            .iter()
            .map(|p| (p.name.clone(), p.id))
            .collect()
    };
    let before = engine.snapshot();
    let set = |detail: Option<&str>, attach: &str| Command::SetDesignDetail {
        design: id,
        attach: attach.into(),
        detail: detail.map(str::to_owned),
        names: names().pieces,
    };
    // A neckline that has a facing instead of a band: the band pieces go, the facings come.
    let boat = engine
        .apply(set(Some("neckline-boat"), "neckline"))
        .unwrap();
    assert_eq!(boat.undo.as_deref(), Some("undo.setDesignDetail"));
    let names_of = |s: &Snapshot| -> Vec<String> { ids(s).into_iter().map(|(n, _)| n).collect() };
    assert_eq!(
        names_of(&boat),
        [
            "Back",
            "Front",
            "Front facing",
            "Back facing",
            "Left sleeve",
            "Right sleeve"
        ]
    );
    // The pieces of the template and the sleeves keep their IDs.
    let kept = |s: &Snapshot, name: &str| ids(s).into_iter().find(|(n, _)| n == name).unwrap().1;
    for name in ["Back", "Front", "Left sleeve", "Right sleeve"] {
        assert_eq!(kept(&boat, name), kept(&before, name), "{name}");
    }
    assert!(design(&boat).live);
    assert_eq!(design(&boat).seams.len(), 11);
    assert!(
        boat.project
            .as_ref()
            .unwrap()
            .seams
            .iter()
            .all(|s| !s.unequal)
    );
    // One undo step puts the band back, redo the facing.
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(undone.project, before.project);
    assert_eq!(engine.apply(Command::Redo).unwrap().project, boat.project);
    // A sleeve, then no sleeve (the template's armhole as it is), then back: each one step.
    let puff = engine.apply(set(Some("sleeve-puff"), "armhole")).unwrap();
    assert_eq!(
        design(&puff).attach[1].detail.as_deref(),
        Some("sleeve-puff")
    );
    assert!(
        puff.project
            .as_ref()
            .unwrap()
            .seams
            .iter()
            .all(|s| !s.unequal)
    );
    let none = engine.apply(set(None, "armhole")).unwrap();
    assert_eq!(none.undo.as_deref(), Some("undo.removeDesignDetail"));
    assert_eq!(
        names_of(&none),
        ["Back", "Front", "Front facing", "Back facing"]
    );
    assert_eq!(design(&none).attach[1].detail, None);
    assert_eq!(design(&none).seams.len(), 5);
    // Removing it again changes nothing; so does putting the same detail again.
    assert_eq!(
        engine.apply(set(None, "armhole")).unwrap().revision,
        none.revision
    );
    engine.apply(set(Some("sleeve-cap"), "armhole")).unwrap();
    let same = engine.apply(set(Some("sleeve-cap"), "armhole")).unwrap();
    assert_eq!(same.undo.as_deref(), Some("undo.setDesignDetail"));
    // Each step undoes alone: back to no sleeve, then to the puff sleeve.
    engine.apply(Command::Undo).unwrap();
    assert_eq!(engine.snapshot().project, none.project);
    engine.apply(Command::Undo).unwrap();
    assert_eq!(engine.snapshot().project, puff.project);

    // A detail option, one undo step; a value out of its range, or a name that is not the
    // detail's, is refused.
    let wide = engine
        .apply(Command::SetDetailOption {
            design: id,
            attach: "armhole".into(),
            option: "puffEase".into(),
            value: Some(OptionValue::Number(7.0)),
        })
        .unwrap();
    assert_eq!(wide.undo.as_deref(), Some("undo.changeDetailOption"));
    assert_eq!(detail_number(&wide, "armhole", "puffEase"), 7.0);
    assert!(
        wide.project
            .as_ref()
            .unwrap()
            .seams
            .iter()
            .all(|s| !s.unequal)
    );
    assert!(area(&wide, "Left sleeve") > area(&puff, "Left sleeve"));
    for (attach, option, value) in [
        ("armhole", "puffEase", OptionValue::Number(20.0)),
        ("armhole", "neckDepth", OptionValue::Number(5.0)),
        ("neckline", "puffEase", OptionValue::Number(5.0)),
    ] {
        let error = engine
            .apply(Command::SetDetailOption {
                design: id,
                attach: attach.into(),
                option: option.into(),
                value: Some(value),
            })
            .unwrap_err();
        assert_eq!(
            error,
            CommandError::DesignOptionNotValid(option.into()),
            "{attach} {option}"
        );
    }
    // A detail that does not exist or goes to another attach point; an attach point that the
    // template does not have.
    for (attach, detail) in [
        ("neckline", "neckline-hood"),
        ("neckline", "sleeve-long"),
        ("armhole", "neckline-v"),
        ("waist", "sleeve-long"),
    ] {
        let error = engine.apply(set(Some(detail), attach)).unwrap_err();
        assert!(
            matches!(error, CommandError::DesignDetailNotValid(_)),
            "{attach} {detail}"
        );
    }
    assert_eq!(engine.snapshot().project, wide.project);
    // A change of the size keeps the details and their options; the pieces are made again.
    let big = engine
        .apply(Command::SetDesignSize {
            design: id,
            size: size("XL"),
            names: Default::default(),
        })
        .unwrap();
    assert_eq!(detail_number(&big, "armhole", "puffEase"), 7.0);
    assert_eq!(
        design(&big).attach[0].detail.as_deref(),
        Some("neckline-boat")
    );
    assert!(
        big.project
            .as_ref()
            .unwrap()
            .seams
            .iter()
            .all(|s| !s.unequal)
    );
}

#[test]
fn the_details_of_a_design_are_saved_and_open_again() {
    let (mut engine, id) = t_shirt();
    engine
        .apply(Command::SetDesignDetail {
            design: id,
            attach: "neckline".into(),
            detail: Some("neckline-v".into()),
            names: names().pieces,
        })
        .unwrap();
    engine
        .apply(Command::SetDetailOption {
            design: id,
            attach: "neckline".into(),
            option: "neckDepth".into(),
            value: Some(OptionValue::Number(16.0)),
        })
        .unwrap();
    let bytes = engine.save().unwrap();
    let file: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        file["project"]["designs"][0]["recipe"]["details"],
        json!([
            { "id": "neckline-v", "options": { "neckDepth": 16.0 } },
            { "id": "sleeve-short" }
        ])
    );
    // Seams with planned ease save it.
    let eased: Vec<&Value> = file["project"]["seams"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s.get("ease").is_some())
        .collect();
    assert_eq!(eased.len(), 6, "two neckbands and four sleeve caps");
    let mut again = Engine::new();
    let opened = again.load(&bytes).unwrap();
    assert_eq!(
        opened.project.as_ref().unwrap().designs,
        engine.snapshot().project.unwrap().designs
    );
    assert!(
        opened
            .project
            .as_ref()
            .unwrap()
            .seams
            .iter()
            .all(|s| !s.unequal)
    );
    // A detail that this engine does not have: the design opens detached, its pieces stay.
    let text = String::from_utf8(bytes)
        .unwrap()
        .replace("neckline-v", "neckline-hood");
    let opened = Engine::new().load(text.as_bytes()).unwrap();
    assert!(!opened.project.as_ref().unwrap().designs[0].live);
    assert_eq!(opened.project.unwrap().pieces.len(), 6);
}

#[test]
fn a_seam_with_planned_ease_is_flagged_only_outside_its_range() {
    let (mut engine, _) = t_shirt();
    let snapshot = engine.snapshot();
    let seams = &snapshot.project.as_ref().unwrap().seams;
    let caps: Vec<_> = seams
        .iter()
        .filter(|s| s.ease.is_some() && s.difference > 2.0 && s.difference < 8.0)
        .collect();
    assert_eq!(caps.len(), 4, "the four sleeve caps");
    // The cap is a few mm longer than its armhole: more than the plain tolerance, but planned.
    assert!(
        caps.iter()
            .all(|s| s.difference > 3.0 && !s.unequal && s.signed_difference > 0.0)
    );
    // The band is shorter than the neckline: planned too.
    let band = seams
        .iter()
        .find(|s| s.ease.is_some_and(|e| e.max < 0.0))
        .unwrap();
    assert!(band.signed_difference < 0.0 && !band.unequal);
    // Move a point of the sleeve: the design is detached, and the seam still has its range: a
    // difference outside it is flagged.
    let sleeve = engine.snapshot().project.unwrap().pieces[4].clone();
    let point = sleeve.points[1].id;
    let moved = engine
        .apply(Command::MovePoints {
            points: vec![point],
            delta: Point::new(30.0, 0.0),
        })
        .unwrap();
    assert!(
        moved
            .project
            .as_ref()
            .unwrap()
            .seams
            .iter()
            .any(|s| s.ease.is_some() && s.unequal)
    );
}

#[test]
fn the_handles_are_where_their_options_move_the_edges() {
    use crate::geometry::Point;
    let (engine, _) = t_shirt();
    let snapshot = engine.snapshot();
    let design = design(&snapshot);
    let pieces = |kind: &str| {
        design
            .attach
            .iter()
            .find(|a| a.kind == kind)
            .expect("the attach point")
            .pieces
            .clone()
    };
    // The parts: the sleeves are the armhole's pieces, the neckband the neckline's.
    assert_eq!(pieces("armhole").len(), 2);
    assert_eq!(pieces("neckline").len(), 2);

    let handles = engine.design_handles();
    let of = |name: &str| {
        handles
            .iter()
            .filter(|h| h.option == name)
            .collect::<Vec<_>>()
    };
    // The hem at the centre front, the neck at the centre front, the hem of each sleeve.
    let length = of("length");
    assert_eq!((length.len(), &length[0].attach), (1, &None));
    assert_eq!(of("neckDepth").len(), 1);
    assert_eq!(of("neckDepth")[0].attach.as_deref(), Some("neckline"));
    let sleeves = of("sleeveLength");
    assert_eq!(sleeves.len(), 2);
    assert_eq!(sleeves[0].attach.as_deref(), Some("armhole"));
    for handle in &handles {
        let down = Point::new(0.0, 10.0);
        assert!(
            handle.per_cm.distance(down) < 1e-6,
            "{}: {:?}",
            handle.option,
            handle.per_cm
        );
        // It is on the outline of its piece: the value one step on moves it by that much.
        let piece = engine.piece(handle.piece).expect("the piece");
        let mut outline = Vec::new();
        piece.path().flatten(0.1, |p| outline.push(p));
        let near = (0..outline.len())
            .map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let t = ((handle.at.x - a.x) * dx + (handle.at.y - a.y) * dy) / (dx * dx + dy * dy);
                a.lerp(b, t.clamp(0.0, 1.0)).distance(handle.at)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(near < 1.0, "{}: {near} mm from the outline", handle.option);
    }
    // The places: the neckline on the front and the back, both halves; the armholes too.
    let places = engine.design_places();
    let of = |kind: &str| places.iter().filter(|p| p.kind == kind).count();
    assert_eq!((of("neckline"), of("armhole")), (4, 4));
}

// ---- v2 ticket 06: the A-line skirt and the shift dress ----

fn project_with(template: &str, at: &str) -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: size(at),
            options: BTreeMap::new(),
            names: DesignNames {
                design: "Design".into(),
                fabric: "Fabric".into(),
                pieces: BTreeMap::from([
                    ("skirtFront".into(), "Skirt front".into()),
                    ("skirtBackRight".into(), "Skirt back, right".into()),
                ]),
            },
        })
        .unwrap();
    engine
}

/// Every seam of the project is as long on both sides as it is planned, as the seams list
/// measures it (without the legs of the darts).
fn seams_are_sound(snapshot: &Snapshot, at: &str) {
    let seams = &snapshot.project.as_ref().unwrap().seams;
    assert!(!seams.is_empty(), "{at}");
    for seam in seams {
        assert!(!seam.unequal, "{at} {}: {}", seam.tag, seam.difference);
        if seam.ease.is_none() {
            assert!(
                seam.difference < 1.0,
                "{at} {}: {}",
                seam.tag,
                seam.difference
            );
        }
    }
}

#[test]
fn every_template_has_handles_for_the_hem_and_the_neck_it_has() {
    let handles = |engine: &Engine| -> Vec<String> {
        let mut names: Vec<String> = engine
            .design_handles()
            .into_iter()
            .map(|h| h.option)
            .collect();
        names.sort();
        names
    };
    let mut skirt = project_with("a-line-skirt", "M");
    assert_eq!(handles(&skirt), ["skirtLength"]);
    // The elastic waist has other pieces; the handle goes with them.
    let id = id_of(&skirt);
    skirt
        .apply(Command::SetDesignOption {
            design: id,
            option: "waistFinish".into(),
            value: Some(choice("elastic")),
            names: BTreeMap::new(),
        })
        .unwrap();
    assert_eq!(handles(&skirt), ["skirtLength"]);
    let dress = project_with("shift-dress", "M");
    assert_eq!(handles(&dress), ["neckDepth", "skirtLength"]);
}

/// v2 ticket 07: the shirt's length and its sleeves' length, and the width or height of each collar.
/// A pair of pieces has a handle on each.
#[test]
fn the_shirt_and_its_collars_have_handles() {
    let mut shirt = project_with("shirt", "M");
    let id = id_of(&shirt);
    let collar = |engine: &mut Engine, collar: &str| {
        engine
            .apply(Command::SetDesignDetail {
                design: id,
                attach: "neckline".into(),
                detail: Some(collar.into()),
                names: BTreeMap::new(),
            })
            .unwrap();
    };
    collar(&mut shirt, "collar-shirt");
    let handles = |engine: &Engine| -> Vec<(String, Option<String>, Point)> {
        let mut out: Vec<_> = engine
            .design_handles()
            .into_iter()
            .map(|h| (h.option, h.attach, h.per_cm))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    };
    let names =
        |engine: &Engine| -> Vec<String> { handles(engine).into_iter().map(|h| h.0).collect() };
    assert_eq!(
        names(&shirt),
        [
            "collarPoint",
            "collarWidth",
            "length",
            "length",
            "sleeveLength",
            "sleeveLength",
            "standHeight"
        ]
    );
    for (option, attach, per_cm) in handles(&shirt) {
        let want = match option.as_str() {
            "length" => None,
            "sleeveLength" => Some("armhole"),
            _ => Some("neckline"),
        };
        assert_eq!(attach.as_deref(), want, "{option}");
        // The hems and the collar's edges go down; the top of the stand goes up.
        assert_eq!(
            per_cm.y < 0.0,
            option == "standHeight",
            "{option}: {per_cm:?}"
        );
        assert!(per_cm.y.abs() > 1.0, "{option}: {per_cm:?}");
        // On the hem, not on another edge: it goes down as far as the value goes up. (The seams
        // in parts put points into the sleeves' outlines: the handle stays on its edge.)
        if matches!(option.as_str(), "length" | "sleeveLength") {
            let down = Point::new(0.0, 10.0);
            assert!(per_cm.distance(down) < 1e-6, "{option}: {per_cm:?}");
        }
    }
    for (detail, option, count) in [
        ("collar-mandarin", "collarHeight", 1),
        ("collar-peter-pan", "collarWidth", 2),
    ] {
        collar(&mut shirt, detail);
        let found = names(&shirt).into_iter().filter(|n| n == option).count();
        assert_eq!(found, count, "{detail}");
    }
}

#[test]
fn a_skirt_design_has_darts_that_are_sewn_and_its_option_changes_the_waist_in_one_undo_step() {
    for at in ["S", "M", "L", "XL"] {
        let engine = project_with("a-line-skirt", at);
        seams_are_sound(&engine.snapshot(), at);
    }
    let mut engine = project_with("a-line-skirt", "M");
    let project = engine.snapshot().project.unwrap();
    assert_eq!(project.pieces.len(), 6);
    assert_eq!(
        project.pieces.iter().map(|p| p.darts.len()).sum::<usize>(),
        3
    );
    // The darts are sewn (ticket 47): the front's on both halves, one on each back piece.
    let dart_seams = engine
        .sewn_seams()
        .into_iter()
        .filter(|s| matches!(s.origin, crate::SeamOrigin::Dart(_)))
        .count();
    assert_eq!(dart_seams, 4);
    for piece in &project.pieces {
        for dart in &piece.darts {
            assert!((dart.width - 20.0).abs() < 0.01, "{}", dart.width);
        }
    }
    // Elastic waist: other pieces, named as the user's language gives them.
    let id = id_of(&engine);
    let elastic = engine
        .apply(Command::SetDesignOption {
            design: id,
            option: "waistFinish".into(),
            value: Some(choice("elastic")),
            names: BTreeMap::from([("skirtFrontElastic".into(), "Skirt front".into())]),
        })
        .unwrap();
    let after = elastic.project.as_ref().unwrap();
    assert_eq!(after.pieces.len(), 4);
    assert_eq!(after.pieces[0].name, "Skirt front");
    assert_eq!(after.pieces.iter().map(|p| p.darts.len()).sum::<usize>(), 0);
    assert!(design(&elastic).live);
    seams_are_sound(&elastic, "elastic");
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(undone.project.unwrap().pieces.len(), 6);
    // The file keeps the recipe and the darts.
    let bytes = engine.save().unwrap();
    let opened = Engine::new().load(&bytes).unwrap();
    let opened = opened.project.unwrap();
    assert!(opened.designs[0].live);
    assert_eq!(
        opened.pieces.iter().map(|p| p.darts.len()).sum::<usize>(),
        3
    );
}

#[test]
fn a_skirt_made_again_keeps_the_seams_of_its_darts() {
    let mut engine = project_with("a-line-skirt", "M");
    let origins = |engine: &Engine| -> Vec<crate::SeamOrigin> {
        engine.sewn_seams().iter().map(|s| s.origin).collect()
    };
    let before = origins(&engine);
    let id = id_of(&engine);
    engine
        .apply(Command::SetDesignOption {
            design: id,
            option: "skirtLength".into(),
            value: Some(crate::template::OptionValue::Number(62.0)),
            names: BTreeMap::new(),
        })
        .unwrap();
    assert_eq!(origins(&engine), before);
    engine
        .apply(Command::SetDesignSize {
            design: id,
            size: size("XL"),
            names: Default::default(),
        })
        .unwrap();
    assert_eq!(origins(&engine), before);
}

#[test]
fn a_dart_edit_detaches_the_skirt_design() {
    let mut engine = project_with("a-line-skirt", "M");
    let project = engine.snapshot().project.unwrap();
    let dart = project.pieces.iter().find_map(|p| p.darts.first()).unwrap();
    let edited = engine
        .apply(Command::SetDart {
            dart: dart.id,
            position: dart.position,
            width: 30.0,
            length: dart.length,
            angle: dart.angle,
        })
        .unwrap();
    assert!(!design(&edited).live);
}

// ---- v2 ticket 18: pockets, ruffles, pleats and slits ----

#[test]
fn each_new_detail_is_applied_changed_and_removed_in_one_undo_step_each() {
    let mut seen = 0;
    for template in ["t-shirt", "a-line-skirt", "shift-dress", "shirt"] {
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
                names: names(),
            })
            .unwrap();
        let attach = design(&engine.snapshot()).attach.clone();
        for place in attach {
            for detail in place
                .offered
                .iter()
                .filter(|d| d.contains("slit") || d.contains("ruffle") || d.starts_with("pocket-"))
            {
                let at = format!("{template} {detail}");
                let set = |engine: &mut Engine, detail: Option<String>| {
                    engine
                        .apply(Command::SetDesignDetail {
                            design: id_of(engine),
                            attach: place.kind.clone(),
                            detail,
                            names: BTreeMap::new(),
                        })
                        .unwrap()
                };
                // One Undo takes the step back and one Redo does it again.
                let step = |engine: &mut Engine, before: &Snapshot, after: &Snapshot| {
                    let undone = engine.apply(Command::Undo).unwrap();
                    assert_eq!(undone.project, before.project, "{at}: undo");
                    let redone = engine.apply(Command::Redo).unwrap();
                    assert_eq!(redone.project, after.project, "{at}: redo");
                };
                let before = engine.snapshot();
                let applied = set(&mut engine, Some(detail.clone()));
                assert_ne!(applied.project, before.project, "{at}");
                step(&mut engine, &before, &applied);

                let option = design(&applied)
                    .attach
                    .iter()
                    .find(|a| a.kind == place.kind)
                    .unwrap()
                    .options[0]
                    .clone();

                // How it is drafted has the detail's option, and the pattern of the PDF has
                // every piece of the design, the ones that are not on the avatar too.
                let drafting = engine.drafting(id_of(&engine)).unwrap();
                assert!(
                    drafting
                        .steps
                        .iter()
                        .any(|s| s.kind == "option" && s.name == option.name),
                    "{at}: no step for {}",
                    option.name
                );
                let sizes = ["S".to_owned(), "XL".to_owned()];
                let pattern = engine.pattern(Some(&sizes)).unwrap();
                let drawn: Vec<&str> = pattern
                    .pieces
                    .iter()
                    .flat_map(|p| p.names.iter().map(String::as_str))
                    .collect();
                let project = applied.project.as_ref().unwrap();
                for piece in &design(&applied).pieces {
                    let piece = project.pieces.iter().find(|p| p.id == *piece).unwrap();
                    assert!(drawn.contains(&piece.name.as_str()), "{at}: {}", piece.name);
                }
                let crate::template::ResolvedOptionKind::Number {
                    min, max, value, ..
                } = option.kind
                else {
                    panic!("{at}: {} is a choice", option.name);
                };
                let other = if value < max { max } else { min };
                let changed = engine
                    .apply(Command::SetDetailOption {
                        design: id_of(&engine),
                        attach: place.kind.clone(),
                        option: option.name.clone(),
                        value: Some(OptionValue::Number(other)),
                    })
                    .unwrap();
                assert_ne!(changed.project, applied.project, "{at}: {}", option.name);
                step(&mut engine, &applied, &changed);

                let removed = set(&mut engine, None);
                step(&mut engine, &changed, &removed);
                seen += 1;
            }
        }
    }
    // Skirt and dress: slits, ruffle, two pockets. T-shirt and dress: ruffle neck and sleeve.
    // T-shirt and shirt: the chest pocket.
    assert_eq!(seen, 14);
}

/// v2 ticket 24: the pleats go on the waist with a zip; on an elastic waist they would change
/// nothing, so they are not in the list there.
#[test]
fn box_pleats_are_offered_for_a_waist_with_a_zip_only() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "P".into() })
        .unwrap();
    let snapshot = engine
        .apply(Command::AddDesign {
            template: "a-line-skirt".into(),
            size: size("M"),
            options: BTreeMap::new(),
            names: names(),
        })
        .unwrap();
    let id = design(&snapshot).id;
    let waist = |snapshot: &Snapshot| {
        design(snapshot)
            .attach
            .iter()
            .find(|a| a.kind == "waist")
            .map(|a| a.offered.clone())
            .unwrap()
    };
    assert_eq!(waist(&snapshot), ["pleats-box-skirt"]);
    let elastic = option(&mut engine, id, "waistFinish", choice("elastic"));
    assert_eq!(waist(&elastic), Vec::<String>::new());
}

/// v2 ticket 24: an elastic waist takes no pleats, so the change of the waist takes them off, in
/// the same undo step.
#[test]
fn an_elastic_waist_takes_the_box_pleats_off_in_one_step() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "P".into() })
        .unwrap();
    let snapshot = engine
        .apply(Command::AddDesign {
            template: "a-line-skirt".into(),
            size: size("M"),
            options: BTreeMap::new(),
            names: names(),
        })
        .unwrap();
    let id = design(&snapshot).id;
    let on_waist = |snapshot: &Snapshot| {
        design(snapshot)
            .attach
            .iter()
            .find(|a| a.kind == "waist")
            .and_then(|a| a.detail.clone())
    };
    let pleated = set_detail(&mut engine, id, "waist", Some("pleats-box-skirt"));
    let elastic = option(&mut engine, id, "waistFinish", choice("elastic"));
    assert_eq!(on_waist(&elastic), None);
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(undone.project, pleated.project);
    // Another choice of the same option keeps them.
    let zip = engine
        .apply(Command::SetDesignOption {
            design: id,
            option: "waistFinish".into(),
            value: None,
            names: BTreeMap::new(),
        })
        .unwrap();
    assert_eq!(on_waist(&zip).as_deref(), Some("pleats-box-skirt"));
}

/// v2 ticket 24: with a patch pocket sewn over the pleats the cloth does not come to rest; a hem
/// ruffle under the pleats drapes torn. Box pleats and each of the two
/// take each other out of the list.
#[test]
fn box_pleats_are_not_offered_with_patch_pockets_or_a_hem_ruffle() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "P".into() })
        .unwrap();
    let snapshot = engine
        .apply(Command::AddDesign {
            template: "a-line-skirt".into(),
            size: size("M"),
            options: BTreeMap::new(),
            names: names(),
        })
        .unwrap();
    let id = design(&snapshot).id;
    let offered = |snapshot: &Snapshot, kind: &str| {
        design(snapshot)
            .attach
            .iter()
            .find(|a| a.kind == kind)
            .map(|a| a.offered.clone())
            .unwrap()
    };
    let has = |list: Vec<String>, id: &str| list.iter().any(|d| d == id);
    let pleated = set_detail(&mut engine, id, "waist", Some("pleats-box-skirt"));
    assert!(!has(offered(&pleated, "pocket"), "pocket-patch-skirt"));
    assert!(has(offered(&pleated, "pocket"), "pocket-inseam-skirt"));
    assert!(!has(offered(&pleated, "hem"), "ruffle-hem-skirt"));
    let none = set_detail(&mut engine, id, "waist", None);
    assert!(has(offered(&none, "hem"), "ruffle-hem-skirt"));
    let ruffled = set_detail(&mut engine, id, "hem", Some("ruffle-hem-skirt"));
    assert_eq!(offered(&ruffled, "waist"), Vec::<String>::new());
    set_detail(&mut engine, id, "hem", None);
    let pockets = set_detail(&mut engine, id, "pocket", Some("pocket-patch-skirt"));
    assert_eq!(offered(&pockets, "waist"), Vec::<String>::new());
    assert!(has(offered(&pockets, "pocket"), "pocket-patch-skirt"));
}

/// v2 ticket 24: the commands and a file keep the same rule as the lists: no design holds a
/// detail that does not go with its choices and its other details.
#[test]
fn a_design_never_keeps_a_detail_that_does_not_fit() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "P".into() })
        .unwrap();
    let snapshot = engine
        .apply(Command::AddDesign {
            template: "a-line-skirt".into(),
            size: size("M"),
            options: BTreeMap::new(),
            names: names(),
        })
        .unwrap();
    let id = design(&snapshot).id;
    let place = |snapshot: &Snapshot, kind: &str| {
        design(snapshot)
            .attach
            .iter()
            .find(|a| a.kind == kind)
            .cloned()
            .unwrap()
    };
    let add = |engine: &mut Engine, attach: &str, detail: &str| {
        engine.apply(Command::SetDesignDetail {
            design: id,
            attach: attach.into(),
            detail: Some(detail.into()),
            names: BTreeMap::new(),
        })
    };
    // A ruffle put on a pleated skirt takes the pleats off, in one step.
    let pleated = set_detail(&mut engine, id, "waist", Some("pleats-box-skirt"));
    let ruffled = add(&mut engine, "hem", "ruffle-hem-skirt").unwrap();
    assert_eq!(place(&ruffled, "waist").detail, None);
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(undone.project, pleated.project);
    // Pleats are refused over a ruffle and on an elastic waist.
    set_detail(&mut engine, id, "waist", None);
    set_detail(&mut engine, id, "hem", Some("ruffle-hem-skirt"));
    assert!(add(&mut engine, "waist", "pleats-box-skirt").is_err());
    set_detail(&mut engine, id, "hem", None);
    // Pleats taken off by the elastic waist no longer hide the ruffle and the patch pockets.
    set_detail(&mut engine, id, "waist", Some("pleats-box-skirt"));
    let elastic = option(&mut engine, id, "waistFinish", choice("elastic"));
    let has = |kind: &str, detail: &str| place(&elastic, kind).offered.iter().any(|d| d == detail);
    assert!(has("hem", "ruffle-hem-skirt") && has("pocket", "pocket-patch-skirt"));
    assert!(add(&mut engine, "waist", "pleats-box-skirt").is_err());

    // A file with both, made by hand: the pleats come off when it opens.
    option(&mut engine, id, "waistFinish", choice("zip"));
    set_detail(&mut engine, id, "waist", Some("pleats-box-skirt"));
    let mut file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
    let recipe = &mut file["project"]["designs"][0]["recipe"];
    recipe["options"]["waistFinish"] = serde_json::json!("elastic");
    let mut opened = Engine::new();
    let snapshot = opened.load(&serde_json::to_vec(&file).unwrap()).unwrap();
    assert_eq!(place(&snapshot, "waist").detail, None);
    assert!(opened.pieces().all(|p| p.pleats().is_empty()));
    let saved: serde_json::Value = serde_json::from_slice(&opened.save().unwrap()).unwrap();
    assert!(!saved.to_string().contains("pleats-box-skirt"));
}

#[test]
fn a_number_option_says_its_unit() {
    // v2 ticket 37: the negative ease of the leggings is a share, not a length. One source of
    // the unit: the template.
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "P".into() })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: "leggings".into(),
            size: size("M"),
            options: BTreeMap::new(),
            names: names(),
        })
        .unwrap();
    let snapshot = engine.snapshot();
    let option = &design(&snapshot).options[0];
    assert_eq!(option.name, "negativeEase");
    let wire = serde_json::to_value(option).unwrap();
    assert_eq!(wire["unit"], "%", "{wire}");
}

#[test]
fn the_leggings_seams_have_the_same_length_on_both_sides() {
    // v2 ticket 37: the side seams and the inseams of front and back are sewn to each other.
    for name in ["S", "M", "L", "XL"] {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "P".into() })
            .unwrap();
        engine
            .apply(Command::AddDesign {
                template: "leggings".into(),
                size: size(name),
                options: BTreeMap::new(),
                names: names(),
            })
            .unwrap();
        let snapshot = engine.snapshot();
        let project = snapshot.project.as_ref().unwrap();
        let lengths = |piece: usize, segments: std::ops::Range<usize>| -> f64 {
            project.pieces[piece].segments[segments]
                .iter()
                .map(|s| s.length)
                .sum()
        };
        // In the outline's order: the waist (1), the side (6), the hem (1), the inseam (5).
        for (seam, range) in [("side", 1..7), ("inseam", 8..12)] {
            // The two pieces that are not mirrored copies: front left and back right.
            let [front, back] = [0, 3].map(|piece| lengths(piece, range.clone()));
            println!("{name} {seam}: front {front:.0} mm, back {back:.0} mm");
            assert!((front - back).abs() < 4.0, "{name} {seam}: {front} {back}");
        }
    }
}

#[test]
fn the_leggings_knee_stays_narrower_than_the_mid_thigh() {
    // v2 ticket 38: a slim thigh on a tall body, and the fullest thigh.
    for (height, hip, thigh) in [(195.0, 82.0, 36.5), (165.0, 128.0, 80.0)] {
        let base = size("M").measurements().unwrap();
        let mut measurements = toile_avatar::Measurements::proportional_of(
            base.kind, height, base.bust, base.waist, hip,
        );
        measurements.thigh = thigh;
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "P".into() })
            .unwrap();
        engine
            .apply(Command::AddDesign {
                template: "leggings".into(),
                size: DesignSize::Body { measurements },
                options: BTreeMap::new(),
                names: names(),
            })
            .unwrap();
        let pieces: Vec<_> = engine.pieces().collect();
        // Around one leg at the outline points `side` and `inseam`: the front and the back that
        // are not mirrored copies.
        let around = |side: usize, inseam: usize| -> f64 {
            [0, 3]
                .map(|piece| {
                    let points: Vec<_> = pieces[piece].segments().map(|(_, at, _)| at).collect();
                    (points[side].x - points[inseam].x).abs()
                })
                .iter()
                .sum()
        };
        // Half way to the knee, the knee, the calf.
        let [mid, knee, calf] = [around(4, 11), around(5, 10), around(6, 9)];
        assert!(
            mid > knee * 1.15,
            "{thigh} on {height}: mid {mid}, knee {knee}"
        );
        assert!(calf < mid, "{thigh} on {height}: mid {mid}, calf {calf}");
    }
}

/// The fold angles of the internal lines of the piece with this template name.
fn fold_angles(engine: &Engine, key: &str) -> Vec<f64> {
    let project = engine.snapshot().project.unwrap();
    let design = engine.project.as_ref().unwrap().designs.first().unwrap();
    let piece = design
        .pieces
        .iter()
        .find(|p| p.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("no piece {key} in {}", project.pieces.len()));
    let piece = engine.piece(piece.piece).unwrap();
    piece
        .internal_lines()
        .iter()
        .map(|l| l.fold_angle())
        .collect()
}

/// v2 ticket 25: a turned hem is the piece made longer by the turn, with a flat fold toward the
/// right side on the finished hem.
#[test]
fn a_turned_hem_makes_the_sleeve_longer_and_folds_it_outward() {
    let (mut engine, id) = t_shirt();
    let before = set_detail(&mut engine, id, "armhole", Some("sleeve-short"));
    let short = piece_size(&before, "Left sleeve").1;
    let turned = set_detail(&mut engine, id, "armhole", Some("sleeve-turned"));
    let turn = detail_number(&turned, "armhole", "turnUp");
    let long = piece_size(&turned, "Left sleeve").1;
    assert!(
        (long - short - turn * 10.0).abs() < 1.0e-6,
        "{long} {short}"
    );
    for key in ["sleeveLeft", "sleeveRight"] {
        assert_eq!(fold_angles(&engine, key), [180.0], "{key}");
    }
    // One undo step takes it away again.
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(piece_size(&undone, "Left sleeve").1, short);
}

#[test]
fn a_turned_hem_makes_the_skirt_longer_and_folds_it_outward() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "S".into() })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: "a-line-skirt".into(),
            size: size("M"),
            options: BTreeMap::new(),
            names: names(),
        })
        .unwrap();
    let id = id_of(&engine);
    let before = engine.snapshot();
    let plain = piece_size(&before, "skirtFront").1;
    let turned = set_detail(&mut engine, id, "hem", Some("hem-turned-skirt"));
    let turn = detail_number(&turned, "hem", "turnUp");
    let long = piece_size(&turned, "skirtFront").1;
    assert!(
        (long - plain - turn * 10.0).abs() < 1.0e-6,
        "{long} {plain}"
    );
    for key in ["skirtFront", "skirtBackLeft", "skirtBackRight"] {
        assert_eq!(fold_angles(&engine, key), [180.0], "{key}");
    }
}

/// v2 ticket 25: a fold angle on a design's seam does not take the design off its template, and
/// its pieces made again keep it.
#[test]
fn a_design_keeps_the_fold_angle_of_a_seam() {
    let (mut engine, id) = t_shirt();
    let seam = engine.snapshot().project.unwrap().seams[0].id;
    engine
        .apply(Command::SetSeamFold { seam, angle: 30.0 })
        .unwrap();
    let snapshot = option(&mut engine, id, "length", OptionValue::Number(70.0));
    assert!(!engine.project.as_ref().unwrap().designs[0].detached);
    let seams = &snapshot.project.as_ref().unwrap().seams;
    assert_eq!(seams.iter().find(|s| s.id == seam).unwrap().fold, 30.0);
}

/// The internal lines of the piece with this template name: their IDs and whether each turns a
/// part back.
fn lines_of(engine: &Engine, key: &str) -> Vec<(crate::id::InternalLineId, bool)> {
    let design = engine.project.as_ref().unwrap().designs.first().unwrap();
    let piece = (design.pieces.iter())
        .find(|p| p.key.as_deref() == Some(key))
        .unwrap();
    let piece = engine.piece(piece.piece).unwrap();
    (piece.internal_lines().iter())
        .map(|l| (l.id(), l.turned()))
        .collect()
}

/// v2 ticket 25: the fold of a turned hem says so itself, so a copy of the piece and a piece of a
/// design taken off its template keep it.
#[test]
fn a_turned_hem_stays_one_on_a_copy_of_its_piece() {
    let (mut engine, id) = t_shirt();
    set_detail(&mut engine, id, "armhole", Some("sleeve-turned"));
    assert!(lines_of(&engine, "sleeveLeft")[0].1);
    let project = engine.project.as_ref().unwrap();
    let sleeve = project.designs[0]
        .pieces
        .iter()
        .find(|p| p.key.as_deref() == Some("sleeveLeft"))
        .unwrap()
        .piece;
    let before: Vec<_> = engine.pieces().map(|p| p.id()).collect();
    engine
        .apply(Command::DuplicatePieces {
            pieces: vec![sleeve],
        })
        .unwrap();
    let copy = engine.pieces().find(|p| !before.contains(&p.id())).unwrap();
    assert!(copy.internal_lines()[0].turned());
    // And through a save.
    let mut opened = Engine::new();
    opened.load(&engine.save().unwrap()).unwrap();
    assert!(
        opened
            .pieces()
            .any(|p| p.internal_lines().iter().any(|l| l.turned()))
    );
}

/// v2 ticket 25: a design made again keeps the IDs of its fold lines, so the cloth goes on from
/// its state.
#[test]
fn a_remade_piece_keeps_the_ids_of_its_fold_lines() {
    let (mut engine, id) = t_shirt();
    set_detail(&mut engine, id, "armhole", Some("sleeve-turned"));
    let before = lines_of(&engine, "sleeveLeft");
    option(&mut engine, id, "length", OptionValue::Number(70.0));
    assert_eq!(lines_of(&engine, "sleeveLeft"), before);
}

/// v2 ticket 25: a seam's fold goes with its two template sides, not with its place in the list.
#[test]
fn a_remake_does_not_move_a_fold_to_another_seam() {
    let (mut engine, id) = t_shirt();
    set_detail(&mut engine, id, "neckline", Some("neckline-ruffle"));
    let count = engine.snapshot().project.unwrap().seams.len();
    for k in 0..count {
        let seams = engine.snapshot().project.unwrap().seams;
        let seam = seams[k].id;
        engine
            .apply(Command::SetSeamFold { seam, angle: 30.0 })
            .unwrap();
        let joins = |engine: &Engine| -> Vec<(Vec<String>, bool, bool)> {
            let project = engine.project.as_ref().unwrap();
            let key = |piece| {
                let found = project.designs[0].pieces.iter().find(|p| p.piece == piece);
                found.unwrap().key.clone().unwrap()
            };
            (project.seams.iter())
                .filter(|s| s.fold != 0.0)
                .map(|s| {
                    (
                        vec![key(s.a.piece), key(s.b.piece)],
                        s.a.mirrored,
                        s.b.mirrored,
                    )
                })
                .collect()
        };
        let folded = joins(&engine);
        set_detail(&mut engine, id, "neckline", Some("neckline-round"));
        for now in joins(&engine) {
            assert!(folded.contains(&now), "seam {k}: {now:?} is not {folded:?}");
        }
        engine.apply(Command::Undo).unwrap();
        engine.apply(Command::Undo).unwrap();
    }
}

fn waistcoat(chart: &str, size: &str, options: &[(&str, &str)]) -> Snapshot {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "P".into() })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: "waistcoat".into(),
            size: DesignSize::Chart {
                chart: chart.into(),
                size: size.into(),
            },
            options: options
                .iter()
                .map(|(n, v)| ((*n).into(), OptionValue::Choice((*v).into())))
                .collect(),
            names: names(),
        })
        .unwrap();
    engine.snapshot()
}

/// v2 ticket 35: every seam of the waistcoat has the same length on both sides, for women
/// (princess seams) and men (a plain front) at every size.
#[test]
fn the_waistcoats_seams_have_the_same_length_on_both_sides() {
    for (chart, shaping, pieces) in [("vn-women", "princess", 8), ("vn-men", "plain", 6)] {
        for size in ["S", "M", "L", "XL"] {
            let snapshot = waistcoat(chart, size, &[]);
            let project = snapshot.project.as_ref().unwrap();
            assert_eq!(project.pieces.len(), pieces, "{chart} {size}: {shaping}");
            for seam in &project.seams {
                let (a, b) = (seam.a.length, seam.b.length);
                println!("{chart} {size} {}: {a:.1} {b:.1}", seam.tag);
                assert!(
                    (a - b).abs() < 4.0,
                    "{chart} {size} {}: {a:.1} mm sewn to {b:.1} mm",
                    seam.tag
                );
            }
        }
    }
}

/// v2 ticket 35: a man's size takes the plain front, a woman's the princess seams, and the
/// panel shows which; a choice that the user made stays.
#[test]
fn the_waistcoats_front_follows_the_size_chart_until_the_user_chooses() {
    let shaping = |snapshot: &Snapshot| {
        let option = design(snapshot)
            .options
            .iter()
            .find(|o| o.name == "shaping")
            .unwrap();
        match &option.kind {
            crate::template::ResolvedOptionKind::Choice { value, .. } => value.clone(),
            _ => panic!("a choice"),
        }
    };
    assert_eq!(shaping(&waistcoat("vn-women", "M", &[])), "princess");
    assert_eq!(shaping(&waistcoat("vn-men", "M", &[])), "plain");
    // A man's own measurements (one of the chart's changed) keep the plain front.
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "P".into() })
        .unwrap();
    let mut measurements = crate::template::size_chart("vn-men")
        .and_then(|c| c.measurements("M"))
        .unwrap();
    measurements.waist += 1.0;
    engine
        .apply(Command::AddDesign {
            template: "waistcoat".into(),
            size: DesignSize::Body { measurements },
            options: Default::default(),
            names: names(),
        })
        .unwrap();
    assert_eq!(shaping(&engine.snapshot()), "plain");
    let chosen = waistcoat("vn-men", "M", &[("shaping", "princess")]);
    assert_eq!(shaping(&chosen), "princess");
    assert_eq!(chosen.project.unwrap().pieces.len(), 8);
}

/// v2 ticket 35: the waistcoat takes no lining yet (it showed through where the fronts lap).
#[test]
fn the_waistcoat_takes_no_lining_yet() {
    for (chart, size) in [("vn-women", "M"), ("vn-men", "M")] {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "P".into() })
            .unwrap();
        engine
            .apply(Command::AddDesign {
                template: "waistcoat".into(),
                size: DesignSize::Chart {
                    chart: chart.into(),
                    size: size.into(),
                },
                options: Default::default(),
                names: names(),
            })
            .unwrap();
        let snapshot = engine.snapshot();
        assert_eq!(design(&snapshot).lining, None, "{chart}");
        assert_eq!(
            design(&snapshot).no_lining.as_deref(),
            Some("design.liningWaistcoat"),
            "{chart}"
        );
        let refused = engine.apply(Command::SetDesignLining {
            design: design(&snapshot).id,
            shorter: Some(30.0),
            names: BTreeMap::new(),
            fabric_name: "Lining".into(),
        });
        assert_eq!(
            refused.err(),
            Some(CommandError::LiningNotOffered),
            "{chart}"
        );
    }
}

/// v2 ticket 35: the back is cut from the lining fabric, the rest from the design's.
#[test]
fn the_waistcoats_back_is_cut_from_its_own_cloth() {
    let snapshot = waistcoat("vn-women", "M", &[]);
    let project = snapshot.project.as_ref().unwrap();
    let preset = |piece: &crate::PieceSnapshot| {
        let fabric = project.fabrics.iter().find(|f| Some(f.id) == piece.fabric);
        fabric.and_then(|f| f.preset.clone()).unwrap_or_default()
    };
    for piece in &project.pieces {
        let expected = if piece.name.starts_with("back") {
            "polyester-taffeta"
        } else {
            "wool-suiting"
        };
        assert_eq!(preset(piece), expected, "{}", piece.name);
    }
}

fn jacket(chart: &str, size: &str) -> Snapshot {
    jacket_with(chart, size, Default::default()).snapshot()
}

fn jacket_with(chart: &str, size: &str, options: BTreeMap<String, OptionValue>) -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "P".into() })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: "jacket".into(),
            size: DesignSize::Chart {
                chart: chart.into(),
                size: size.into(),
            },
            options,
            names: names(),
        })
        .unwrap();
    engine
}

/// v2 ticket 35: a man's size takes the plain front, and its new pieces have the names that the
/// command gives, not their template keys.
#[test]
fn the_pieces_that_a_mans_size_brings_have_their_names() {
    let mut engine = jacket_with("vn-women", "M", BTreeMap::new());
    let snapshot = engine.snapshot();
    let design = snapshot.project.as_ref().unwrap().designs[0].id;
    let snapshot = engine
        .apply(Command::SetDesignSize {
            design,
            size: DesignSize::Chart {
                chart: "vn-men".into(),
                size: "M".into(),
            },
            names: BTreeMap::from([("lapelPlainFrontLeft".into(), "Left front".into())]),
        })
        .unwrap();
    let pieces = &snapshot.project.as_ref().unwrap().pieces;
    assert!(pieces.iter().any(|piece| piece.name == "Left front"));
}

/// v2 ticket 35, step 2: the jacket's two-piece sleeve fits its armhole and itself at every
/// size: each straight seam has the same length on both sides, and each part of the cap is at
/// most 7 mm shorter and 25 mm longer than its part of the armhole.
#[test]
fn the_jackets_sleeve_fits_its_armhole() {
    let collarless = BTreeMap::from([(
        "neckline".to_owned(),
        OptionValue::Choice("collarless".to_owned()),
    )]);
    for (chart, options, pieces) in [
        ("vn-women", BTreeMap::new(), 17),
        ("vn-men", BTreeMap::new(), 15),
        ("vn-women", collarless.clone(), 12),
        ("vn-men", collarless, 10),
    ] {
        for size in ["S", "M", "L", "XL"] {
            let snapshot = jacket_with(chart, size, options.clone()).snapshot();
            let project = snapshot.project.as_ref().unwrap();
            assert_eq!(project.pieces.len(), pieces, "{chart} {size}");
            // The pieces are named by their template keys.
            let sleeve = |id| {
                let piece = project.pieces.iter().find(|p| p.id == id).unwrap();
                piece.name.contains("Sleeve")
            };
            for seam in &project.seams {
                let (a, b) = (seam.a.length, seam.b.length);
                let n = |id| {
                    project
                        .pieces
                        .iter()
                        .find(|p| p.id == id)
                        .unwrap()
                        .name
                        .clone()
                };
                println!(
                    "{chart} {size} {} {}-{}: {a:.1} {b:.1}",
                    seam.tag,
                    n(seam.a.piece),
                    n(seam.b.piece)
                );
                let fits = if sleeve(seam.a.piece) != sleeve(seam.b.piece) {
                    (-7.0..25.0).contains(&(a - b))
                } else {
                    (a - b).abs() < 4.0
                };
                assert!(
                    fits,
                    "{chart} {size} {}-{}: {a:.1} to {b:.1} mm",
                    n(seam.a.piece),
                    n(seam.b.piece)
                );
            }
        }
    }
}

/// v2 ticket 35: a jacket saved before the option `neckline` (file version 29) keeps no collar
/// when its size changes.
#[test]
fn a_version_29_jacket_stays_without_a_collar() {
    let collarless = BTreeMap::from([(
        "neckline".to_owned(),
        OptionValue::Choice("collarless".to_owned()),
    )]);
    let engine = jacket_with("vn-women", "M", collarless);
    let mut file: Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
    file["version"] = json!(29);
    file["project"]["designs"][0]["recipe"]
        .as_object_mut()
        .unwrap()
        .remove("options");
    let mut old = Engine::new();
    let opened = old.load(&serde_json::to_vec(&file).unwrap()).unwrap();
    let id = design(&opened).id;
    let larger = old
        .apply(Command::SetDesignSize {
            design: id,
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "XL".into(),
            },
            names: Default::default(),
        })
        .unwrap();
    assert_eq!(larger.project.unwrap().pieces.len(), 12);
}

/// v2 ticket 35, step 2: the jacket has no lining yet, and says so.
#[test]
fn the_jacket_takes_no_lining_yet() {
    let snapshot = jacket("vn-women", "M");
    assert_eq!(design(&snapshot).lining, None);
    assert_eq!(
        design(&snapshot).no_lining.as_deref(),
        Some("design.liningJacket")
    );
}

/// v2 ticket 35: the jacket goes round the hips. At the hip level, or at the hem of a jacket
/// that ends above it, its girth is the body's there and an ease more (3, 5 and 8 cm by fit,
/// assumed), for women and men and for bodies with hips far wider than the waist.
#[test]
fn the_jacket_goes_round_the_hips() {
    let template = crate::template::template("jacket").unwrap();
    let of = |chart: &str, size: &str| size_chart(chart).unwrap().measurements(size).unwrap();
    let mut bodies = Vec::new();
    for chart in ["vn-women", "vn-men"] {
        for size in ["S", "M", "L", "XL"] {
            bodies.push((format!("{chart} {size}"), of(chart, size)));
        }
    }
    for (chart, waist, hip) in [
        ("vn-women", 70.0, 122.0),
        ("vn-women", 62.0, 110.0),
        ("vn-men", 72.0, 115.0),
    ] {
        let mut body = of(chart, "M");
        (body.waist, body.hip) = (waist, hip);
        bodies.push((format!("{chart} {waist}/{hip}"), body));
    }
    let mut narrow = Vec::new();
    for (name, body) in &bodies {
        for (fit, ease) in [("fitted", 3.0), ("regular", 5.0), ("loose", 8.0)] {
            for shaping in ["princess", "plain"] {
                for below in [12.0, 18.0, 24.0] {
                    let options = BTreeMap::from([
                        ("fit".to_owned(), choice(fit)),
                        ("shaping".to_owned(), choice(shaping)),
                        ("belowWaist".to_owned(), OptionValue::Number(below)),
                    ]);
                    let drafted = draft(template, body, options, None).unwrap().0;
                    // A point of a drawn piece, cm.
                    let at = |piece: &str, point: &str| {
                        let piece = drafted
                            .pieces
                            .iter()
                            .find(|p| !p.mirror && p.piece.eq_ignore_ascii_case(piece))
                            .unwrap_or_else(|| panic!("no {piece}"));
                        let (_, at) = piece.points.iter().find(|(n, _)| n == point).unwrap();
                        (at.x / 10.0, at.y / 10.0)
                    };
                    let front = if shaping == "princess" {
                        "lapelCentreFront"
                    } else {
                        "lapelFront"
                    };
                    let side = if shaping == "princess" {
                        "sideFront"
                    } else {
                        front
                    };
                    // The center front is the overlap (2 cm) inside the front edge.
                    let middle = at(front, "V").0 + 2.0;
                    let hem = at("back", "Hb").0 - at("back", "Bh").0 + at(side, "Hf").0 - middle;
                    let waist = at("back", "Wb").0 - at("back", "Bw").0 + at(side, "Wf").0 - middle;
                    let (hem, waist) = if shaping == "princess" {
                        (
                            hem - (at(side, "Hs1").0 - at(front, "Hc1").0),
                            waist - (at(side, "Ws").0 - at(front, "Wc").0),
                        )
                    } else {
                        (hem, waist)
                    };
                    // Twice: both sides of the body.
                    let (hem, waist) = (2.0 * hem, 2.0 * waist);
                    let depth = body.hip / 5.0 + 1.0;
                    let level = (below / depth).min(1.0);
                    let there = waist + (hem - waist) * (depth / below).min(1.0);
                    let needed = body.waist + (body.hip - body.waist) * level + ease;
                    if there < needed - 0.05 {
                        narrow.push(format!(
                            "{name} {fit} {shaping} {below}: {there:.1} of {needed:.1} cm"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        narrow.is_empty(),
        "{} too narrow:\n{}",
        narrow.len(),
        narrow.join("\n")
    );
}

/// v2 ticket 35: a seam of the jacket has the same seam allowance on both sides.
#[test]
fn the_jackets_seams_have_one_allowance_on_both_sides() {
    let template = crate::template::template("jacket").unwrap();
    for (chart, shaping) in [("vn-women", "princess"), ("vn-men", "plain")] {
        let body = size_chart(chart).unwrap().measurements("M").unwrap();
        for neckline in ["lapel", "collarless"] {
            let options = BTreeMap::from([
                ("shaping".to_owned(), choice(shaping)),
                ("neckline".to_owned(), choice(neckline)),
            ]);
            let drafted = draft(template, &body, options, None).unwrap().0;
            for seam in &drafted.seams {
                let [a, b] = [seam.a, seam.b].map(|side| {
                    let piece = &drafted.pieces[side.piece];
                    let own = piece
                        .segment_allowances
                        .iter()
                        .find(|(s, _)| *s == side.from);
                    (&piece.key, own.map_or(piece.allowance, |(_, a)| *a))
                });
                // A pocket welt is sewn onto the front, not into a seam of it.
                if !a.0.starts_with("welt") && !b.0.starts_with("welt") {
                    assert_eq!(a.1, b.1, "{chart} {neckline}: {} and {}", a.0, b.0);
                }
            }
        }
    }
}

/// Drafts `template` in `size` with every choice and, together, every number at each of its ends
/// (which may depend on the choices and the measurements).
fn draft_at_every_end(template: &str, size: &DesignSize) -> usize {
    let draft = |options: &BTreeMap<String, OptionValue>| {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "P".into() })
            .unwrap();
        engine
            .apply(Command::AddDesign {
                template: template.into(),
                size: size.clone(),
                options: options.clone(),
                names: names(),
            })
            .unwrap_or_else(|e| panic!("{template} {size:?} {options:?}: {e:?}"));
        engine.snapshot()
    };
    let resolved = |snapshot: &Snapshot| design(snapshot).options.clone();
    let mut choices = vec![BTreeMap::new()];
    for option in resolved(&draft(&BTreeMap::new())) {
        if let ResolvedOptionKind::Choice { choices: of, .. } = option.kind {
            choices = choices
                .iter()
                .flat_map(|set| {
                    of.iter().map(|value| {
                        let mut set = set.clone();
                        set.insert(option.name.clone(), choice(value));
                        set
                    })
                })
                .collect();
        }
    }
    let mut drafts = 0;
    for set in choices {
        let numbers: Vec<(String, [f64; 2])> = resolved(&draft(&set))
            .into_iter()
            .filter_map(|option| match option.kind {
                ResolvedOptionKind::Number { min, max, .. } => Some((option.name, [min, max])),
                ResolvedOptionKind::Choice { .. } => None,
            })
            .collect();
        for ends in 0..1_u32 << numbers.len() {
            let mut set = set.clone();
            for (i, (name, range)) in numbers.iter().enumerate() {
                let value = range[(ends >> i & 1) as usize];
                set.insert(name.clone(), OptionValue::Number(value));
            }
            draft(&set);
            drafts += 1;
        }
    }
    drafts
}

/// v2 ticket 35: the waistcoat and the jacket draft at the ends of all their sliders together, at
/// the smallest and the largest size and for bodies far from the charts.
#[test]
fn the_waistcoat_and_the_jacket_draft_at_every_end_of_their_sliders() {
    let mut sizes = Vec::new();
    for chart in ["vn-women", "vn-men"] {
        for size in ["S", "XL"] {
            sizes.push(DesignSize::Chart {
                chart: chart.into(),
                size: size.into(),
            });
        }
        let kind = DesignSize::Chart {
            chart: chart.into(),
            size: "M".into(),
        }
        .measurements()
        .unwrap()
        .kind;
        // height, bust, waist, hip, neck, shoulder, back length, arm length
        for [
            height,
            bust,
            waist,
            hip,
            neck,
            shoulder,
            back_length,
            arm_length,
        ] in [
            [150.0, 76.0, 56.0, 82.0, 29.0, 34.0, 32.0, 48.0],
            [195.0, 124.0, 112.0, 128.0, 46.0, 48.0, 50.0, 70.0],
            [195.0, 80.0, 62.0, 86.0, 34.0, 38.0, 48.0, 68.0],
            [150.0, 120.0, 108.0, 124.0, 42.0, 42.0, 34.0, 50.0],
            [165.0, 112.0, 72.0, 100.0, 36.0, 40.0, 38.0, 56.0],
            [165.0, 86.0, 96.0, 92.0, 38.0, 40.0, 40.0, 58.0],
            [165.0, 92.0, 70.0, 122.0, 35.0, 38.0, 40.0, 56.0],
            [178.0, 116.0, 80.0, 94.0, 43.0, 48.0, 46.0, 64.0],
        ] {
            let mut measurements =
                toile_avatar::Measurements::proportional_of(kind, height, bust, waist, hip);
            for (measurement, value) in [
                (Measurement::Neck, neck),
                (Measurement::Shoulder, shoulder),
                (Measurement::BackLength, back_length),
                (Measurement::ArmLength, arm_length),
            ] {
                measurements.set_value(measurement, value);
            }
            match measurements.check() {
                Ok(()) => sizes.push(DesignSize::Body { measurements }),
                Err(e) => println!("not a body: {chart} {height} {bust} {waist} {hip}: {e:?}"),
            }
        }
    }
    println!("{} sizes", sizes.len());
    assert!(sizes.len() >= 12, "{} sizes", sizes.len());
    for size in &sizes {
        for template in ["waistcoat", "jacket"] {
            assert!(draft_at_every_end(template, size) >= 8);
        }
    }
}
