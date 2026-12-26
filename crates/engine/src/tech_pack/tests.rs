use std::collections::BTreeMap;

use super::*;
use crate::design::{DesignNames, Recipe};
use crate::{Command, Engine, Snapshot};

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
}

fn add(engine: &mut Engine, template: &str, size: DesignSize) -> (DesignId, Snapshot) {
    let snapshot = engine
        .apply(Command::AddDesign {
            template: template.into(),
            size,
            options: BTreeMap::new(),
            names: DesignNames {
                design: template.into(),
                fabric: "Cotton".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    let id = snapshot
        .project
        .as_ref()
        .unwrap()
        .designs
        .last()
        .unwrap()
        .id;
    (id, snapshot)
}

fn chart(size: &str) -> DesignSize {
    DesignSize::Chart {
        chart: "vn-women".into(),
        size: size.into(),
    }
}

fn values<'a>(pack: &'a TechPack, name: &str) -> &'a [Option<f64>] {
    &pack
        .measures
        .iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
        .values
}

/// The drafted value of a step at a size of the chart, cm.
fn step(template_id: &str, size: &str, name: &str) -> (f64, f64) {
    let recipe = Recipe {
        template: template_id.into(),
        template_version: 1,
        size: chart(size),
        options: BTreeMap::new(),
        details: Vec::new(),
        fabric: None,
        trims: BTreeMap::new(),
    };
    let drafted =
        crate::design::draft_recipe(&recipe, &chart(size).measurements().unwrap()).unwrap();
    match drafted.steps.iter().find(|s| s.name == name).unwrap().value {
        crate::template::StepValue::Point { x, y } => (x, y),
        crate::template::StepValue::Number(n) => (n, n),
        crate::template::StepValue::Choice(_) => panic!("{name} is a choice"),
    }
}

#[test]
fn the_chart_of_a_t_shirt_is_measured_on_the_pattern_of_each_size() {
    let mut engine = engine();
    let (id, _) = add(&mut engine, "t-shirt", chart("M"));
    let pack = engine.tech_pack(id).unwrap();
    let sizes: Vec<_> = pack.sizes.iter().map(|s| s.as_deref().unwrap()).collect();
    assert_eq!(sizes, ["S", "M", "L", "XL"]);
    assert_eq!(pack.size, 1);
    let letters: Vec<_> = pack.measures.iter().map(|m| m.letter.as_str()).collect();
    assert_eq!(&letters[..3], ["A", "B", "C"]);
    let chest = values(&pack, "chestWidth");
    let shoulder = values(&pack, "shoulderWidth");
    let length = values(&pack, "bodyLength");
    for (column, size) in sizes.iter().enumerate() {
        // Twice the underarm point of the pattern (a quarter of the garment).
        let (u, _) = step("t-shirt", size, "U");
        assert!((chest[column].unwrap() - 2.0 * u).abs() < 1e-6, "{size}");
        let (s, _) = step("t-shirt", size, "S");
        assert!((shoulder[column].unwrap() - 2.0 * s).abs() < 1e-6, "{size}");
        let (hem, _) = step("t-shirt", size, "length");
        assert!((length[column].unwrap() - hem).abs() < 1e-6, "{size}");
    }
    assert!(chest.windows(2).all(|w| w[0] < w[1]), "{chest:?}");
}

#[test]
fn a_fabric_has_the_area_of_its_cutting_lines() {
    let mut engine = engine();
    let (id, _) = add(&mut engine, "t-shirt", chart("M"));
    let pack = engine.tech_pack(id).unwrap();
    assert_eq!(pack.fabrics.len(), 1);
    assert_eq!(pack.fabrics[0].name.as_deref(), Some("Cotton"));
    let area = &pack.fabrics[0].area;
    assert!(area.windows(2).all(|w| w[0] < w[1]), "{area:?}");
    // Both halves of a piece on the fold count: the front and the back alone are about twice the
    // chest width times the length, and the sleeves add to that.
    let chest = values(&pack, "chestWidth")[1].unwrap() / 100.0;
    let length = values(&pack, "bodyLength")[1].unwrap() / 100.0;
    let body = 2.0 * chest * length;
    assert!(
        area[1] > 0.9 * body && area[1] < 1.6 * body,
        "{area:?} {body}"
    );
    let back = pack.pieces.iter().find(|p| p.key == "back").unwrap();
    assert!(back.on_fold && back.cut == 1);
    let sleeve = pack.pieces.iter().find(|p| p.key == "sleeve").unwrap();
    assert_eq!(
        (sleeve.cut, sleeve.mirrored, sleeve.names.len()),
        (2, true, 2)
    );
    let hem = back.edges.iter().find(|e| e.edge == "hem").unwrap();
    assert_eq!(hem.allowance, 20.0);
}

/// The button front, the ends of the collar and the ends of the cuffs are closed with buttons: a
/// list that has them as seams tells the sample room to sew the shirt shut.
#[test]
fn a_button_front_is_not_a_seam() {
    let mut engine = engine();
    let (id, _) = add(&mut engine, "shirt", chart("M"));
    let ends = |pack: &TechPack| {
        pack.seams
            .iter()
            .filter(|s| s.closure)
            .map(|s| s.a.edges[0].clone())
            .collect::<Vec<_>>()
    };
    // The shirt collar's stand is one piece: its button closes it without a seam of the list.
    let pack = engine.tech_pack(id).unwrap();
    assert_eq!(ends(&pack), ["opening", "end", "end"]);
    let pack = with_details(&mut engine, id, &[("neckline", "collar-mandarin")]);
    assert_eq!(ends(&pack), ["opening", "end", "end", "end"]);
    // Without buttons there is none.
    for template in ["t-shirt", "a-line-skirt", "shift-dress"] {
        let mut engine = self::engine();
        let (id, _) = add(&mut engine, template, chart("M"));
        let pack = engine.tech_pack(id).unwrap();
        assert!(pack.seams.iter().all(|s| !s.closure), "{template}");
    }
}

fn with_details(engine: &mut Engine, id: DesignId, details: &[(&str, &str)]) -> TechPack {
    for (attach, detail) in details {
        engine
            .apply(Command::SetDesignDetail {
                design: id,
                attach: (*attach).into(),
                detail: Some((*detail).into()),
                names: BTreeMap::new(),
            })
            .unwrap();
    }
    engine.tech_pack(id).unwrap()
}

#[test]
fn a_patch_pocket_is_sewn_on_and_in_the_seam_list() {
    let mut engine = engine();
    let (id, _) = add(&mut engine, "shift-dress", chart("M"));
    let plain = engine.tech_pack(id).unwrap();
    assert!(plain.stitched_on.is_empty());
    let pack = with_details(
        &mut engine,
        id,
        &[
            ("side", "slit-side-dress"),
            ("hem", "ruffle-hem-dress"),
            ("pocket", "pocket-patch-dress"),
        ],
    );
    // v2 ticket 26: the pockets are sewn on, so they are in the seam list.
    assert!(pack.stitched_on.is_empty());
    let pocket = pack.pieces.iter().find(|p| p.key == "patchPocket").unwrap();
    assert_eq!(pocket.cut, 2);
    assert!(
        pocket.edges.iter().any(|e| e.allowance == 35.0),
        "{pocket:?}"
    );
    let sewn = |side: &TechPackSide| side.piece.starts_with("patchPocket");
    let on = pack
        .seams
        .iter()
        .filter(|s| sewn(&s.a) || sewn(&s.b))
        .count();
    assert_eq!(on, 2, "{:?}", pack.seams);
    // The side seam stops at the slit, and the two hem ruffles are not sewn there.
    let edges: Vec<&str> = pack
        .seams
        .iter()
        .flat_map(|s| s.a.edges.iter().chain(&s.b.edges))
        .map(String::as_str)
        .collect();
    assert!(!edges.contains(&"slit"), "{edges:?}");
    let side = pack
        .seams
        .iter()
        .find(|s| s.a.piece == "skirtFront" && s.b.piece == "skirtBack")
        .unwrap();
    assert_eq!(side.a.edges, ["sideSewn"]);
    assert_eq!(side.b.edges, ["sideSewn"]);
    assert!(
        !pack
            .seams
            .iter()
            .any(|s| s.a.piece == "ruffleFront" && s.b.piece == "ruffleBack"),
        "{:?}",
        pack.seams
    );
    let area = |p: &TechPack| p.fabrics.iter().map(|f| f.area[1]).sum::<f64>();
    assert!(area(&pack) > area(&plain));
}

#[test]
fn the_bag_of_an_in_seam_pocket_is_cut_four_times_and_goes_into_the_side() {
    let mut engine = engine();
    let (id, _) = add(&mut engine, "a-line-skirt", chart("M"));
    let pack = with_details(&mut engine, id, &[("pocket", "pocket-inseam-skirt")]);
    let bag = pack.pieces.iter().find(|p| p.key == "pocketBag").unwrap();
    assert_eq!(bag.cut, 4);
    // The template lists no seam for the bag: the PDF has a line for it instead.
    assert!(pack.stitched_on.is_empty());
    assert_eq!(pack.in_seam, ["pocketBag"]);
}

#[test]
fn every_template_has_a_tech_pack() {
    for template in crate::template::templates() {
        let mut engine = engine();
        let (id, snapshot) = add(&mut engine, &template.id, chart("M"));
        let pack = engine.tech_pack(id).unwrap();
        assert_eq!(pack.views.len(), 2);
        assert!(!pack.measures.is_empty() && !pack.seams.is_empty());
        for measure in &pack.measures {
            assert!(
                measure.values.iter().all(|v| v.is_some_and(|v| v > 0.0)),
                "{} {}: {:?}",
                template.id,
                measure.name,
                measure.values
            );
        }
        for seam in &pack.seams {
            assert!(seam.length > 0.0, "{}: {seam:?}", template.id);
            assert!(
                !seam.a.edges.is_empty() && !seam.b.edges.is_empty(),
                "{seam:?}"
            );
        }
        // The trims of a new design are where its template declares them.
        let project = engine.project.as_ref().unwrap();
        let design = &project.designs[0];
        let pieces = DesignPieces::new(project, design);
        let recipe = design.recipe.as_ref().unwrap();
        let drafted =
            crate::design::draft_recipe(recipe, &recipe.size.measurements().unwrap()).unwrap();
        let on_pieces = flat_trims(project, &pieces, &drafted);
        let started: Vec<_> = drafted.trims.iter().filter(|t| t.start).collect();
        assert_eq!(on_pieces.len(), started.len(), "{}", template.id);
        for trim in on_pieces {
            let declared = started
                .iter()
                .find(|t| Some(&t.key) == trim.key.as_ref())
                .unwrap();
            for place in &trim.places {
                assert!(
                    declared.places.contains(place),
                    "{}: {place:?}",
                    template.id
                );
            }
        }
        assert_eq!(
            pack.trims.len(),
            snapshot.project.unwrap().trims.len(),
            "{}",
            template.id
        );
    }
}

#[test]
fn a_design_for_a_person_has_a_column_of_its_own() {
    let mut engine = engine();
    let measurements = chart("M").measurements().unwrap();
    let (id, _) = add(
        &mut engine,
        "a-line-skirt",
        DesignSize::Body { measurements },
    );
    let pack = engine.tech_pack(id).unwrap();
    assert_eq!(pack.sizes.len(), 5);
    assert_eq!(pack.sizes[4], None);
    assert_eq!(pack.size, 4);
    let waist = values(&pack, "waistWidth");
    // The body of size M: the same numbers as the column M.
    assert!((waist[4].unwrap() - waist[1].unwrap()).abs() < 1e-6);
}

#[test]
fn a_detached_design_has_no_tech_pack() {
    let mut engine = engine();
    let (id, snapshot) = add(&mut engine, "t-shirt", chart("M"));
    let point = snapshot.project.unwrap().pieces[0].points[0].id;
    engine
        .apply_off_template(Command::MovePoints {
            points: vec![point],
            delta: Point::new(5.0, 0.0),
        })
        .unwrap();
    let error = engine.tech_pack(id).unwrap_err();
    assert!(matches!(error, TechPackError::Detached { .. }), "{error:?}");
    assert_eq!(error.message().key, "techPack.detached");
}

#[test]
fn every_point_of_measure_of_a_flat_has_its_key() {
    let mut used = std::collections::BTreeSet::new();
    for (id, _) in crate::flat::BUILT_IN {
        let flat = crate::flat::flat(id).unwrap();
        let variants = flat.open.iter().chain(flat.closed.iter());
        for measure in flat
            .measures
            .iter()
            .chain(variants.flat_map(|v| &v.measures))
        {
            used.insert(format!("pom.{}", measure.name));
        }
    }
    let keys: std::collections::BTreeSet<_> = POINT_KEYS.iter().map(|k| (*k).to_owned()).collect();
    assert_eq!(used, keys);
}

/// v2 ticket 25: the front neck drop of a camp shirt is to the neckline at the center front, not
/// to where its lapel begins to roll.
#[test]
fn a_camp_collar_does_not_change_the_front_neck_drop() {
    let mut engine = engine();
    let (id, _) = add(&mut engine, "shirt", chart("M"));
    let before = values(&engine.tech_pack(id).unwrap(), "frontNeckDrop").to_vec();
    engine
        .apply(Command::SetDesignDetail {
            design: id,
            attach: "neckline".into(),
            detail: Some("collar-camp".into()),
            names: BTreeMap::new(),
        })
        .unwrap();
    assert_eq!(
        values(&engine.tech_pack(id).unwrap(), "frontNeckDrop"),
        before
    );
}
