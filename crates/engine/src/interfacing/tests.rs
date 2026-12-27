use super::*;
use crate::command::Command;
use crate::design::{DesignNames, DesignSize};
use crate::{Engine, FILE_VERSION};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn square() -> (Engine, PieceId, Vec<PointId>) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddPiece {
            points: vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0), p(0.0, 100.0)],
            name: "Piece".into(),
        })
        .unwrap();
    let piece = engine.pieces().next().unwrap();
    let (id, points) = (
        piece.id(),
        piece.outline().iter().map(|s| s.start).collect(),
    );
    (engine, id, points)
}

fn strips(engine: &Engine, id: PieceId) -> Vec<Strip> {
    engine
        .piece(id)
        .unwrap()
        .interfaced_edges()
        .copied()
        .collect()
}

#[test]
fn a_piece_and_an_edge_get_an_interfacing_in_one_undo_step_each() {
    let (mut engine, id, points) = square();
    engine
        .apply(Command::SetInterfacing {
            pieces: vec![id],
            weight: Some(Weight::Firm),
        })
        .unwrap();
    engine
        .apply(Command::SetEdgeInterfacing {
            segment: points[1],
            width: 30.0,
            weight: Some(Weight::Light),
        })
        .unwrap();
    assert_eq!(engine.piece(id).unwrap().interfacing(), Some(Weight::Firm));
    assert_eq!(
        strips(&engine, id),
        [Strip {
            from: points[1],
            to: points[2],
            width: 30.0,
            weight: Weight::Light,
            not_draped: false,
        }]
    );
    let lines = engine.piece(id).unwrap().strip_lines(0.1);
    assert_eq!(
        lines,
        [(vec![p(100.0, 0.0), p(100.0, 100.0)], 30.0, Weight::Light)]
    );
    engine.apply(Command::Undo).unwrap();
    assert!(strips(&engine, id).is_empty());
    engine.apply(Command::Undo).unwrap();
    assert_eq!(engine.piece(id).unwrap().interfacing(), None);
    assert!(
        !String::from_utf8(engine.save().unwrap())
            .unwrap()
            .contains("interfac")
    );
}

#[test]
fn a_strip_stays_with_its_edge_and_a_width_out_of_range_is_refused() {
    let (mut engine, id, points) = square();
    for width in [1.0, 500.0, f64::NAN] {
        assert_eq!(
            engine.apply(Command::SetEdgeInterfacing {
                segment: points[0],
                width,
                weight: Some(Weight::Light),
            }),
            Err(CommandError::InterfacingWidthNotValid)
        );
    }
    engine
        .apply(Command::SetEdgeInterfacing {
            segment: points[0],
            width: 30.0,
            weight: Some(Weight::Light),
        })
        .unwrap();
    engine
        .apply(Command::InsertPoint {
            segment: points[0],
            t: 0.5,
        })
        .unwrap();
    let line = &engine.piece(id).unwrap().strip_lines(0.1)[0].0;
    assert_eq!(line, &[p(0.0, 0.0), p(50.0, 0.0), p(100.0, 0.0)]);
}

/// A version 26 file: a piece with an interfacing and a strip.
#[test]
fn the_version_26_fields_are_saved_and_read_back() {
    let (mut engine, id, points) = square();
    engine
        .apply(Command::SetInterfacing {
            pieces: vec![id],
            weight: Some(Weight::Medium),
        })
        .unwrap();
    engine
        .apply(Command::SetEdgeInterfacing {
            segment: points[2],
            width: 25.0,
            weight: Some(Weight::Firm),
        })
        .unwrap();
    let bytes = engine.save().unwrap();
    let file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(file["version"], serde_json::json!(FILE_VERSION));
    assert_eq!(file["project"]["pieces"][0]["interfacing"], "medium");
    assert_eq!(
        file["project"]["pieces"][0]["interfacedEdges"],
        serde_json::json!([{ "from": points[2], "to": points[3], "width": 25.0, "weight": "firm" }])
    );
    let mut copy = Engine::new();
    copy.load(&bytes).unwrap();
    assert_eq!(copy.piece(id), engine.piece(id));
}

#[test]
fn the_shirt_names_its_placket_stand_and_cuffs_and_a_change_of_size_keeps_the_users_choice() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let size = |size: &str| DesignSize::Chart {
        chart: "vn-women".into(),
        size: size.into(),
    };
    engine
        .apply(Command::AddDesign {
            template: "shirt".into(),
            size: size("M"),
            options: Default::default(),
            names: DesignNames {
                design: "Shirt".into(),
                fabric: "Poplin".into(),
                pieces: Default::default(),
            },
        })
        .unwrap();
    let find = |engine: &Engine, key: &str| {
        engine
            .pieces()
            .find(|p| p.name() == key)
            .unwrap_or_else(|| panic!("{key}"))
            .clone()
    };
    for key in ["frontLeft", "frontRight"] {
        let front = find(&engine, key);
        let lines = front.strip_lines(0.5);
        assert_eq!(lines.len(), 1, "{key}");
        assert_eq!((lines[0].1, lines[0].2), (30.0, Weight::Light));
    }
    assert_eq!(
        find(&engine, "standCollar").interfacing(),
        Some(Weight::Medium)
    );
    let cuffs: Vec<_> = (engine.pieces())
        .filter(|p| p.name().starts_with("cuff"))
        .map(|p| p.interfacing())
        .collect();
    assert_eq!(cuffs, [Some(Weight::Medium); 2]);
    // The 3D view drapes the stand's only: the placket's and the cuffs' are in the pattern.
    assert!(find(&engine, "standCollar").interfacing_draped());
    assert!(!find(&engine, "frontLeft").interfacing_draped());
    assert!(!find(&engine, "cuffLeft").interfacing_draped());

    let front = find(&engine, "frontLeft");
    engine
        .apply(Command::SetInterfacing {
            pieces: vec![front.id()],
            weight: Some(Weight::Firm),
        })
        .unwrap();
    let design = engine.snapshot().project.unwrap().designs[0].id;
    engine
        .apply(Command::SetDesignSize {
            design,
            size: size("XL"),
            names: Default::default(),
        })
        .unwrap();
    let after = find(&engine, "frontLeft");
    assert!(
        after.interfacing_draped(),
        "the user's own choice is draped"
    );
    assert!(!find(&engine, "frontRight").interfacing_draped());
    assert_eq!(after.interfacing(), Some(Weight::Firm));
    assert_eq!(after.strip_lines(0.5).len(), 1);
}

#[test]
fn the_pattern_and_the_tech_pack_list_the_interfacing() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: "shirt".into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: Default::default(),
            names: DesignNames {
                design: "Shirt".into(),
                fabric: "Poplin".into(),
                pieces: Default::default(),
            },
        })
        .unwrap();
    // The user's own choice for the back shows too, at every size.
    let back = engine
        .pieces()
        .find(|p| p.name() == "back" || p.name() == "backLower");
    let back = back.expect("a back").id();
    engine
        .apply(Command::SetInterfacing {
            pieces: vec![back],
            weight: Some(Weight::Firm),
        })
        .unwrap();
    let sizes = ["S".to_owned(), "XL".to_owned()];
    let pattern = engine.pattern(Some(&sizes)).unwrap();
    let front = pattern
        .pieces
        .iter()
        .find(|p| p.key.as_deref() == Some("front"));
    let front = front.unwrap();
    assert_eq!(front.strips.len(), 1);
    // The strip's inner side is a line 30 mm inside the opening, at each size.
    for variant in &front.variants {
        let opening = variant
            .stitch
            .chunks(2)
            .map(|p| p[0])
            .fold(f64::MIN, f64::max);
        assert!(
            (variant.lines.iter())
                .any(|l| l.chunks(2).all(|p| (opening - p[0] - 30.0).abs() < 0.1))
                || (variant.lines.iter()).any(|l| {
                    let left = variant
                        .stitch
                        .chunks(2)
                        .map(|p| p[0])
                        .fold(f64::MAX, f64::min);
                    l.chunks(2).all(|p| (p[0] - left - 30.0).abs() < 0.1)
                }),
            "{:?}",
            variant.lines
        );
    }
    assert!(
        pattern
            .pieces
            .iter()
            .any(|p| p.interfacing == Some(Weight::Firm))
    );
    let design = engine.snapshot().project.unwrap().designs[0].id;
    let pack = engine.tech_pack(design).unwrap();
    let front = pack.pieces.iter().find(|p| p.key == "front").unwrap();
    assert_eq!((front.strips.len(), front.strips[0].width), (1, 30.0));
}

/// A version 26 file as written: a piece with an interfacing, and its lining.
const VERSION_26: &str = r#"{
  "format": "toile",
  "version": 26,
  "nextId": 12,
  "project": {
    "name": "Lined",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": { "2": { "x": 0.0, "y": 0.0 }, "3": { "x": 100.0, "y": 0.0 }, "4": { "x": 100.0, "y": 100.0 } },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } }
        ],
        "internalLines": [],
        "notches": [],
        "grainline": { "angle": 0.0, "placement": null },
        "meshEdgeLength": 20.0,
        "placement": null,
        "allowance": { "width": 10.0, "segments": {} },
        "interfacing": "medium",
        "interfacedEdges": [{ "from": 3, "to": 4, "width": 25.0, "weight": "firm" }]
      },
      {
        "id": 5,
        "name": "Front lining",
        "points": { "6": { "x": 0.0, "y": 0.0 }, "7": { "x": 100.0, "y": 0.0 }, "8": { "x": 100.0, "y": 70.0 } },
        "outline": [
          { "start": 6, "curve": { "type": "line" } },
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } }
        ],
        "internalLines": [],
        "notches": [],
        "grainline": { "angle": 0.0, "placement": null },
        "meshEdgeLength": 20.0,
        "placement": null,
        "allowance": { "width": 10.0, "segments": {} },
        "tracedFrom": ["Front"],
        "lining": true
      }
    ],
    "seams": [],
    "fabrics": [],
    "mannequin": {
      "kind": "female",
      "height": 175.0,
      "bust": 88.0,
      "waist": 70.0,
      "hip": 96.0,
      "neck": 39.4,
      "shoulder": 35.6,
      "backLength": 44.5,
      "armLength": 59.1,
      "underBust": 75.9,
      "upperArm": 26.1,
      "thigh": 50.8,
      "crotchHeight": 70.6
    }
  }
}"#;

#[test]
fn a_version_26_file_opens() {
    let mut engine = Engine::new();
    engine.load(VERSION_26.as_bytes()).unwrap();
    let [front, lining] = [0, 1].map(|i| engine.pieces().nth(i).unwrap());
    assert_eq!(front.interfacing(), Some(Weight::Medium));
    assert_eq!(front.interfaced_edges().count(), 1);
    assert!(lining.is_lining() && lining.traced_from() == ["Front"]);
}

fn strip(engine: &mut Engine, segment: PointId, width: f64, weight: Option<Weight>) {
    engine
        .apply(Command::SetEdgeInterfacing {
            segment,
            width,
            weight,
        })
        .unwrap();
}

/// The drawn edges of the strips of a piece, each as its points.
fn edges(engine: &Engine, id: PieceId) -> Vec<Vec<(i64, i64)>> {
    let mut out: Vec<Vec<_>> = engine
        .piece(id)
        .unwrap()
        .strip_lines(0.1)
        .into_iter()
        .map(|(line, _, _)| {
            line.iter()
                .map(|p| (p.x.round() as i64, p.y.round() as i64))
                .collect()
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_mirrored_piece_has_its_strip_on_the_opposite_edge() {
    let (mut engine, id, points) = square();
    strip(&mut engine, points[1], 20.0, Some(Weight::Light));
    assert_eq!(edges(&engine, id), [[(100, 0), (100, 100)]]);
    engine
        .apply(Command::MirrorPieces {
            pieces: vec![id],
            axis: crate::reshape::MirrorAxis::Horizontal,
        })
        .unwrap();
    assert_eq!(edges(&engine, id), [[(0, 100), (0, 0)]]);
}

#[test]
fn a_join_keeps_the_other_strips_and_drops_those_of_the_seam() {
    let (mut engine, a, points) = square();
    engine
        .apply(Command::AddPiece {
            points: vec![
                p(150.0, 0.0),
                p(250.0, 0.0),
                p(250.0, 100.0),
                p(150.0, 100.0),
            ],
            name: "Other".into(),
        })
        .unwrap();
    let other = engine.pieces().nth(1).unwrap();
    let (b, theirs): (_, Vec<PointId>) = (
        other.id(),
        other.outline().iter().map(|s| s.start).collect(),
    );
    // One strip on each edge of the seam, one on another edge of each piece.
    strip(&mut engine, points[1], 20.0, Some(Weight::Light));
    strip(&mut engine, points[3], 20.0, Some(Weight::Medium));
    strip(&mut engine, theirs[3], 20.0, Some(Weight::Light));
    strip(&mut engine, theirs[1], 30.0, Some(Weight::Firm));
    engine
        .apply(Command::SetInterfacing {
            pieces: vec![b],
            weight: Some(Weight::Medium),
        })
        .unwrap();
    engine
        .apply(Command::AddSeam {
            a: crate::seam::EdgeSpan {
                piece: a,
                from: points[1],
                to: points[2],
                mirrored: false,
            },
            b: crate::seam::EdgeSpan {
                piece: b,
                from: theirs[3],
                to: theirs[0],
                mirrored: false,
            },
        })
        .unwrap();
    let seam = engine.snapshot().project.unwrap().seams[0].id;
    engine.apply(Command::JoinSeam { seam }).unwrap();
    let joined = engine.pieces().next().unwrap().id();
    // Mine on the left edge, the other's on its right edge, moved with it.
    assert_eq!(
        edges(&engine, joined),
        [[(0, 100), (0, 0)], [(200, 0), (200, 100)]]
    );
    assert_eq!(
        engine.piece(joined).unwrap().interfacing(),
        Some(Weight::Medium)
    );
}

#[test]
fn a_cut_splits_a_strip_between_the_two_pieces() {
    let (mut engine, id, points) = square();
    strip(&mut engine, points[0], 20.0, Some(Weight::Light));
    engine
        .apply(Command::CutPiece {
            piece: id,
            points: vec![p(40.0, 0.0), p(40.0, 100.0)],
        })
        .unwrap();
    let mut all: Vec<_> = engine
        .pieces()
        .map(|piece| edges(&engine, piece.id()))
        .collect();
    all.sort();
    // One part has 40 mm of the top edge (it is moved aside), the other 60 mm.
    let (left, right) = (vec![vec![(-40, 0), (0, 0)]], vec![vec![(40, 0), (100, 0)]]);
    assert_eq!(all, [left, right]);
}

#[test]
fn a_strip_is_changed_and_removed_from_any_edge_it_covers() {
    let (mut engine, id, points) = square();
    strip(&mut engine, points[0], 30.0, Some(Weight::Light));
    engine
        .apply(Command::InsertPoint {
            segment: points[0],
            t: 0.5,
        })
        .unwrap();
    let added = engine.piece(id).unwrap().outline()[1].start;
    strip(&mut engine, added, 40.0, Some(Weight::Firm));
    let now = strips(&engine, id);
    assert_eq!(
        (now.len(), now[0].from, now[0].to),
        (1, points[0], points[1])
    );
    assert_eq!((now[0].width, now[0].weight), (40.0, Weight::Firm));
    strip(&mut engine, added, 40.0, None);
    assert!(strips(&engine, id).is_empty());
}

fn design(template: &str, options: &[(&str, &str)]) -> (Engine, crate::DesignId) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: options
                .iter()
                .map(|&(name, value)| {
                    (
                        name.into(),
                        crate::template::OptionValue::Choice(value.into()),
                    )
                })
                .collect(),
            names: DesignNames {
                design: "Design".into(),
                fabric: "Fabric".into(),
                pieces: Default::default(),
            },
        })
        .unwrap();
    let id = engine.snapshot().project.unwrap().designs[0].id;
    (engine, id)
}

fn named<'a>(engine: &'a Engine, name: &str) -> &'a Piece {
    engine
        .pieces()
        .find(|p| p.name() == name)
        .unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn a_change_of_one_strip_leaves_the_templates_others_out_of_the_3d_view() {
    let (mut engine, _) = design("shirt", &[]);
    let front = named(&engine, "frontLeft");
    let hem = front
        .outline()
        .iter()
        .map(|s| s.start)
        .find(|&s| strips(&engine, front.id()).iter().all(|x| x.from != s))
        .unwrap();
    let placket = strips(&engine, front.id())[0];
    assert!(!front.strip_draped(&placket));
    strip(&mut engine, hem, 20.0, Some(Weight::Light));
    let front = named(&engine, "frontLeft");
    let now = strips(&engine, front.id());
    assert_eq!(now.len(), 2);
    for s in now {
        assert_eq!(front.strip_draped(&s), s.from == hem, "{s:?}");
    }
    assert_eq!(front.draped_strip_lines(0.5).len(), 1);
}

#[test]
fn the_users_interfacing_stays_when_a_design_change_adds_points() {
    let (mut engine, id) = design("a-line-skirt", &[]);
    let front = named(&engine, "skirtFront");
    let count = front.outline().len();
    let waist = front.outline()[0].start;
    strip(&mut engine, waist, 25.0, Some(Weight::Firm));
    let line = edges(&engine, named(&engine, "skirtFront").id());
    engine
        .apply(Command::SetDesignDetail {
            design: id,
            attach: "side".into(),
            detail: Some("slit-side-skirt".into()),
            names: Default::default(),
        })
        .unwrap();
    let front = named(&engine, "skirtFront");
    assert_ne!(front.outline().len(), count, "the slit adds points");
    let now = strips(&engine, front.id());
    assert_eq!(now.len(), 1, "{now:?}");
    assert_eq!((now[0].width, now[0].weight), (25.0, Weight::Firm));
    assert_eq!(edges(&engine, front.id()), line);
}

#[test]
fn interfacing_on_the_second_copy_only_is_in_the_pattern_and_the_tech_pack() {
    let (mut engine, id) = design("shirt", &[]);
    let back = engine
        .pieces()
        .find(|p| p.name() == "cuffRight")
        .unwrap()
        .id();
    engine
        .apply(Command::SetInterfacing {
            pieces: vec![back],
            weight: Some(Weight::Firm),
        })
        .unwrap();
    let pattern = engine.pattern(None).unwrap();
    let cuff = pattern
        .pieces
        .iter()
        .find(|p| p.key.as_deref() == Some("cuff"))
        .unwrap();
    assert_eq!(cuff.interfacing, Some(Weight::Firm));
    let pack = engine.tech_pack(id).unwrap();
    let cuff = pack.pieces.iter().find(|p| p.key == "cuff").unwrap();
    assert_eq!(cuff.interfacing, Some(Weight::Firm));
}

#[test]
fn the_inner_line_of_a_strip_stays_in_the_piece_at_a_sharp_corner() {
    let (mut engine, _, _) = square();
    engine
        .apply(Command::AddPiece {
            // A corner of 27 degrees at (200, 0).
            points: vec![p(200.0, 0.0), p(400.0, 0.0), p(400.0, 100.0)],
            name: "Point".into(),
        })
        .unwrap();
    let piece = engine.pieces().nth(1).unwrap();
    let (id, top) = (piece.id(), piece.outline()[0].start);
    strip(&mut engine, top, 30.0, Some(Weight::Light));
    let piece = engine.piece(id).unwrap();
    let outline = piece.path();
    let lines = piece.strip_inner_lines(0.1);
    assert_eq!(lines.len(), 1);
    for &point in &lines[0] {
        assert!(
            outline.contains(point, 0.1) || outline.distance_to(point, 0.1) < 0.2,
            "{point:?}"
        );
    }
}

/// The edges of a piece that have an elastic and those that have a strip, each as its two ends.
fn both(piece: &crate::Piece) -> [Vec<[(i64, i64); 2]>; 2] {
    let ends = |line: &[Point]| {
        let at = |p: &Point| (p.x.round() as i64, p.y.round() as i64);
        let mut ends = [at(&line[0]), at(&line[line.len() - 1])];
        ends.sort();
        ends
    };
    let mut elastic: Vec<_> = piece
        .elastic_bands()
        .iter()
        .map(|b| ends(&b.path))
        .collect();
    let mut strips: Vec<_> = piece.strip_lines(0.1).iter().map(|s| ends(&s.0)).collect();
    elastic.sort();
    strips.sort();
    [elastic, strips]
}

fn elastic_and_strip(engine: &mut Engine, segment: PointId) {
    strip(engine, segment, 20.0, Some(Weight::Light));
    engine
        .apply(Command::SetElastic {
            segments: vec![segment],
            lines: Vec::new(),
            ratio: Some(0.8),
        })
        .unwrap();
}

/// Every piece has its elastic and its strip on the same edges; how many there are.
fn together(engine: &Engine, after: &str) -> usize {
    engine
        .pieces()
        .map(|piece| {
            let [elastic, strips] = both(piece);
            assert_eq!(elastic, strips, "{after}: {}", piece.name());
            elastic.len()
        })
        .sum()
}

#[test]
fn an_edge_keeps_its_elastic_and_its_strip_through_the_edits() {
    // v2 tickets 27 and 37.
    let (mut engine, id, points) = square();
    elastic_and_strip(&mut engine, points[0]);
    assert_eq!(together(&engine, "set"), 1);
    engine
        .apply(Command::MirrorPieces {
            pieces: vec![id],
            axis: crate::reshape::MirrorAxis::Horizontal,
        })
        .unwrap();
    assert_eq!(together(&engine, "mirror"), 1);
    engine.apply(Command::Undo).unwrap();
    engine
        .apply(Command::DuplicatePieces { pieces: vec![id] })
        .unwrap();
    assert_eq!(together(&engine, "copy"), 2);
    engine.apply(Command::Undo).unwrap();
    engine
        .apply(Command::CutPiece {
            piece: id,
            points: vec![p(40.0, 0.0), p(40.0, 100.0)],
        })
        .unwrap();
    assert_eq!(together(&engine, "cut"), 2);
    // The two parts joined again along the cut.
    let seam = engine.snapshot().project.unwrap().seams[0].id;
    engine.apply(Command::JoinSeam { seam }).unwrap();
    assert!(together(&engine, "join") >= 1);
    assert_eq!(engine.pieces().count(), 1);
}

#[test]
fn a_remake_keeps_the_templates_elastic_and_the_users_strip_on_the_waist() {
    let (mut engine, id) = design("leggings", &[]);
    let waist = named(&engine, "leggingsFrontLeft").outline()[0].start;
    strip(&mut engine, waist, 25.0, Some(Weight::Light));
    let check = |engine: &Engine| {
        let [elastic, strips] = both(named(engine, "leggingsFrontLeft"));
        assert_eq!(elastic.len(), 1);
        assert_eq!(elastic, strips);
    };
    check(&engine);
    engine
        .apply(Command::SetDesignSize {
            design: id,
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "L".into(),
            },
            names: Default::default(),
        })
        .unwrap();
    check(&engine);
}
