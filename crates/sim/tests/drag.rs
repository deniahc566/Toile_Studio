//! Dragging the cloth (tickets 17 and 34): the pick finds the cloth under a ray, the pointer holds
//! a small patch around the grabbed point, the grabbed point follows the pointer, the cloth does
//! not overstretch when pins hold it back, it comes to rest after the release as fast as with
//! ticket 17's drag and without swinging, nothing becomes NaN with a far target or a stiff
//! spring, and the body (ticket 15) keeps a dragged patch out. A lift that folds a sheet on a
//! 5 mm mesh does not run away (ticket 42).
//!
//! Ticket 17's drag (one vertex, a spring of 50 N/m) is the reference of "today":
//! `Grip::vertex` with `drag_with(target, 50, 100)` (a reach of 2 m: no limit). The tests print
//! their numbers: `cargo test -p toile-sim --test drag -- --nocapture`.

use std::sync::{Arc, Mutex, OnceLock};

use glam::{DVec2, DVec3, Vec3};
use toile_engine::PieceId;
use toile_engine::geometry::{Point, Segment};
use toile_mesher::{Mesh, MeshInput, mesh};
use toile_sim::drag::{DragPoint, Grip, MAX_POINTS, pick};
use toile_sim::place::{initial_positions, top_corners};
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, Drag, Fabric, REST_TIME, SimParams, is_calm,
};

/// A rectangle mesh, x from `x0`, y from 0 (mm, y down).
fn rectangle(x0: f64, width: f64, height: f64, h: f64) -> Mesh {
    let corners = [
        Point::new(x0, 0.0),
        Point::new(x0 + width, 0.0),
        Point::new(x0 + width, height),
        Point::new(x0, height),
    ];
    let outline = corners
        .iter()
        .enumerate()
        .map(|(i, &from)| {
            (
                from,
                Segment::Line {
                    to: corners[(i + 1) % 4],
                },
            )
        })
        .collect();
    mesh(&MeshInput::new(outline, h)).unwrap()
}

/// How a test piece hangs.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pins {
    /// From its two top corners (as a lone piece in the app).
    Corners,
    /// From its whole top edge (as a piece sewn along an edge).
    Edge,
}

/// A piece of `mesh` hanging in front of the avatar (warp vertical), pinned by `pins`.
fn piece(mesh: &Mesh, x0: f32, fabric: Fabric, pins: Pins) -> ClothPiece<'_> {
    let positions: Vec<Vec3> = initial_positions(mesh)
        .into_iter()
        .map(|p| p + Vec3::new(x0, 0.0, 0.0))
        .collect();
    let pins = match pins {
        Pins::Corners => top_corners(mesh, &positions),
        Pins::Edge => {
            let top = positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            (0..positions.len() as u32)
                .filter(|&i| positions[i as usize].y > top - 1.0e-4)
                .collect()
        }
    };
    ClothPiece {
        piece: PieceId(1),
        mesh,
        generation: 1,
        warp: DVec2::new(0.0, 1.0),
        weft: DVec2::new(1.0, 0.0),
        mirror: None,
        fabric,
        positions,
        pins,
        gravity_start: None,
        layer: 0,
        elastic: Vec::new(),
        interfacing: Vec::new(),
        on_arm: false,
        on_back: false,
        on_torso: false,
        placed_on: None,
    }
}

/// The piece of `mesh` hanging at rest.
fn hanging(mesh: &Mesh, fabric: Fabric, pins: Pins) -> CpuSolver {
    let mut solver = CpuSolver::new(
        ClothSetup::build(&[piece(mesh, 0.0, fabric, pins)]),
        SimParams::default(),
    );
    for _ in 0..300 {
        solver.frame();
    }
    let mut frames = 0;
    while !is_calm(solver.rms_speed(), solver.max_speed()) && frames < 600 {
        solver.frame();
        frames += 1;
    }
    assert!(is_calm(solver.rms_speed(), solver.max_speed()));
    solver
}

/// A 300 × 400 mm piece (the size of the browser test's) with `h` mm edges, hanging at rest
/// (settled once for all the tests: a test that asks for a sheet another test is settling waits
/// for it).
fn sheet(fabric: Fabric, h: f64, pins: Pins) -> CpuSolver {
    type Sheets = Mutex<Vec<(String, Arc<OnceLock<CpuSolver>>)>>;
    static SHEETS: Sheets = Mutex::new(Vec::new());
    let key = format!("{fabric:?} {h} {pins:?}");
    let cell = {
        let mut sheets = SHEETS.lock().unwrap();
        match sheets.iter().find(|(k, _)| *k == key) {
            Some((_, cell)) => cell.clone(),
            None => {
                let cell = Arc::new(OnceLock::new());
                sheets.push((key, cell.clone()));
                cell
            }
        }
    };
    cell.get_or_init(|| hanging(&rectangle(-150.0, 300.0, 400.0, h), fabric, pins))
        .clone()
}

/// The cloth under a ray from the front (+z, looking along −z) through (x, y), m.
fn grab(solver: &CpuSolver, x: f64, y: f64) -> Grip {
    let hit = pick(
        solver.setup(),
        &solver.x,
        DVec3::new(x, y, 3.0),
        DVec3::NEG_Z,
    )
    .expect("the cloth is there");
    Grip::new(solver.setup(), &solver.x, hit.corners, hit.weights).expect("a grip")
}

/// Points of a hanging piece, picked from the front: a little off its middle, and above the
/// middle of its bottom edge.
fn middle(solver: &CpuSolver) -> (f64, f64) {
    let (bottom, top) = extent(solver);
    (centre_x(solver) + 0.003, 0.5 * (top + bottom) + 0.002)
}

fn bottom(solver: &CpuSolver) -> (f64, f64) {
    (centre_x(solver) + 0.003, extent(solver).0 + 0.012)
}

fn extent(solver: &CpuSolver) -> (f64, f64) {
    let (low, high) = solver.x.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.y), hi.max(p.y))
    });
    (low as f64, high as f64)
}

fn centre_x(solver: &CpuSolver) -> f64 {
    (solver.x.iter().map(|p| p.x).sum::<f32>() / solver.x.len() as f32) as f64
}

/// The largest stretch of a triangle: its largest principal stretch − 1 (the most a line of the
/// cloth in it is stretched, in any direction, the bias too).
fn max_stretch(solver: &CpuSolver) -> f32 {
    let x = &solver.x;
    solver
        .setup()
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c, d] = t.dm_inv;
            let e1 = x[t.v[1] as usize] - x[t.v[0] as usize];
            let e2 = x[t.v[2] as usize] - x[t.v[0] as usize];
            let (fw, ff) = (e1 * a + e2 * c, e1 * b + e2 * d);
            let (p, q, r) = (fw.dot(fw), ff.dot(ff), fw.dot(ff));
            let largest = 0.5 * (p + q) + (0.25 * (p - q) * (p - q) + r * r).sqrt();
            largest.sqrt() - 1.0
        })
        .fold(f32::MIN, f32::max)
}

/// The smallest area of a triangle against its rest area (ticket 42: a closing fold must not
/// crush a triangle).
fn smallest_area(solver: &CpuSolver) -> f32 {
    let x = &solver.x;
    solver
        .setup()
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c, d] = t.dm_inv;
            let e1 = x[t.v[1] as usize] - x[t.v[0] as usize];
            let e2 = x[t.v[2] as usize] - x[t.v[0] as usize];
            (e1 * a + e2 * c).cross(e1 * b + e2 * d).length()
        })
        .fold(f32::MAX, f32::min)
}

/// Which drag a test pulls with.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hand {
    /// The pointer's drag (ticket 34): the patch of [`Grip::new`] and [`Grip::drag`].
    Patch,
    /// Ticket 17's drag: one vertex (the hit triangle's nearest unpinned corner), 50 N/m.
    Today,
}

/// The grip of `hand` on the cloth under (x, y) and the drag toward a target.
struct Held {
    grip: Grip,
    hand: Hand,
}

impl Held {
    fn new(solver: &CpuSolver, (x, y): (f64, f64), hand: Hand) -> Held {
        let grip = match hand {
            Hand::Patch => grab(solver, x, y),
            Hand::Today => {
                let hit = pick(
                    solver.setup(),
                    &solver.x,
                    DVec3::new(x, y, 3.0),
                    DVec3::NEG_Z,
                )
                .expect("the cloth is there");
                Grip::vertex(solver.setup(), &solver.x, hit.slot)
            }
        };
        Held { grip, hand }
    }

    fn drag(&self, target: Vec3) -> Drag {
        match self.hand {
            Hand::Patch => self.grip.drag(target),
            Hand::Today => self.grip.drag_with(target, 50.0, 100.0),
        }
    }
}

/// What a pull did.
#[derive(Debug)]
struct Pulled {
    /// The largest distance of the grabbed point from the pointer's target, m.
    max_lag: f32,
    /// The largest triangle stretch ([`max_stretch`]).
    max_stretch: f32,
    /// The smallest triangle area ([`smallest_area`]).
    smallest: f32,
}

/// Moves the pointer's target from the grabbed point by `pull` at 0.2 m/s, then holds it there
/// for `hold` frames.
fn pull(solver: &mut CpuSolver, held: &Held, pull: Vec3, hold: u32) -> Pulled {
    let start = held.grip.point;
    let frames = (pull.length() / 0.2 * 60.0).round() as u32;
    let (mut max_lag, mut max_stretch_seen, mut smallest) = (0.0f32, 0.0f32, f32::MAX);
    for frame in 0..frames + hold {
        let target = start + pull * ((frame + 1) as f32 / frames as f32).min(1.0);
        solver.set_drag(Some(held.drag(target)));
        solver.frame();
        max_lag = max_lag.max(held.grip.point_at(&solver.x).distance(target));
        max_stretch_seen = max_stretch_seen.max(max_stretch(solver));
        smallest = smallest.min(smallest_area(solver));
    }
    Pulled {
        max_lag,
        max_stretch: max_stretch_seen,
        smallest,
    }
}

/// What the cloth did after the release.
#[derive(Debug)]
struct Released {
    /// Frames from the release until the cloth is at rest by the app's rule (calm for
    /// [`REST_TIME`]: the first calm frame of that stretch).
    rest: u32,
    /// How far the grabbed point went past where it hung, along its way back, m.
    overshoot: f32,
    /// How far the grabbed point was from where it hung at the release, and the farthest after,
    /// m.
    released: f32,
    farthest: f32,
}

/// Lets the cloth go and runs it until it is at rest (at most 30 s). `rest` is where the
/// grabbed point hung before the pull.
fn release(solver: &mut CpuSolver, held: &Held, rest: Vec3) -> Released {
    solver.set_drag(None);
    let calm_frames = (REST_TIME / solver.params().frame_time).round() as u32;
    let at_release = held.grip.point_at(&solver.x) - rest;
    let away = at_release.normalize_or_zero();
    let (mut overshoot, mut farthest) = (0.0f32, 0.0f32);
    let mut calm = 0;
    let mut frame = 0;
    while calm < calm_frames && frame < 1800 {
        solver.frame();
        frame += 1;
        calm = if is_calm(solver.rms_speed(), solver.max_speed()) {
            calm + 1
        } else {
            0
        };
        let now = held.grip.point_at(&solver.x) - rest;
        overshoot = overshoot.max(-now.dot(away));
        farthest = farthest.max(now.length());
    }
    assert!(solver.x.iter().all(|x| x.is_finite()));
    assert_eq!(calm, calm_frames, "not at rest 30 s after the release");
    Released {
        rest: frame + 1 - calm_frames,
        overshoot,
        released: at_release.length(),
        farthest,
    }
}

#[test]
fn the_pick_finds_the_point_under_the_ray_and_never_a_pin() {
    let solver = sheet(Fabric::COTTON, 25.0, Pins::Corners);
    let setup = solver.setup();
    // A ray 1 mm from a vertex (toward the middle of the piece, so that it is on the cloth)
    // takes that vertex, and the hit point is the ray's point on the hit triangle.
    let middle = solver.x.iter().copied().sum::<Vec3>() / solver.x.len() as f32;
    for slot in (0..solver.x.len()).step_by(7) {
        if setup.pinned[slot] {
            continue;
        }
        let p = solver.x[slot];
        let toward = ((middle - p) * Vec3::new(1.0, 1.0, 0.0)).normalize_or_zero() * 0.001;
        let (x, y) = ((p.x + toward.x) as f64, (p.y + toward.y) as f64);
        let hit = pick(setup, &solver.x, DVec3::new(x, y, 3.0), DVec3::NEG_Z)
            .unwrap_or_else(|| panic!("no hit at slot {slot}"));
        assert_eq!(hit.slot as usize, slot);
        assert!(hit.corners.contains(&hit.slot));
        assert!((hit.weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert!(hit.weights.iter().all(|&w| w >= 0.0));
        let on: Vec3 = hit
            .corners
            .iter()
            .zip(hit.weights)
            .map(|(&c, w)| solver.x[c as usize] * w)
            .sum();
        assert!(on.as_dvec3().distance(hit.point) < 1.0e-5, "slot {slot}");
        assert!((hit.point.x - x).abs() < 1e-9 && (hit.point.y - y).abs() < 1e-9);
    }
    // Beside the cloth, or away from it: no hit.
    assert!(pick(setup, &solver.x, DVec3::new(0.5, 1.4, 3.0), DVec3::NEG_Z).is_none());
    assert!(pick(setup, &solver.x, DVec3::new(0.0, 1.4, 3.0), DVec3::Z).is_none());
    // At a pin, the nearest corner that is not pinned.
    let pin = setup.pinned.iter().position(|&p| p).unwrap();
    let p = solver.x[pin];
    let hit = pick(
        setup,
        &solver.x,
        DVec3::new(p.x as f64 * 0.98, p.y as f64 - 0.002, 3.0),
        DVec3::NEG_Z,
    )
    .expect("a hit");
    assert!(!setup.pinned[hit.slot as usize]);
    assert!(solver.x[hit.slot as usize].distance(p) < 0.05);
}

#[test]
fn the_grip_holds_a_small_patch_of_the_grabbed_piece_around_the_point() {
    // Two pieces side by side, 2 mm apart in 3D (their pattern positions overlap: each piece
    // has its own pattern), pinned along their top edges.
    let left = rectangle(-150.0, 150.0, 300.0, 10.0);
    let right = rectangle(0.0, 150.0, 300.0, 10.0);
    let setup = ClothSetup::build(&[
        piece(&left, -0.002, Fabric::default(), Pins::Edge),
        ClothPiece {
            piece: PieceId(2),
            ..piece(&right, 0.0, Fabric::default(), Pins::Edge)
        },
    ]);
    let x = setup.positions.clone();
    let solver = CpuSolver::new(setup.clone(), SimParams::default());
    let right_slots = &setup.pieces[1].slots;
    // Grabbed 5 mm right of the gap, 10 cm down: only the right piece's vertices, within the
    // radius in the pattern, the heaviest nearest the point.
    let grip = grab(&solver, 0.005, 1.5);
    assert!(grip.held.len() > 6 && grip.held.len() <= MAX_POINTS);
    assert!((grip.held.iter().map(|h| h.1).sum::<f32>() - 1.0).abs() < 1e-5);
    let pattern = |slot: u32| glam::Vec2::from(setup.pattern[slot as usize]) * 1.0e-3;
    let grabbed: glam::Vec2 = grip
        .corners
        .iter()
        .zip(grip.weights)
        .map(|(&c, w)| pattern(c) * w)
        .sum();
    for &(slot, weight, at) in &grip.held {
        assert!(
            right_slots.contains(&slot),
            "slot {slot} is on the other piece"
        );
        assert!(pattern(slot).distance(grabbed) < Grip::RADIUS);
        assert!(weight > 0.0);
        assert_eq!(at, x[slot as usize]);
    }
    let (heaviest, _, _) = grip.held[0];
    let nearest = right_slots
        .iter()
        .min_by(|&&a, &&b| {
            pattern(a)
                .distance(grabbed)
                .total_cmp(&pattern(b).distance(grabbed))
        })
        .unwrap();
    assert_eq!(heaviest, *nearest);
    // The fabric's shear stiffness, and the force it allows: 0.05 m × 40 N/m for cotton poplin.
    assert!((grip.shear - Fabric::default().shear).abs() < 1e-3 * grip.shear);
    assert!(
        (grip.max_force() - 2.0).abs() < 1e-2,
        "{}",
        grip.max_force()
    );
    // The drag moves the patch as it was: every held vertex toward its position then plus the
    // pointer's move, with its share of the stiffness; the reach is the most force over it.
    let goal = grip.point + Vec3::new(0.01, 0.02, 0.03);
    let drag = grip.drag(goal);
    assert_eq!(drag.points.len(), grip.held.len());
    for (point, &(slot, weight, at)) in drag.points.iter().zip(&grip.held) {
        assert_eq!(point.slot, slot);
        assert!((point.target - (at + Vec3::new(0.01, 0.02, 0.03))).length() < 1e-6);
        assert!((point.stiffness - Drag::STIFFNESS * weight).abs() < 1e-3);
    }
    assert!((drag.reach - grip.max_force() / Drag::STIFFNESS).abs() < 1e-7);
    // Next to the pins: no pin is held.
    let top = grab(&solver, 0.05, 1.599);
    assert!(
        top.held
            .iter()
            .all(|&(slot, _, _)| !setup.pinned[slot as usize])
    );
    assert!(!top.held.is_empty());
    // On a fine mesh, at most MAX_POINTS vertices (the heaviest).
    let fine = rectangle(-100.0, 200.0, 200.0, 4.0);
    let solver = CpuSolver::new(
        ClothSetup::build(&[piece(&fine, 0.0, Fabric::default(), Pins::Edge)]),
        SimParams::default(),
    );
    let grip = grab(&solver, 0.001, 1.5);
    assert_eq!(grip.held.len(), MAX_POINTS);
    // On a coarse mesh, at least the grabbed triangle's corners.
    let coarse = rectangle(-100.0, 200.0, 300.0, 60.0);
    let solver = CpuSolver::new(
        ClothSetup::build(&[piece(&coarse, 0.0, Fabric::default(), Pins::Corners)]),
        SimParams::default(),
    );
    let grip = grab(&solver, 0.001, 1.45);
    for corner in grip.corners {
        assert!(grip.held.iter().any(|h| h.0 == corner), "corner {corner}");
    }
}

#[test]
fn at_0_2_m_s_the_grabbed_point_stays_within_5_mm_of_the_pointer_where_the_cloth_can_follow() {
    // A pull that the cloth can follow without stretching: the bottom edge forward and up (it
    // swings up about the pins; straight forward it would have to stretch or rise). The pointer
    // moves at 0.2 m/s, then holds for half a second.
    let by = Vec3::new(0.0, 0.05, 0.1);
    for (fabric, name, h, pins) in [
        (Fabric::default(), "cotton poplin", 20.0, Pins::Edge),
        (Fabric::default(), "cotton poplin", 20.0, Pins::Corners),
        (Fabric::default(), "cotton poplin", 10.0, Pins::Edge),
        (Fabric::COTTON, "cotton", 20.0, Pins::Corners),
        (Fabric::preset("denim").unwrap(), "denim", 20.0, Pins::Edge),
        (
            Fabric::preset("denim").unwrap(),
            "denim",
            20.0,
            Pins::Corners,
        ),
    ] {
        let settled = sheet(fabric, h, pins);
        let (today, patch) = lags(&settled, bottom(&settled), by);
        println!(
            "{name}, {h} mm, {pins:?}, the bottom forward and up: the grabbed point at most \
             {:.1} mm behind (ticket 17's drag: {:.1} mm)",
            patch * 1000.0,
            today * 1000.0
        );
        assert!(patch < 0.005, "{name} {h} {pins:?}: {patch} m behind");
    }
}

/// The largest lag of the grabbed point under `at` behind the pointer, pulled by `by` at
/// 0.2 m/s, with ticket 17's drag and with the patch.
fn lags(settled: &CpuSolver, at: (f64, f64), by: Vec3) -> (f32, f32) {
    let lag = |hand| {
        let mut solver = settled.clone();
        let held = Held::new(&solver, at, hand);
        pull(&mut solver, &held, by, 30).max_lag
    };
    (lag(Hand::Today), lag(Hand::Patch))
}

#[test]
fn a_push_that_folds_the_cloth_lags_less_than_with_ticket_17s_drag() {
    // The middle pushed up in the cloth's plane: the cloth above must fold first, and it resists
    // until it buckles. The drag's most force (2 N for cotton poplin) lets the grabbed point lag
    // there: on the 20 mm mesh 1.5 mm, on the 10 mm mesh up to 16 mm at the start of the push
    // (it catches up once the cloth folds). Ticket 17's drag lagged 20 and 42 mm.
    for h in [20.0, 10.0] {
        let settled = sheet(Fabric::default(), h, Pins::Edge);
        let (today, patch) = lags(&settled, middle(&settled), Vec3::new(0.0, 0.1, 0.0));
        println!(
            "cotton poplin, {h} mm, middle up: at most {:.1} mm behind (ticket 17's drag: {:.1} mm)",
            patch * 1000.0,
            today * 1000.0
        );
        assert!(
            patch < today / 2.0,
            "{h} mm: {patch} m behind, ticket 17's drag {today} m"
        );
        assert!(patch < 0.025, "{h} mm: {patch} m behind");
    }
}

#[test]
fn with_a_pinned_edge_no_triangle_stretches_more_than_25_percent_whatever_the_pull() {
    // The pins hold the cloth back: the pointer goes on, the drag pulls with at most its force,
    // and the cloth stretches no more than 25 % anywhere (the largest principal stretch: along
    // the threads or on the bias), for fabrics from jersey (shear 10 N/m) to denim (120 N/m).
    for (fabric, name) in [
        (Fabric::default(), "cotton poplin"),
        (Fabric::preset("cotton-jersey").unwrap(), "cotton jersey"),
        (Fabric::preset("denim").unwrap(), "denim"),
    ] {
        let settled = sheet(fabric, 20.0, Pins::Edge);
        for (what, at, by) in [
            (
                "bottom down 10 cm",
                bottom(&settled),
                Vec3::new(0.0, -0.1, 0.0),
            ),
            (
                "bottom down 30 cm",
                bottom(&settled),
                Vec3::new(0.0, -0.3, 0.0),
            ),
            (
                "middle sideways 10 cm",
                middle(&settled),
                Vec3::new(0.1, 0.0, 0.0),
            ),
            (
                "middle forward 10 cm",
                middle(&settled),
                Vec3::new(0.0, 0.0, 0.1),
            ),
        ] {
            let stretch = |hand| {
                let mut solver = settled.clone();
                let held = Held::new(&solver, at, hand);
                pull(&mut solver, &held, by, 60).max_stretch
            };
            let (today, patch) = (stretch(Hand::Today), stretch(Hand::Patch));
            println!(
                "{name}, {what}: largest stretch {:.1} % (ticket 17's drag: {:.1} %)",
                patch * 100.0,
                today * 100.0
            );
            assert!(patch < 0.25, "{name} {what}: {} %", patch * 100.0);
        }
    }
}

#[test]
fn a_lift_on_a_5_mm_mesh_folds_the_cloth_without_running_away() {
    // Ticket 42 (found by ticket 34): the bottom of a poplin sheet on a 5 mm mesh, its top edge
    // pinned, lifted 5 cm and pushed 10 cm forward. The cloth above folds; the fold closed faster
    // than the sweeps follow, the steps gained energy and a triangle crushed instead of folding
    // further: the patch fell 42 cm behind the pointer and the cloth stretched 235 %. With the
    // energy check of each step and the membrane's area term it folds and follows.
    let settled = sheet(Fabric::default(), 5.0, Pins::Edge);
    let mut solver = settled.clone();
    let held = Held::new(&solver, bottom(&settled), Hand::Patch);
    let pulled = pull(&mut solver, &held, Vec3::new(0.0, 0.05, 0.1), 60);
    println!(
        "cotton poplin, 5 mm, bottom up 5 cm and forward 10 cm: at most {:.1} mm behind, largest \
         stretch {:.1} %, smallest triangle {:.0} % of its area",
        pulled.max_lag * 1000.0,
        pulled.max_stretch * 100.0,
        pulled.smallest * 100.0
    );
    assert!(solver.x.iter().all(|x| x.is_finite()));
    assert!(
        pulled.max_stretch < 0.25,
        "{} %",
        pulled.max_stretch * 100.0
    );
    assert!(pulled.smallest > 0.5, "{}", pulled.smallest);
    assert!(pulled.max_lag < 0.025, "{} m behind", pulled.max_lag);
}

#[test]
fn after_the_release_the_cloth_rests_as_soon_as_with_ticket_17s_drag_without_swinging() {
    // The pulls of the two tests above on cotton poplin with a pinned edge, released after a
    // second: the cloth comes to rest in about the time it took with ticket 17's soft drag (the
    // time to rest of a released cloth varies by up to a second and a half with how it moved:
    // the middle pulled sideways rested 9 frames before ticket 17's drag before ticket 42, 20
    // with an energy share of 0.1 and 63 after it with 0.2; so 90 frames each, 1.1 × in all),
    // and swings no more than with ticket 17's drag: not farther out than it was at the release
    // (or than with ticket 17's drag), and back past where it hung by no more than a third of
    // that (or than with ticket 17's drag, where the cloth swings as a pendulum).
    let settled = sheet(Fabric::default(), 20.0, Pins::Edge);
    let (mut today_total, mut patch_total) = (0, 0);
    for (what, at, by) in [
        (
            "bottom forward and up",
            bottom(&settled),
            Vec3::new(0.0, 0.05, 0.1),
        ),
        (
            "bottom down 10 cm",
            bottom(&settled),
            Vec3::new(0.0, -0.1, 0.0),
        ),
        (
            "middle sideways 10 cm",
            middle(&settled),
            Vec3::new(0.1, 0.0, 0.0),
        ),
        (
            "middle forward 10 cm",
            middle(&settled),
            Vec3::new(0.0, 0.0, 0.1),
        ),
    ] {
        let run = |hand| {
            let mut solver = settled.clone();
            let held = Held::new(&solver, at, hand);
            let rest = held.grip.point;
            pull(&mut solver, &held, by, 30);
            release(&mut solver, &held, rest)
        };
        let (today, patch) = (run(Hand::Today), run(Hand::Patch));
        println!(
            "{what}: at rest {} frames after the release (ticket 17's drag: {}); released \
             {:.0} mm from where it hung, then at most {:.0} mm, {:.0} mm past it (ticket 17's \
             drag: {:.0}, {:.0}, {:.0} mm)",
            patch.rest,
            today.rest,
            patch.released * 1000.0,
            patch.farthest * 1000.0,
            patch.overshoot * 1000.0,
            today.released * 1000.0,
            today.farthest * 1000.0,
            today.overshoot * 1000.0,
        );
        today_total += today.rest;
        patch_total += patch.rest;
        assert!(
            patch.rest <= today.rest + 90,
            "{what}: {} frames, ticket 17's drag {}",
            patch.rest,
            today.rest
        );
        // The patch held its piece of cloth turned as it was taken: at the release that piece
        // turns back, which can take the grabbed point a few mm farther out first. Held back by
        // the pins, the stretched cloth springs back past where it hung (less than with ticket
        // 17's drag). Since the energy check of ticket 42 both swing less (the bottom pulled
        // down 10 cm: out to 17 mm, ticket 17's drag 16 mm; before, 32 and 59 mm), so the
        // patch may swing 10 % farther than ticket 17's drag.
        assert!(
            patch.farthest <= (patch.released * 1.1).max(today.farthest * 1.1),
            "{what}: swung out to {} m from {} m",
            patch.farthest,
            patch.released
        );
        assert!(
            patch.overshoot <= (patch.released / 3.0).max(today.overshoot),
            "{what}: {} m past where it hung",
            patch.overshoot
        );
    }
    println!("in all: {patch_total} frames (ticket 17's drag: {today_total})");
    assert!(patch_total as f32 <= today_total as f32 * 1.1);
}

#[test]
fn a_pull_in_the_plane_of_the_cloth_lets_it_go_back_and_come_to_rest() {
    // The view plane often is the cloth's plane (the cloth faces the camera). Up: the cloth above
    // the patch folds, and it may rest folded. Down: the pins hold it, so the drag gives and the
    // cloth stretches a little; after the release it comes to rest where it hung (a stiff spring
    // on one vertex stretched it so far that it did not, ticket 17).
    let settled = sheet(Fabric::COTTON, 25.0, Pins::Edge);
    let rest = settled.x.clone();
    for (pull_by, follows) in [
        (Vec3::new(0.0, 0.1, 0.0), true),
        (Vec3::new(0.0, -0.05, 0.0), false),
    ] {
        let mut solver = settled.clone();
        let held = Held::new(&solver, middle(&solver), Hand::Patch);
        let start = held.grip.point;
        let pulled = pull(&mut solver, &held, pull_by, 30);
        let now = held.grip.point_at(&solver.x);
        if follows {
            assert!(
                now.distance(start + pull_by) < 0.005,
                "{pull_by}: {now} {start}"
            );
        } else {
            assert!(
                now.distance(start) < pull_by.length() / 2.0,
                "{pull_by}: the drag gives"
            );
        }
        assert!(
            pulled.max_stretch < 0.25,
            "{pull_by}: {}",
            pulled.max_stretch
        );
        release(&mut solver, &held, start);
        if !follows {
            let off = solver
                .x
                .iter()
                .zip(&rest)
                .map(|(a, b)| a.distance(*b))
                .fold(0.0f32, f32::max);
            assert!(
                off < 0.005,
                "{pull_by}: {:.1} mm from where it hung",
                off * 1000.0
            );
        }
    }
}

#[test]
fn a_far_target_or_a_stiff_spring_gives_no_nan() {
    let mut solver = sheet(Fabric::COTTON, 25.0, Pins::Corners);
    let grip = grab(&solver, 0.0, bottom(&solver).1);
    let slot = grip.main_slot();
    let first = solver.setup().positions[slot as usize];
    // Far away and very stiff: the solver takes targets within reach and the stiffest spring.
    let far = Drag {
        points: vec![DragPoint {
            slot,
            target: Vec3::new(1.0e4, -3.0e4, 2.0e4),
            stiffness: 1.0e12,
        }],
        reach: 1.0e9,
    };
    let used = solver.set_drag(Some(far)).expect("a drag").clone();
    assert_eq!(used.points[0].stiffness, Drag::MAX_STIFFNESS);
    assert!((used.points[0].target.distance(first) - Drag::MAX_REACH).abs() < 1.0e-4);
    assert_eq!(used.reach, Drag::MAX_REACH);
    for frame in 0..60 {
        solver.frame();
        assert!(
            solver.x.iter().all(|x| x.is_finite()),
            "frame {frame} with the target far away"
        );
    }
    // Toward the target, as far as the pins let it.
    assert!(solver.x[slot as usize].distance(used.points[0].target) < Drag::MAX_REACH - 0.1);
    // The patch: a jump to the other side, then let go.
    solver.set_drag(Some(grip.drag_with(
        grip.point - Vec3::new(1.0e3, 0.0, 0.0),
        1.0e9,
        1.0e9,
    )));
    for _ in 0..30 {
        solver.frame();
    }
    solver.set_drag(None);
    for _ in 0..120 {
        solver.frame();
    }
    assert!(solver.x.iter().all(|x| x.is_finite()));
    assert!(solver.v.iter().all(|v| v.is_finite()));

    // No pinned slot, no slot that is not in the cloth, no target or stiffness that is not a
    // number is held; a drag with none left is no drag.
    let pin = solver.setup().pinned.iter().position(|&p| p).unwrap() as u32;
    let count = solver.setup().vertex_count() as u32;
    let point = |slot, target, stiffness| DragPoint {
        slot,
        target,
        stiffness,
    };
    for bad in [
        point(pin, first, 10.0),
        point(count, first, 10.0),
        point(slot, Vec3::NAN, 10.0),
        point(slot, Vec3::INFINITY, 10.0),
        point(slot, first, f32::NAN),
    ] {
        let only = Drag {
            points: vec![bad],
            reach: 0.01,
        };
        assert_eq!(solver.set_drag(Some(only)), None, "{bad:?}");
        let with_good = Drag {
            points: vec![bad, point(slot, first, 10.0)],
            reach: 0.01,
        };
        assert_eq!(
            solver.set_drag(Some(with_good)).unwrap().points,
            vec![point(slot, first, 10.0)]
        );
    }
    let no_reach = Drag {
        points: vec![point(slot, first, 10.0)],
        reach: f32::NAN,
    };
    assert_eq!(solver.set_drag(Some(no_reach)), None);
    // A negative stiffness pulls nothing; a negative reach is 0; at most MAX_POINTS points.
    let soft = Drag {
        points: vec![point(slot, first, -5.0); MAX_POINTS + 3],
        reach: -1.0,
    };
    let used = solver.set_drag(Some(soft)).unwrap();
    assert_eq!(used.points[0].stiffness, 0.0);
    assert_eq!(used.reach, 0.0);
    assert_eq!(used.points.len(), MAX_POINTS);
}

#[test]
fn a_dragged_patch_stays_out_of_the_body() {
    // A ball behind the hanging cloth (ticket 15's body): the pointer pulls the patch into it,
    // but the springs come before the contact in each vertex's block, so the contact keeps them
    // out.
    let settled = sheet(Fabric::COTTON, 25.0, Pins::Corners);
    let middle = settled.x.iter().copied().sum::<Vec3>() / settled.x.len() as f32;
    let center = middle - Vec3::new(0.0, 0.0, 0.12);
    let ball = move |p: DVec3| (p - center.as_dvec3()).length() - 0.08;
    let body = Body::from_distance(
        ball,
        center.as_dvec3() - DVec3::splat(0.15),
        center.as_dvec3() + DVec3::splat(0.15),
        0.005,
        0.0,
    );
    let mut solver = CpuSolver::new(
        settled.setup().clone().with_body(Arc::new(body)),
        SimParams::default(),
    );
    solver.x.clone_from(&settled.x);
    let grip = grab(&solver, middle.x as f64, middle.y as f64);
    let start = grip.point;
    for frame in 0..90 {
        let target = start.lerp(center, ((frame + 1) as f32 / 30.0).min(1.0));
        solver.set_drag(Some(grip.drag(target)));
        solver.frame();
        for &(slot, _, _) in &grip.held {
            let gap = ball(solver.x[slot as usize].as_dvec3());
            assert!(gap > 0.0, "frame {frame}: {:.1} mm inside", -gap * 1000.0);
        }
    }
    // It went as far as the ball lets it: onto its surface.
    let gap = ball(grip.point_at(&solver.x).as_dvec3());
    assert!(gap < 0.01, "{:.1} mm from the ball", gap * 1000.0);
    assert!(solver.x.iter().all(|x| x.is_finite()));
}
