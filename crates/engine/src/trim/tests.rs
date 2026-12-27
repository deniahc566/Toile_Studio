//! Tests of the trims (v2 ticket 17): the file, the template format, the commands, the lines on
//! the pattern, the remake of a design and the list for the tech pack. Buttons and a zip come
//! from a template that lives only here.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::*;
use crate::design::{DesignNames, DesignSize};
use crate::template::{OptionValue, Template, TemplateErrorKind, template};
use crate::{PointId, Snapshot};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// A garment with buttons and a zip, which no built-in template has yet: a front (a rectangle of
/// 40 × 60 cm on the fold at its center) and a back with a center seam of two halves.
const PLACKET: &str = r#"{
  "format": "toile-template", "formatVersion": 1, "id": "placket-test", "version": 1,
  "measurements": ["bust"],
  "options": [{ "name": "length", "min": 40, "max": 80, "default": 60 }],
  "points": [
    { "name": "A", "x": 0, "y": 0, "source": "assumed" },
    { "name": "B", "x": 20, "y": 0, "source": "assumed" },
    { "name": "C", "x": 20, "y": "length", "source": "assumed" },
    { "name": "D", "x": 0, "y": "length", "source": "assumed" }
  ],
  "pieces": [
    {
      "key": "front", "outline": ["A", "B", "C", "D"],
      "edges": { "top": ["A", "B"], "side": ["B", "C"], "hem": ["C", "D"], "center": ["D", "A"] },
      "fold": ["D", "A"], "placement": { "point": "torso-front" }, "source": "assumed"
    },
    {
      "key": "back", "outline": ["A", "B", "C", "D"],
      "edges": { "side": ["B", "C"], "hem": ["C", "D"], "center": ["D", "A"] },
      "copies": [{ "key": "backRight" }, { "key": "backLeft", "mirror": true }],
      "source": "assumed"
    }
  ],
  "seams": [{ "a": "backRight.center", "b": { "edge": "backLeft.center", "reverse": true } }],
  "trims": [
    { "key": "frontButtons", "kind": "buttons", "on": ["front.center"], "start": true,
      "size": 1.2, "count": 12, "first": 3, "last": 2, "source": "assumed" },
    { "key": "backZip", "kind": "zip", "on": ["backRight.center"], "start": true,
      "length": "length / 2", "source": "assumed" },
    { "key": "hems", "kind": "topstitch", "on": ["front.hem"], "offset": 1.5, "rows": 2,
      "source": "assumed" },
    { "key": "hems", "kind": "topstitch", "on": ["backRight.hem", "backLeft.hem"], "offset": 9,
      "source": "assumed" }
  ]
}"#;

/// An engine with a project of one rectangle of 200 × 400 mm.
fn rectangle() -> (Engine, PieceId, Vec<PointId>) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddPiece {
            points: vec![p(0.0, 0.0), p(200.0, 0.0), p(200.0, 400.0), p(0.0, 400.0)],
            name: "Piece".into(),
        })
        .unwrap();
    let piece = engine.pieces().next().unwrap();
    let points = piece.outline().iter().map(|s| s.start).collect();
    let id = piece.id();
    (engine, id, points)
}

const BUTTONS: TrimSpec = TrimSpec::Buttons {
    size: 12.0,
    row: ButtonRow::Count(5),
    first: 20.0,
    last: 20.0,
    offset: 10.0,
};

#[test]
fn a_line_runs_from_the_top_of_its_edge_with_the_normal_into_the_piece() {
    let (engine, piece, points) = rectangle();
    let shape = engine.piece(piece).unwrap();
    // The left edge goes up in outline order (clockwise): the line starts at its top.
    let left = edge_line(shape, &EdgeSpan::new(piece, points[3], points[0])).unwrap();
    assert_eq!(left.points[0], p(0.0, 0.0));
    assert_eq!(*left.points.last().unwrap(), p(0.0, 400.0));
    assert!((left.length() - 400.0).abs() < 1e-9);
    let (at, down, inward) = left.sample(100.0);
    assert!(at.distance(p(0.0, 100.0)) < 1e-9);
    assert!(down.distance(p(0.0, 1.0)) < 1e-9);
    assert!(inward.distance(p(1.0, 0.0)) < 1e-9);
    // A level edge starts at its left end.
    let hem = edge_line(shape, &EdgeSpan::new(piece, points[2], points[3])).unwrap();
    assert_eq!(hem.points[0], p(0.0, 400.0));
    assert!(hem.sample(10.0).2.distance(p(0.0, -1.0)) < 1e-9);
    assert!(hem.offset(15.0).points[0].distance(p(0.0, 385.0)) < 1e-9);
}

#[test]
fn a_row_of_buttons_by_count_or_by_spacing() {
    let line = TrimLine {
        piece: PieceId(1),
        points: vec![p(0.0, 0.0), p(0.0, 400.0)],
        inward: vec![p(1.0, 0.0); 2],
        at: vec![0.0, 400.0],
    };
    assert_eq!(
        line.buttons(ButtonRow::Count(5), 20.0, 60.0),
        [20.0, 100.0, 180.0, 260.0, 340.0]
    );
    assert_eq!(line.buttons(ButtonRow::Count(1), 20.0, 60.0), [20.0]);
    assert_eq!(
        line.buttons(ButtonRow::Spacing(100.0), 30.0, 50.0),
        [30.0, 130.0, 230.0, 330.0]
    );
    // No room between the margins: one button in the middle.
    assert_eq!(line.buttons(ButtonRow::Count(5), 300.0, 300.0), [200.0]);
}

#[test]
fn a_trim_is_added_changed_and_deleted_in_one_undo_step_each() {
    let (mut engine, piece, points) = rectangle();
    let place = EdgeSpan::new(piece, points[3], points[0]);
    let added = engine
        .apply(Command::AddTrim {
            places: vec![place],
            spec: BUTTONS,
            color: None,
        })
        .unwrap();
    assert_eq!(added.undo.as_deref(), Some("undo.addTrim"));
    let trims = &added.project.as_ref().unwrap().trims;
    assert_eq!((trims.len(), trims[0].count), (1, 5));
    assert_eq!(trims[0].shown_color, "#ece6d8");
    let id = trims[0].id;
    let changed = engine
        .apply(Command::SetTrim {
            trim: id,
            spec: TrimSpec::Buttons {
                size: 20.0,
                row: ButtonRow::Spacing(100.0),
                first: 20.0,
                last: 20.0,
                offset: 10.0,
            },
            color: Some("#202020".into()),
        })
        .unwrap();
    assert_eq!(changed.undo.as_deref(), Some("undo.changeTrim"));
    assert_eq!(changed.project.as_ref().unwrap().trims[0].count, 4);
    // The same values again: no step.
    let again = engine
        .apply(Command::SetTrim {
            trim: id,
            spec: engine.trims()[0].spec,
            color: Some("#202020".into()),
        })
        .unwrap();
    assert_eq!(again.revision, changed.revision);
    // Out of range and another kind: refused, nothing changes.
    let error = engine
        .apply(Command::SetTrim {
            trim: id,
            spec: TrimSpec::Buttons {
                size: 100.0,
                row: ButtonRow::Count(5),
                first: 0.0,
                last: 0.0,
                offset: 0.0,
            },
            color: None,
        })
        .unwrap_err();
    assert_eq!(error, CommandError::TrimValueNotValid(TrimValue::Size));
    assert!(
        engine
            .apply(Command::SetTrim {
                trim: id,
                spec: TrimSpec::Topstitch {
                    offset: 10.0,
                    rows: 1
                },
                color: None,
            })
            .is_err()
    );
    let deleted = engine
        .apply(Command::DeleteTrims { trims: vec![id] })
        .unwrap();
    assert_eq!(deleted.undo.as_deref(), Some("undo.removeTrim"));
    assert!(engine.trims().is_empty());
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(undone.project, changed.project);
}

#[test]
fn a_trim_of_a_deleted_piece_or_point_goes() {
    let (mut engine, piece, points) = rectangle();
    engine
        .apply(Command::AddTrim {
            places: vec![EdgeSpan::new(piece, points[3], points[0])],
            spec: BUTTONS,
            color: None,
        })
        .unwrap();
    let gone = engine
        .apply(Command::DeletePoints {
            points: vec![points[0]],
        })
        .unwrap();
    assert!(gone.project.unwrap().trims.is_empty());
    engine.apply(Command::Undo).unwrap();
    assert_eq!(engine.trims().len(), 1);
    let gone = engine
        .apply(Command::DeletePieces {
            pieces: vec![piece],
        })
        .unwrap();
    assert!(gone.project.unwrap().trims.is_empty());
}

/// A version 17 file: a piece with no trim. A version 18 file: the same with a trim.
const VERSION_18: &str = r##"{
  "format": "toile",
  "version": 18,
  "nextId": 20,
  "project": {
    "name": "Trims",
    "pieces": [
      {
        "id": 1, "name": "Front",
        "points": { "2": { "x": 0.0, "y": 0.0 }, "3": { "x": 100.0, "y": 0.0 }, "4": { "x": 100.0, "y": 200.0 }, "5": { "x": 0.0, "y": 200.0 } },
        "outline": [{ "start": 2, "curve": { "type": "line" } }, { "start": 3, "curve": { "type": "line" } }, { "start": 4, "curve": { "type": "line" } }, { "start": 5, "curve": { "type": "line" } }]
      }
    ],
    "trims": [
      { "id": 6, "spec": { "kind": "buttons", "size": 12.0, "row": { "count": 4 }, "first": 10.0, "last": 10.0, "offset": 5.0 }, "places": [{ "piece": 1, "from": 5, "to": 2 }], "key": "frontButtons" },
      { "id": 7, "spec": { "kind": "zip", "length": 150.0, "invisible": true }, "places": [{ "piece": 1, "from": 3, "to": 4 }] },
      { "id": 8, "spec": { "kind": "topstitch", "offset": 15.0, "rows": 2 }, "places": [{ "piece": 1, "from": 4, "to": 5 }], "color": "#aa0000" }
    ]
  }
}"##;

#[test]
fn the_version_18_file_opens_with_its_trims() {
    let mut engine = Engine::new();
    let snapshot = engine.load(VERSION_18.as_bytes()).unwrap();
    let trims = &snapshot.project.as_ref().unwrap().trims;
    assert_eq!(
        trims.iter().map(|t| t.spec.kind()).collect::<Vec<_>>(),
        ["buttons", "zip", "topstitch"]
    );
    assert_eq!(trims[0].count, 4);
    assert_eq!(trims[2].shown_color, "#aa0000");
    // Saved and opened again: the same, with the values as the file had them.
    let saved = engine.save().unwrap();
    let file: Value = serde_json::from_slice(&saved).unwrap();
    let old: Value = serde_json::from_str(VERSION_18).unwrap();
    assert_eq!(file["project"]["trims"], old["project"]["trims"]);
    let mut again = Engine::new();
    assert_eq!(again.load(&saved).unwrap().project, snapshot.project);
    // A new trim gets an ID that no trim has.
    let next = again
        .apply(Command::AddTrim {
            places: vec![EdgeSpan::new(PieceId(1), PointId(2), PointId(3))],
            spec: BUTTONS,
            color: None,
        })
        .unwrap();
    assert_eq!(next.project.unwrap().trims[3].id, TrimId(20));
}

#[test]
fn a_file_of_version_17_has_no_trims_and_damaged_trims_do_not_open() {
    let mut engine = Engine::new();
    let mut old: Value = serde_json::from_str(VERSION_18).unwrap();
    old["version"] = json!(17);
    old["project"].as_object_mut().unwrap().remove("trims");
    let snapshot = engine.load(old.to_string().as_bytes()).unwrap();
    assert!(snapshot.project.unwrap().trims.is_empty());
    for (path, value) in [
        ("/project/trims/0/places/0/piece", json!(9)),
        ("/project/trims/0/places/0/from", json!(99)),
        ("/project/trims/0/spec/size", json!(400.0)),
        ("/project/trims/1/id", json!(1)),
        ("/project/trims/2/color", json!("red")),
        ("/project/trims/2/places", json!([])),
    ] {
        let mut damaged: Value = serde_json::from_str(VERSION_18).unwrap();
        *damaged.pointer_mut(path).unwrap() = value;
        assert!(
            Engine::new().load(damaged.to_string().as_bytes()).is_err(),
            "{path}"
        );
    }
}

/// The names the app gives a design.
fn names() -> DesignNames {
    DesignNames {
        design: "T-shirt".into(),
        fabric: "Cotton jersey".into(),
        pieces: Default::default(),
    }
}

fn t_shirt() -> (Engine, DesignId, Snapshot) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let snapshot = engine
        .apply(Command::AddDesign {
            template: "t-shirt".into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: Default::default(),
            names: names(),
        })
        .unwrap();
    let id = snapshot.project.as_ref().unwrap().designs[0].id;
    (engine, id, snapshot)
}

fn on(engine: &mut Engine, design: DesignId, key: &str, on: bool) -> Snapshot {
    engine
        .apply(Command::SetDesignTrim {
            design,
            key: key.into(),
            on,
        })
        .unwrap()
}

#[test]
fn a_t_shirt_offers_a_button_row_and_topstitched_hems() {
    let (mut engine, design, snapshot) = t_shirt();
    let project = snapshot.project.unwrap();
    let offered: Vec<_> = project.designs[0]
        .trims
        .iter()
        .map(|t| (t.key.as_str(), t.kind.as_str(), t.on))
        .collect();
    assert_eq!(
        offered,
        [
            ("frontButtons", "buttons", false),
            ("hemStitch", "topstitch", false)
        ]
    );
    assert!(project.trims.is_empty());
    let pieces = project.pieces.clone();

    let buttons = on(&mut engine, design, "frontButtons", true);
    assert_eq!(buttons.undo.as_deref(), Some("undo.addTrim"));
    let project = buttons.project.unwrap();
    assert_eq!(project.pieces, pieces, "the pieces stay as they are");
    assert!(project.designs[0].live && project.designs[0].trims[0].on);
    assert_eq!(project.trims[0].count, 5);
    let stitched = on(&mut engine, design, "hemStitch", true);
    let project = stitched.project.unwrap();
    // The hems of the front, the back (both halves of each) and the two sleeves.
    assert_eq!(engine.trims()[1].places.len(), 6);
    assert_eq!(project.trims[1].pieces.len(), 4);
    let again = on(&mut engine, design, "hemStitch", true);
    assert_eq!(again.revision, stitched.revision);
    assert_eq!(
        engine.apply(Command::SetDesignTrim {
            design,
            key: "pockets".into(),
            on: true
        }),
        Err(CommandError::DesignTrimNotValid("pockets".into()))
    );
    let off = on(&mut engine, design, "hemStitch", false);
    assert_eq!(off.undo.as_deref(), Some("undo.removeTrim"));
    assert_eq!(off.project.unwrap().trims.len(), 1);
    let undone = engine.apply(Command::Undo).unwrap();
    assert_eq!(undone.project.unwrap().trims.len(), 2);
}

#[test]
fn a_remake_keeps_the_trims_and_their_values_on_the_new_pieces() {
    let (mut engine, design, _) = t_shirt();
    on(&mut engine, design, "frontButtons", true);
    on(&mut engine, design, "hemStitch", true);
    let id = engine.trims()[0].id;
    let spec = TrimSpec::Buttons {
        size: 18.0,
        row: ButtonRow::Count(3),
        first: 30.0,
        last: 100.0,
        offset: 0.0,
    };
    let set = Command::SetTrim {
        trim: id,
        spec,
        color: Some("#23324d".into()),
    };
    // A change of a trim does not take the design off its template.
    assert!(!engine.detaches_design(&set));
    engine.apply(set).unwrap();
    // The user's own trim: topstitch at the front's side edges.
    let front = engine.pieces().nth(1).unwrap().clone();
    let side = engine
        .seams()
        .iter()
        .find(|s| s.a.piece == front.id() && !s.a.mirrored)
        .unwrap()
        .a;
    let own = Command::AddTrim {
        places: vec![side],
        spec: TrimSpec::Topstitch {
            offset: 8.0,
            rows: 1,
        },
        color: None,
    };
    assert!(!engine.detaches_design(&own));
    engine.apply(own).unwrap();
    let lengths = |engine: &Engine| -> Vec<f64> {
        engine
            .trims()
            .iter()
            .flat_map(|t| engine.trim_lines(t))
            .map(|l| l.length())
            .collect()
    };
    let before = lengths(&engine);
    let seams_before = engine.trims()[2].places.clone();

    for command in [
        Command::SetDesignSize {
            design,
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "XL".into(),
            },
            names: Default::default(),
        },
        Command::SetDesignOption {
            design,
            option: "length".into(),
            value: Some(OptionValue::Number(70.0)),
            names: BTreeMap::new(),
        },
    ] {
        engine.apply(command).unwrap();
        assert!(engine.snapshot().project.unwrap().designs[0].live);
    }
    assert_eq!(engine.trims().len(), 3);
    assert_eq!(engine.trims()[0].id, id);
    assert_eq!(engine.trims()[0].spec, spec);
    assert_eq!(engine.trims()[0].color.as_deref(), Some("#23324d"));
    // Longer pieces: longer edges, on the new points.
    let after = lengths(&engine);
    assert_eq!(after.len(), before.len());
    assert!(after[0] > before[0] + 50.0);
    assert_ne!(engine.trims()[2].places, seams_before);

    // Another sleeve: its hems are stitched too; without sleeves only the body's.
    let sleeves = |engine: &mut Engine, detail: &str| {
        engine
            .apply(Command::SetDesignDetail {
                design,
                attach: "armhole".into(),
                detail: Some(detail.into()),
                names: Default::default(),
            })
            .unwrap();
        engine.trims()[1].places.len()
    };
    assert_eq!(sleeves(&mut engine, "sleeve-long"), 6);
    assert_eq!(sleeves(&mut engine, "sleeve-sleeveless"), 4);
    assert_eq!(sleeves(&mut engine, "sleeve-puff"), 6);
    assert_eq!(engine.trims().len(), 3);
    // A V neck moves the top of the center front: the buttons stay on the new edge.
    engine
        .apply(Command::SetDesignDetail {
            design,
            attach: "neckline".into(),
            detail: Some("neckline-v".into()),
            names: Default::default(),
        })
        .unwrap();
    assert_eq!(engine.trims().len(), 3);
    assert_eq!(engine.trim_lines(&engine.trims()[0]).len(), 1);

    // A deleted declared trim stays off after a remake.
    engine
        .apply(Command::DeleteTrims { trims: vec![id] })
        .unwrap();
    let snapshot = engine
        .apply(Command::SetDesignSize {
            design,
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "S".into(),
            },
            names: Default::default(),
        })
        .unwrap();
    let project = snapshot.project.unwrap();
    assert!(!project.designs[0].trims[0].on);
    assert_eq!(project.trims.len(), 2);

    // The recipe keeps what is on; a file opens with the trims.
    let bytes = engine.save().unwrap();
    let file: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        file["project"]["designs"][0]["recipe"]["trims"],
        json!({ "frontButtons": false, "hemStitch": true })
    );
    let mut opened = Engine::new();
    assert_eq!(
        opened.load(&bytes).unwrap().project.unwrap().trims,
        project.trims
    );
}

/// The placket garment as a design: the built-in templates do not have it, so the test makes the
/// pieces as `AddPiece` would and reads the trims from the draft.
#[test]
fn a_template_declares_buttons_a_zip_and_topstitch() {
    let parsed = Template::parse(PLACKET).unwrap();
    let measurements = toile_avatar::Measurements::DEFAULT;
    let drafted = parsed.draft(&measurements, &Default::default()).unwrap();
    let trims = &drafted.trims;
    assert_eq!(
        trims
            .iter()
            .map(|t| (t.key.as_str(), t.spec.kind(), t.start, t.places.len()))
            .collect::<Vec<_>>(),
        [
            // The center of the front is its fold line: one place.
            ("frontButtons", "buttons", true, 1),
            ("backZip", "zip", true, 1),
            // The hem of the folded front on both halves, and the two backs.
            ("hems", "topstitch", false, 4),
        ]
    );
    assert_eq!(
        trims[1].spec,
        TrimSpec::Zip {
            length: 300.0,
            invisible: false
        }
    );
    // The first entry of a key gives its values.
    assert_eq!(
        trims[2].spec,
        TrimSpec::Topstitch {
            offset: 15.0,
            rows: 2
        }
    );
    assert!(
        parsed
            .text_keys()
            .contains(&"designTrim.frontButtons".into())
    );
    // Wrong entries have a clear error.
    for (from, to) in [
        ("\"count\": 12,", "\"count\": 12, \"spacing\": 4,"),
        ("\"on\": [\"front.center\"]", "\"on\": [\"front.collar\"]"),
        ("\"kind\": \"zip\"", "\"kind\": \"snap\""),
        ("\"rows\": 2,", "\"rows\": 3,"),
        ("\"size\": 1.2,", "\"size\": 1.2, \"shape\": \"round\","),
        (
            "\"kind\": \"topstitch\", \"on\": [\"backRight.hem\", \"backLeft.hem\"], \"offset\": 9",
            "\"kind\": \"zip\", \"on\": [\"backRight.hem\"], \"length\": 9",
        ),
    ] {
        let text = PLACKET.replacen(from, to, 1);
        assert_ne!(text, PLACKET, "{from}");
        assert!(Template::parse(&text).is_err(), "{to}");
    }
    let text = PLACKET.replacen("\"size\": 1.2", "\"size\": 9", 1);
    let error = Template::parse(&text)
        .unwrap()
        .draft(&measurements, &Default::default())
        .unwrap_err();
    assert!(matches!(error.kind, TemplateErrorKind::Invalid(_)));
}

#[test]
fn the_built_in_trims_draft_in_every_size_and_sleeve() {
    let base = template("t-shirt").unwrap();
    for detail in crate::template::details()
        .iter()
        .filter(|d| d.attach == "armhole")
    {
        let merged = base.with_details(&[detail]).unwrap();
        let drafted = merged
            .draft(&toile_avatar::Measurements::DEFAULT, &Default::default())
            .unwrap();
        let hems = drafted.trims.iter().find(|t| t.key == "hemStitch").unwrap();
        // A cuff has no stitched hem (v2 ticket 07), and the hem of a ruffle sleeve is the seam
        // of its ruffle, which has its own stitch (v2 ticket 18).
        let plain = ["sleeve-sleeveless", "sleeve-cuff", "sleeve-ruffle"];
        if detail.id == "sleeve-ruffle" {
            let ruffle = drafted.trims.iter().find(|t| t.key == "flounceStitch");
            assert_eq!(ruffle.unwrap().places.len(), 2);
        }
        let sleeves = if plain.contains(&detail.id.as_str()) {
            0
        } else {
            2
        };
        assert_eq!(hems.places.len(), 4 + sleeves, "{}", detail.id);
    }
}

/// The list for the tech pack: each trim with its size, count and color.
#[test]
fn the_list_counts_the_trims_of_a_design() {
    let (mut engine, design, _) = t_shirt();
    assert!(engine.trim_list(Some(design)).is_empty());
    on(&mut engine, design, "frontButtons", true);
    on(&mut engine, design, "hemStitch", true);
    let list = engine.trim_list(Some(design));
    assert_eq!(list, engine.trim_list(None));
    assert_eq!(
        list.iter()
            .map(|t| (t.spec.kind(), t.size, t.count, t.color.len()))
            .collect::<Vec<_>>(),
        [("buttons", 14.0, 5, 7), ("topstitch", 17.0, 2, 7)]
    );
    // Two rows around the hems of the body and of the sleeves: metres of thread line.
    assert_eq!(list[0].length, 0.0);
    assert!(
        (3000.0..6000.0).contains(&list[1].length),
        "{}",
        list[1].length
    );
    assert_eq!(list[1].pieces.len(), 4);
    assert!(engine.trim_list(Some(DesignId(999))).is_empty());
}

/// A zip on a seam has a tape on each side, which run together from the top; on a fold line it
/// has the two halves of the piece.
#[test]
fn a_zip_covers_both_sides_of_its_seam() {
    let (mut engine, piece, points) = rectangle();
    engine
        .apply(Command::AddPiece {
            points: vec![
                p(300.0, 0.0),
                p(500.0, 0.0),
                p(500.0, 400.0),
                p(300.0, 400.0),
            ],
            name: "Piece".into(),
        })
        .unwrap();
    let other = engine.pieces().nth(1).unwrap();
    let (other_id, other_points): (PieceId, Vec<PointId>) = (
        other.id(),
        other.outline().iter().map(|s| s.start).collect(),
    );
    // The right edge of the first is sewn to the left edge of the second.
    let a = EdgeSpan::new(piece, points[1], points[2]);
    let b = EdgeSpan::new(other_id, other_points[3], other_points[0]);
    engine.apply(Command::AddSeam { a, b }).unwrap();
    let zip = |place| Command::AddTrim {
        places: vec![place],
        spec: TrimSpec::Zip {
            length: 200.0,
            invisible: false,
        },
        color: None,
    };
    for (place, x, partner_x) in [(a, 200.0, 300.0), (b, 300.0, 200.0)] {
        engine.apply(zip(place)).unwrap();
        let trim = engine.trims().last().unwrap().clone();
        let sides = engine.zip_sides(&trim);
        let (line, partner) = &sides[0];
        let partner = partner.as_ref().unwrap();
        for (line, x) in [(line, x), (partner, partner_x)] {
            assert!(line.sample(0.0).0.distance(p(x, 0.0)) < 1e-9, "{x}");
            assert!(line.sample(100.0).0.distance(p(x, 100.0)) < 1e-9);
        }
    }
    // On the fold line of a folded piece: the two halves.
    let fold = EdgeSpan::new(piece, points[3], points[0]);
    engine
        .apply(Command::SetFold { segment: points[3] })
        .unwrap();
    engine.apply(zip(fold)).unwrap();
    let sides = engine.zip_sides(engine.trims().last().unwrap());
    let (line, partner) = &sides[0];
    assert_eq!(line.points, partner.as_ref().unwrap().points);
    assert_eq!(
        line.sample(50.0).2.x,
        -partner.as_ref().unwrap().sample(50.0).2.x
    );
}

/// v2 ticket 06 and 17: the skirt's zip is on its centre back seam, and goes with the zip waist.
#[test]
fn the_skirt_has_its_zip_only_with_the_zip_waist() {
    let mut engine = Engine::new();
    for command in [
        Command::NewProject {
            name: "Untitled".into(),
        },
        Command::AddDesign {
            template: "a-line-skirt".into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: BTreeMap::new(),
            names: DesignNames {
                design: "Skirt".into(),
                fabric: "Cotton".into(),
                pieces: BTreeMap::new(),
            },
        },
    ] {
        engine.apply(command).unwrap();
    }
    let design = engine.snapshot().project.unwrap().designs[0].id;
    let offered = |engine: &Engine| -> Vec<(String, bool)> {
        let designs = engine.snapshot().project.unwrap().designs;
        let trims = designs[0].trims.iter();
        trims.map(|t| (t.key.clone(), t.on)).collect()
    };
    let zip = ("centreZip".to_owned(), true);
    let hems = ("hemStitch".to_owned(), false);
    assert_eq!(offered(&engine), [zip.clone(), hems.clone()]);
    assert_eq!(engine.trims().len(), 1);
    let lines = engine.trim_lines(&engine.trims()[0]);
    assert!(lines[0].length() > 180.0, "the seam is longer than the zip");
    let waist = |engine: &mut Engine, choice: &str| {
        engine
            .apply(Command::SetDesignOption {
                design,
                option: "waistFinish".into(),
                value: Some(OptionValue::Choice(choice.into())),
                names: BTreeMap::new(),
            })
            .unwrap();
    };
    waist(&mut engine, "elastic");
    assert_eq!(offered(&engine), std::slice::from_ref(&hems));
    assert!(engine.trims().is_empty());
    waist(&mut engine, "zip");
    assert_eq!(offered(&engine), [zip, hems]);
    assert_eq!(engine.trims().len(), 1);
}
