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
            weight: Weight::Light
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

/// A version 24 file: a piece with an interfacing and a strip.
#[test]
fn the_version_24_fields_are_saved_and_read_back() {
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

/// A version 24 file as written: a piece with an interfacing, and its lining.
const VERSION_24: &str = r#"{
  "format": "toile",
  "version": 24,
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
fn a_version_24_file_opens() {
    let mut engine = Engine::new();
    engine.load(VERSION_24.as_bytes()).unwrap();
    let [front, lining] = [0, 1].map(|i| engine.pieces().nth(i).unwrap());
    assert_eq!(front.interfacing(), Some(Weight::Medium));
    assert_eq!(front.interfaced_edges().count(), 1);
    assert!(lining.is_lining() && lining.traced_from() == ["Front"]);
}
