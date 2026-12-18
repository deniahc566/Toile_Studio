//! Ticket 46: the cloth collides with itself and with its other pieces, and pieces have layers. A
//! sheet folded onto itself does not pass through; two sheets dropped on each other stay apart; a
//! piece of a higher layer stays outside a lower one, also when it starts on the wrong side.

use std::sync::Arc;

use glam::{DVec2, DVec3, Vec3};
use toile_engine::PieceId;
use toile_engine::geometry::{Point, Segment};
use toile_mesher::{Mesh, MeshInput, mesh};
use toile_sim::collide::CLOTH_GAP;
use toile_sim::{Body, ClothPiece, ClothSetup, CpuSolver, Fabric, SimParams};

/// A rectangle mesh in the pattern (mm, y down): `x0`, `y0`, `width`, `height`, edge `h`.
fn rectangle(x0: f64, y0: f64, width: f64, height: f64, h: f64) -> Mesh {
    let corners = [
        Point::new(x0, y0),
        Point::new(x0 + width, y0),
        Point::new(x0 + width, y0 + height),
        Point::new(x0, y0 + height),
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

fn piece<'a>(
    id: u64,
    mesh: &'a Mesh,
    fabric: Fabric,
    positions: Vec<Vec3>,
    pins: Vec<u32>,
    layer: u32,
) -> ClothPiece<'a> {
    ClothPiece {
        piece: PieceId(id),
        mesh,
        generation: 1,
        warp: DVec2::new(0.0, 1.0),
        weft: DVec2::new(1.0, 0.0),
        mirror: None,
        fabric,
        positions,
        pins,
        gravity_start: None,
        layer,
    }
}

/// The contact distance of two layers of `fabric`: [`CLOTH_GAP`] and its thickness.
fn contact_distance(fabric: &Fabric) -> f32 {
    CLOTH_GAP + fabric.thickness_mm * 1.0e-3
}

/// The strip of the fold test, 240 × 80 mm at edge `h` mm, folded over in 3D: its first 100 mm
/// flat at y = 1 m and pinned (a table), then a half turn of radius 20 mm up, then the rest flat
/// 40 mm above, back over the first part. Returns the mesh, the positions, the pins and the
/// pattern x where the top part starts.
fn folded_strip(h: f64) -> (Mesh, Vec<Vec3>, Vec<u32>, f64) {
    let mesh = rectangle(0.0, 0.0, 240.0, 80.0, h);
    let radius = 20.0;
    let bend = 100.0;
    let top = bend + std::f64::consts::PI * radius;
    let positions = mesh
        .positions
        .iter()
        .map(|p| {
            let (s, t) = (p.x, p.y);
            let (x, y) = if s <= bend {
                (s, 0.0)
            } else if s <= top {
                let a = (s - bend) / radius;
                (bend + radius * a.sin(), radius * (1.0 - a.cos()))
            } else {
                (bend - (s - top), 2.0 * radius)
            };
            Vec3::new(
                (x * 1.0e-3) as f32,
                (1.0 + y * 1.0e-3) as f32,
                (t * 1.0e-3) as f32,
            )
        })
        .collect();
    let pins = (0..mesh.vertex_count() as u32)
        .filter(|&v| mesh.positions[v as usize].x <= bend + 1.0e-9)
        .collect();
    (mesh, positions, pins, top)
}

/// The folded strip at edge `h` (see [`folded_strip`]) for 240 frames: the lowest its top part
/// comes over the table in any frame and at the end, metres, and the most contacts in a frame.
fn fold(h: f64, collide: bool) -> (f32, f32, usize) {
    let (mesh, positions, pins, top) = folded_strip(h);
    let setup = ClothSetup::build(&[piece(1, &mesh, Fabric::COTTON, positions, pins, 0)])
        .with_cloth_collision(collide);
    let slots = setup.pieces[0].slots.clone();
    let mut solver = CpuSolver::new(setup, SimParams::default());
    // The lowest the top part comes over the table, metres (y − 1).
    let over = |solver: &CpuSolver| {
        slots
            .iter()
            .enumerate()
            .filter(|&(v, _)| mesh.positions[v].x > top + 20.0)
            .map(|(_, &slot)| solver.x[slot as usize].y - 1.0)
            .fold(f32::MAX, f32::min)
    };
    let (mut lowest, mut contacts) = (f32::MAX, 0);
    for _ in 0..240 {
        solver.frame();
        contacts = contacts.max(solver.contacts().map_or(0, |c| c.count()));
        lowest = lowest.min(over(&solver));
    }
    let end = over(&solver);
    println!(
        "{h} mm, collide {collide}: lowest over the table {:.2} mm (at the end {:.2} mm), {contacts} contacts, rms speed {:.4} m/s",
        lowest * 1.0e3,
        end * 1.0e3,
        solver.rms_speed()
    );
    (lowest, end, contacts)
}

#[test]
fn a_sheet_folded_onto_itself_does_not_pass_through() {
    let gap = contact_distance(&Fabric::COTTON);
    // No vertex on the wrong side, and the top part rests at the contact distance less a
    // tolerance (the penalty gives a little under the fold's weight).
    let (lowest, end, contacts) = fold(10.0, true);
    assert!(contacts > 0);
    assert!(lowest > 0.0, "{lowest}");
    assert!(end > gap - 0.5e-3, "{end} m");
    assert!(end < gap + 1.5e-3, "{end} m");
    // Without the collision the fold falls through the table.
    let (lowest, _, _) = fold(10.0, false);
    assert!(lowest < -0.01, "{lowest}");
}

/// The height of the triangle mesh `x` (slots of `mesh`'s vertices) under the point `p` (its x
/// and z), or `None` if no triangle is under it.
fn height_under(mesh: &Mesh, slots: &[u32], x: &[Vec3], p: Vec3) -> Option<f32> {
    mesh.triangles.iter().find_map(|&[a, b, c]| {
        let [a, b, c] = [a, b, c].map(|v| x[slots[v as usize] as usize]);
        let (u0, u1, u2) = (
            glam::Vec2::new(a.x, a.z),
            glam::Vec2::new(b.x, b.z),
            glam::Vec2::new(c.x, c.z),
        );
        let q = glam::Vec2::new(p.x, p.z);
        let d = (u1 - u0).perp_dot(u2 - u0);
        if d.abs() < 1.0e-12 {
            return None;
        }
        let v = (q - u0).perp_dot(u2 - u0) / d;
        let w = (u1 - u0).perp_dot(q - u0) / d;
        (v >= 0.0 && w >= 0.0 && v + w <= 1.0).then_some(a.y + (b.y - a.y) * v + (c.y - a.y) * w)
    })
}

/// A sheet lying flat at height `y` (pattern x → world x, pattern y → world z), metres.
fn flat(mesh: &Mesh, y: f32) -> Vec<Vec3> {
    mesh.positions
        .iter()
        .map(|p| Vec3::new((p.x * 1.0e-3) as f32, y, (p.y * 1.0e-3) as f32))
        .collect()
}

/// The outline vertices of a rectangle mesh.
fn border(mesh: &Mesh, x0: f64, y0: f64, width: f64, height: f64) -> Vec<u32> {
    (0..mesh.vertex_count() as u32)
        .filter(|&v| {
            let p = mesh.positions[v as usize];
            (p.x - x0).abs() < 1e-9
                || (p.x - x0 - width).abs() < 1e-9
                || (p.y - y0).abs() < 1e-9
                || (p.y - y0 - height).abs() < 1e-9
        })
        .collect()
}

/// The lowest gap of `upper`'s vertices over `lower` in the solver, metres (vertices with no
/// lower triangle under them are left out).
fn lowest_gap(solver: &CpuSolver, lower: &Mesh, upper: &Mesh) -> f32 {
    let setup = solver.setup();
    let (lo, up) = (&setup.pieces[0].slots, &setup.pieces[1].slots);
    (0..upper.vertex_count())
        .filter_map(|v| {
            let p = solver.x[up[v] as usize];
            Some(p.y - height_under(lower, lo, &solver.x, p)?)
        })
        .fold(f32::MAX, f32::min)
}

#[test]
fn two_sheets_dropped_on_each_other_stay_apart() {
    // A 200 mm square held at its border (a drum) and a 140 mm square of another piece dropped
    // on it from 15 mm above.
    let lower = rectangle(0.0, 0.0, 200.0, 200.0, 10.0);
    let upper = rectangle(30.0, 30.0, 140.0, 140.0, 10.0);
    let fabric = Fabric::COTTON;
    let gap = contact_distance(&fabric);
    let setup = ClothSetup::build(&[
        piece(
            1,
            &lower,
            fabric,
            flat(&lower, 1.0),
            border(&lower, 0.0, 0.0, 200.0, 200.0),
            0,
        ),
        piece(2, &upper, fabric, flat(&upper, 1.015), Vec::new(), 0),
    ])
    .with_cloth_collision(true);
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let mut lowest = f32::MAX;
    for frame in 0..300 {
        solver.frame();
        if frame % 5 == 4 {
            lowest = lowest.min(lowest_gap(&solver, &lower, &upper));
        }
    }
    let end = lowest_gap(&solver, &lower, &upper);
    let sag = 1.0 - solver.x.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    println!(
        "lowest gap {:.2} mm (at the end {:.2} mm), contact distance {:.2} mm, sag {:.1} mm, rms speed {:.4} m/s",
        lowest * 1.0e3,
        end * 1.0e3,
        gap * 1.0e3,
        sag * 1.0e3,
        solver.rms_speed()
    );
    assert!(lowest > 0.0, "{lowest}");
    assert!(end > gap - 0.5e-3, "{end}");
    assert!(sag > 2.0e-3, "the drum sags under the sheet: {sag}");
}

/// A body that is everything below y = 0.9 m (a floor): its normal is +y everywhere.
fn floor_body() -> Arc<Body> {
    Arc::new(Body::from_distance(
        |p: DVec3| p.y - 0.9,
        DVec3::new(-0.1, 0.85, -0.1),
        DVec3::new(0.35, 1.1, 0.35),
        0.01,
        -1.0,
    ))
}

#[test]
fn a_piece_of_a_higher_layer_found_inside_a_lower_one_goes_out_through_it() {
    // The drum of the test above on layer 0, and a 140 mm square of layer 1 1.5 mm under it
    // (inside: on the side of the body, here a floor below them), free. The setup gets the body
    // without `with_body`, so that the solver itself has to put it outside.
    let lower = rectangle(0.0, 0.0, 200.0, 200.0, 10.0);
    let upper = rectangle(30.0, 30.0, 140.0, 140.0, 10.0);
    let fabric = Fabric::COTTON;
    let gap = contact_distance(&fabric);
    for (layer, outside) in [(1, true), (0, false)] {
        let mut setup = ClothSetup::build(&[
            piece(
                1,
                &lower,
                fabric,
                flat(&lower, 1.0),
                border(&lower, 0.0, 0.0, 200.0, 200.0),
                0,
            ),
            piece(2, &upper, fabric, flat(&upper, 0.9985), Vec::new(), layer),
        ])
        .with_cloth_collision(true);
        setup.body = Some(floor_body());
        let mut solver = CpuSolver::new(setup, SimParams::default());
        for _ in 0..240 {
            solver.frame();
        }
        let end = lowest_gap(&solver, &lower, &upper);
        let highest = lowest_gap_max(&solver, &lower, &upper);
        println!(
            "layer {layer}: gap of the square over the drum {:.2} to {:.2} mm (contact distance {:.2} mm)",
            end * 1.0e3,
            highest * 1.0e3,
            gap * 1.0e3
        );
        if outside {
            assert!(end > gap - 0.5e-3, "{end}");
        } else {
            // On the same layer it stays on the side it is on: under the drum.
            assert!(highest < 0.0, "{highest}");
        }
    }
}

/// The highest gap of `upper`'s vertices over `lower` (see [`lowest_gap`]).
fn lowest_gap_max(solver: &CpuSolver, lower: &Mesh, upper: &Mesh) -> f32 {
    let setup = solver.setup();
    let (lo, up) = (&setup.pieces[0].slots, &setup.pieces[1].slots);
    (0..upper.vertex_count())
        .filter_map(|v| {
            let p = solver.x[up[v] as usize];
            Some(p.y - height_under(lower, lo, &solver.x, p)?)
        })
        .fold(f32::MIN, f32::max)
}

#[test]
fn a_piece_of_a_higher_layer_placed_on_a_lower_one_starts_outside_it() {
    // Both squares at the same height: `with_body` puts the one of layer 1 outside (above, away
    // from the floor body), at the contact distance.
    let lower = rectangle(0.0, 0.0, 200.0, 200.0, 10.0);
    let upper = rectangle(30.0, 30.0, 140.0, 140.0, 10.0);
    let fabric = Fabric::COTTON;
    let gap = contact_distance(&fabric);
    for start in [1.0f32, 0.995] {
        let setup = ClothSetup::build(&[
            piece(
                1,
                &lower,
                fabric,
                flat(&lower, 1.0),
                border(&lower, 0.0, 0.0, 200.0, 200.0),
                0,
            ),
            piece(2, &upper, fabric, flat(&upper, start), Vec::new(), 1),
        ])
        .with_cloth_collision(true)
        .with_body(floor_body());
        let solver = CpuSolver::new(setup, SimParams::default());
        let first = lowest_gap(&solver, &lower, &upper);
        assert!(first >= gap, "{start}: {first}");
        assert!(first < gap + 0.5e-3, "{start}: {first}");
    }
}

/// The sample bodice with a neck facing on layer 1: a band 50 mm deep along the front's neckline
/// (the same curve), sewn to it, placed where it is sewn (over the front at the neckline). Its
/// engine and the facing's id.
fn bodice_with_a_facing() -> (toile_engine::Engine, PieceId) {
    use toile_engine::sample::{SampleNames, sample};
    use toile_engine::{Command, EdgeSpan, Engine, HandleEnd, Piece, SegmentKind};
    let mut engine = Engine::new();
    engine
        .load(
            &sample(
                "bodice",
                &SampleNames::new("Sample bodice", "Front", "Back"),
            )
            .unwrap(),
        )
        .unwrap();
    let front = engine.pieces().next().unwrap().clone();
    // The front's neckline: the curve between its two neck points (y = 0).
    let (neck, from, ctrl1, ctrl2, to) = front
        .segments()
        .find_map(|(start, from, segment)| match segment {
            Segment::Cubic { ctrl1, ctrl2, to } if from.y == 0.0 && to.y == 0.0 => {
                Some((start, from, ctrl1, ctrl2, to))
            }
            _ => None,
        })
        .unwrap();
    let neck_end = front.segment_end(neck).unwrap();
    let dx = 700.0;
    let at = |p: Point, dy: f64| Point::new(p.x + dx, p.y + dy);
    engine
        .apply(Command::AddPiece {
            points: vec![at(from, 0.0), at(to, 0.0), at(to, 50.0), at(from, 50.0)],
            name: "Facing".into(),
        })
        .unwrap();
    let facing: Piece = engine.pieces().last().unwrap().clone();
    let id = facing.id();
    let point = |p: Point| {
        facing
            .outline()
            .iter()
            .map(|s| s.start)
            .find(|&s| facing.point(s).unwrap().distance(p) < 1e-9)
            .unwrap()
    };
    let (a, b, c, d) = (
        point(at(from, 0.0)),
        point(at(to, 0.0)),
        point(at(to, 50.0)),
        point(at(from, 50.0)),
    );
    for (segment, h1, h2) in [
        (a, at(ctrl1, 0.0), at(ctrl2, 0.0)),
        (c, at(ctrl2, 50.0), at(ctrl1, 50.0)),
    ] {
        let start = if facing.segment_end(segment) == Some(if segment == a { b } else { d }) {
            segment
        } else {
            panic!("the facing's outline is not in the order of its points")
        };
        engine
            .apply(Command::ConvertSegment {
                segment: start,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        for (handle, position) in [(HandleEnd::Start, h1), (HandleEnd::End, h2)] {
            engine
                .apply(Command::MoveHandle {
                    segment: start,
                    handle,
                    position,
                })
                .unwrap();
        }
    }
    engine
        .apply(Command::AddSeam {
            a: EdgeSpan::new(front.id(), neck, neck_end),
            b: EdgeSpan::new(id, a, b),
        })
        .unwrap();
    // At 15 mm (the bodice at 20 mm; the seam slack of the facing and the front is the mean of
    // their mean edges). At 10 mm the turned facing pushed on the front at the neckline and did
    // not come to rest in 1200 frames: its turned rest shape is ticket 52's.
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![id],
            length: 15.0,
        })
        .unwrap();
    engine
        .apply(Command::PlacePieces {
            pieces: vec![id],
            point: Some("torso-front".into()),
        })
        .unwrap();
    // Where it is sewn: its box's centre where the front has that point (the front's box centre is
    // on the placement point; `shift` is up the axis).
    let centre = |piece: &Piece| {
        let bounds = piece.path().bounds();
        (bounds.min.y + bounds.max.y) * 0.5
    };
    let up = centre(engine.piece(id).unwrap()) - centre(&front);
    let mut placement = engine.piece(id).unwrap().placement().unwrap().clone();
    placement.shift = Point::new(0.0, -up);
    engine
        .apply(Command::SetPlacement {
            piece: id,
            placement,
        })
        .unwrap();
    engine
        .apply(Command::SetPieceLayer {
            pieces: vec![id],
            layer: 1,
        })
        .unwrap();
    (engine, id)
}

#[test]
fn the_sample_bodice_with_a_facing_on_layer_1_rests_with_the_facing_outside() {
    use toile_avatar::{Avatar, Shape};
    use toile_mesher::mesh_inputs;
    use toile_sim::{cloth_seams, is_calm, sew::seam_gaps, unpin_sewn};
    let (engine, facing) = bodice_with_a_facing();
    let meshes: Vec<(PieceId, Mesh)> = mesh_inputs(&engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| ClothPiece::placed(engine.piece(*id)?, mesh, 1, Avatar::sample()))
        .collect();
    assert_eq!(pieces.len(), 3);
    assert_eq!(pieces[2].layer, 1);
    // The facing in silk satin (light and soft: it lies on the front; a 50 mm band of the
    // default fabric stands off the neckline), the bodice in the default fabric.
    pieces[2].fabric = Fabric::preset("silk-satin").unwrap();
    let seams = cloth_seams(&engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    let body = Arc::new(Body::of_shape(Shape::sample()));
    let setup = ClothSetup::sewn(&pieces, &seams)
        .with_cloth_collision(true)
        .with_body(body.clone());
    let gap = contact_distance(&Fabric::default()) / 2.0
        + contact_distance(&Fabric::preset("silk-satin").unwrap()) / 2.0;
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let (mut calm, mut rest, mut contacts) = (0, None, 0);
    for frame in 0..1200 {
        solver.frame();
        contacts = contacts.max(solver.contacts().map_or(0, |c| c.count()));
        calm = if is_calm(solver.rms_speed(), solver.max_speed()) {
            calm + 1
        } else {
            0
        };
        if calm >= 30 {
            rest = Some(frame);
            break;
        }
    }
    let setup = solver.setup();
    let (front, cloth_facing) = (&setup.pieces[0], &setup.pieces[2]);
    assert_eq!(cloth_facing.piece, facing);
    // Each vertex of the facing over the front within 30 mm (more than 25 mm from its sewn edge in
    // the pattern; nearer, it and the front are neighbours across the seam): its gap to the
    // front, along the front's normal turned away from the body.
    let facing_mesh = &meshes.iter().find(|(id, _)| *id == facing).unwrap().1;
    let front_mesh = &meshes[0].1;
    let x = &solver.x;
    let collision = toile_sim::collide::Collision::new(setup).unwrap();
    let top = |v: usize| collision.seam_distance(cloth_facing.slots[v]) * 1000.0;
    let mut over = 0;
    let mut lowest = f32::MAX;
    for v in 0..facing_mesh.vertex_count() {
        if top(v) < 25.0 {
            continue;
        }
        let p = x[cloth_facing.slots[v] as usize];
        let under = front_mesh.triangles.iter().filter_map(|&[a, b, c]| {
            let [a, b, c] = [a, b, c].map(|k| x[front.slots[k as usize] as usize]);
            let (_, wb, wc) = toile_sim::collide::nearest_on_triangle(p, a, b, c);
            let q = a + (b - a) * wb + (c - a) * wc;
            let n = (b - a).cross(c - a).normalize_or_zero();
            let off = (p - q) - n * n.dot(p - q);
            // Over the triangle (its nearest point under the vertex), within 30 mm, the triangle
            // lying on the body (its normal within 60° of the body's: which side is outside).
            let out = body.obstacle(q).truncate();
            (off.length() < 1.0e-3 && (p - q).length() < 0.03 && n.dot(out).abs() > 0.5).then(
                || {
                    let n = if n.dot(out) < 0.0 { -n } else { n };
                    ((p - q).length(), n.dot(p - q))
                },
            )
        });
        if let Some((_, side)) = under.min_by(|a, b| a.0.total_cmp(&b.0)) {
            over += 1;
            lowest = lowest.min(side);
        }
    }
    let nearest = x
        .iter()
        .map(|p| Shape::sample().distance(p.as_dvec3()))
        .fold(f64::MAX, f64::min);
    let seam = seam_gaps(setup, x).fold(0.0, f32::max);
    println!(
        "bodice with a facing on layer 1: at rest at frame {rest:?}, {contacts} contacts at most; {over} facing vertices over the front, \
         the nearest {:.2} mm outside it (contact distance {:.2} mm); seams {:.2} mm; nearest to the body {:.2} mm",
        lowest * 1.0e3,
        gap * 1.0e3,
        seam * 1.0e3,
        nearest * 1.0e3
    );
    assert!(rest.is_some(), "not at rest");
    // Since the patches across a seam are not culled, the facing pushes on the front at its fold
    // and rests standing off it there (31 vertices within 30 mm before, 10 now): its turned rest
    // shape is ticket 52's.
    assert!(over >= 10, "{over} vertices of the facing over the front");
    assert!(
        lowest > gap - 0.5e-3,
        "a facing vertex {lowest} m from the front"
    );
    assert!(seam < 1.0e-3, "a seam is {seam} m open");
    assert!(nearest > 0.0, "a vertex is inside the body");
}

/// The cloth of a sample (`bodice`, `t-shirt`) on the sample avatar, sewn, with its body.
fn sample_setup(key: &str) -> ClothSetup {
    use toile_avatar::{Avatar, Shape};
    use toile_engine::sample::{SampleNames, sample};
    use toile_mesher::mesh_inputs;
    let mut engine = toile_engine::Engine::new();
    engine
        .load(&sample(key, &SampleNames::new("S", "Front", "Back")).unwrap())
        .unwrap();
    let meshes: Vec<(PieceId, Mesh)> = mesh_inputs(&engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| ClothPiece::placed(engine.piece(*id)?, mesh, 1, Avatar::sample()))
        .collect();
    let seams = toile_sim::cloth_seams(&engine, &pieces);
    toile_sim::unpin_sewn(&mut pieces, &seams);
    ClothSetup::sewn(&pieces, &seams)
        .with_cloth_collision(true)
        .with_body(Arc::new(Body::of_shape(Shape::sample())))
}

/// The bits of a contact (so that two lists compare bit for bit).
fn bits(c: &toile_sim::collide::ClothContact) -> [u32; 12] {
    let mut b = [0; 12];
    b[..4].copy_from_slice(&c.v);
    for k in 0..4 {
        b[4 + k] = c.w[k].to_bits();
    }
    for k in 0..3 {
        b[8 + k] = c.n[k].to_bits();
    }
    b[11] = c.corner;
    b
}

#[test]
fn the_search_finds_the_lists_of_the_search_slot_by_slot() {
    // `ClothContacts::detect` (each patch filters its candidates once, a test that several of its
    // slots need is done once) against `detect_by_slot` (each slot alone, as `find_contacts` in
    // the shader): the same lists, bit for bit, every 20 frames of the sewing and the drape.
    use toile_sim::collide::{ClothContacts, Collision};
    let (mesh, positions, pins, _) = folded_strip(10.0);
    let strip = ClothSetup::build(&[piece(1, &mesh, Fabric::COTTON, positions, pins, 0)])
        .with_cloth_collision(true);
    for (name, setup) in [
        ("folded strip", strip),
        ("bodice", sample_setup("bodice")),
        ("t-shirt", sample_setup("t-shirt")),
    ] {
        let collision = std::sync::Arc::new(Collision::new(&setup).unwrap());
        let mut solver = CpuSolver::new(setup, SimParams::default());
        let (mut compared, mut found) = (0, 0);
        let (mut fast_time, mut slow_time) = (0.0, 0.0);
        for frame in 0..=160 {
            if frame % 20 == 0 {
                let mut fast = ClothContacts::new(solver.setup(), collision.clone());
                let mut slow = fast.clone();
                let h = solver.params().frame_time;
                let start = std::time::Instant::now();
                fast.detect(solver.setup(), &solver.x, &solver.v, h);
                fast_time += start.elapsed().as_secs_f64();
                let start = std::time::Instant::now();
                slow.detect_by_slot(solver.setup(), &solver.x, &solver.v, h);
                slow_time += start.elapsed().as_secs_f64();
                assert_eq!(fast.active(), slow.active(), "{name}, frame {frame}");
                for &i in slow.active() {
                    let (a, b) = (fast.list(i as usize), slow.list(i as usize));
                    let a_bits: Vec<_> = a.contacts.iter().map(bits).collect();
                    let b_bits: Vec<_> = b.contacts.iter().map(bits).collect();
                    assert_eq!(a_bits, b_bits, "{name}, frame {frame}, slot {i}");
                    assert_eq!(a.first.to_bits(), b.first.to_bits(), "{name}, slot {i}");
                }
                compared += 1;
                found += slow.count();
            }
            solver.frame();
        }
        println!(
            "{name}: {compared} searches, {found} contacts; the search {:.2} ms, slot by slot {:.2} ms",
            fast_time * 1.0e3 / compared as f64,
            slow_time * 1.0e3 / compared as f64
        );
        assert!(found > 0, "{name}: no contact to compare");
    }
}

/// A 200 mm drum and a 200 × 120 mm sheet 3 mm over it at edge `h`, sewn to it along one edge
/// (pattern y = 0), both right side up (their normals are parallel), for 240 frames: the most
/// contacts pushing in a frame, the lowest gap of the sheet over the drum more than 20 mm from the
/// seam in any frame and at the end (m), and the largest seam gap at the end (m).
fn sewn_sheets(h: f64) -> (usize, f32, f32, f32) {
    let lower = rectangle(0.0, 0.0, 200.0, 200.0, h);
    let upper = rectangle(0.0, 0.0, 200.0, 120.0, h);
    let fabric = Fabric::COTTON;
    let seam = seam_between(1, (0, &lower, 0.0), (1, &upper, 0.0));
    assert_eq!(seam.a.vertices.len(), seam.b.vertices.len());
    let setup = ClothSetup::sewn(
        &[
            piece(
                1,
                &lower,
                fabric,
                flat(&lower, 1.0),
                border(&lower, 0.0, 0.0, 200.0, 200.0),
                0,
            ),
            piece(2, &upper, fabric, flat(&upper, 1.003), Vec::new(), 0),
        ],
        &[seam],
    )
    .with_cloth_collision(true);
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let (mut touching, mut lowest) = (0, f32::MAX);
    let away: Vec<usize> = (0..upper.vertex_count())
        .filter(|&v| upper.positions[v].y > 20.0)
        .collect();
    let gaps = |solver: &CpuSolver| {
        let setup = solver.setup();
        let (lo, up) = (&setup.pieces[0].slots, &setup.pieces[1].slots);
        away.iter()
            .filter_map(|&v| {
                let p = solver.x[up[v] as usize];
                Some(p.y - height_under(&lower, lo, &solver.x, p)?)
            })
            .fold(f32::MAX, f32::min)
    };
    for frame in 0..240 {
        solver.frame();
        let c = solver.contacts().unwrap();
        touching = touching.max(c.touching(&solver.x, &solver.setup().contacts));
        if frame % 5 == 4 {
            lowest = lowest.min(gaps(&solver));
        }
    }
    let (end, open) = (gaps(&solver), solver.max_seam_gap());
    println!(
        "sewn sheets at {h} mm: lowest gap away from the seam {:.2} mm (at the end {:.2} mm), {touching} contacts pushing, seam {:.2} mm",
        lowest * 1.0e3,
        end * 1.0e3,
        open * 1.0e3
    );
    (touching, lowest, end, open)
}

#[test]
fn two_sheets_sewn_at_an_edge_and_lying_on_each_other_push_apart_near_the_seam() {
    // The sheet rests on the drum up to the seam's band (the seam rule: about 12 mm), also in the
    // patches next to the seam.
    let gap = contact_distance(&Fabric::COTTON);
    let (touching, lowest, end, _) = sewn_sheets(10.0);
    assert!(touching > 50, "{touching} contacts pushing");
    assert!(lowest > 0.0, "{lowest}");
    assert!(end > gap - 0.5e-3, "{end}");
}

#[test]
fn the_slacks_follow_the_mesh_at_5_20_and_30_mm() {
    // The rest and seam slacks are shares of the pieces' mean edge: a fold at 5, 20 and 30 mm
    // does not pass through, and two sheets sewn at an edge rest on each other away from the seam
    // with the seam closed.
    let gap = contact_distance(&Fabric::COTTON);
    for h in [5.0, 20.0, 30.0] {
        let mesh = rectangle(0.0, 0.0, 240.0, 80.0, h);
        let setup = ClothSetup::build(&[piece(
            1,
            &mesh,
            Fabric::COTTON,
            flat(&mesh, 1.0),
            Vec::new(),
            0,
        )]);
        let edge = f32::from_bits(toile_sim::collide::Collision::new(&setup).unwrap().slots[0][3]);
        println!("{h} mm: mean edge {:.2} mm", edge * 1.0e3);
        assert!(
            (edge * 1.0e3 - h as f32).abs() < 0.2 * h as f32,
            "{h} mm: {edge}"
        );
        let (lowest, _, contacts) = fold(h, true);
        assert!(contacts > 0, "{h} mm");
        assert!(lowest > 0.0, "{h} mm: {lowest}");
        let (touching, lowest, end, open) = sewn_sheets(h);
        assert!(touching > 10, "{h} mm: {touching} contacts pushing");
        assert!(lowest > 0.0, "{h} mm: {lowest}");
        assert!(end > gap - 0.5e-3, "{h} mm: {end}");
        assert!(open < 1.0e-3, "{h} mm: seam {open}");
    }
}

/// The vertices of a rectangle mesh's outline at pattern `y`, by x (a side of a seam).
fn edge_at(mesh: &Mesh, y: f64) -> Vec<u32> {
    let mut v: Vec<u32> = (0..mesh.vertex_count() as u32)
        .filter(|&v| (mesh.positions[v as usize].y - y).abs() < 1e-9)
        .collect();
    v.sort_by(|&a, &b| {
        mesh.positions[a as usize]
            .x
            .total_cmp(&mesh.positions[b as usize].x)
    });
    v
}

/// A seam between the edges at pattern `ya` of piece `a` and `yb` of piece `b`.
fn seam_between(id: u64, a: (usize, &Mesh, f64), b: (usize, &Mesh, f64)) -> toile_sim::ClothSeam {
    toile_sim::ClothSeam {
        origin: toile_engine::SeamOrigin::Project(toile_engine::SeamId(id)),
        a: toile_sim::SewnSide {
            piece: a.0,
            vertices: edge_at(a.1, a.2),
            jumps: Vec::new(),
        },
        b: toile_sim::SewnSide {
            piece: b.0,
            vertices: edge_at(b.1, b.2),
            jumps: Vec::new(),
        },
    }
}

#[test]
fn two_pieces_sewn_to_each_other_collide_where_they_lie_near_two_other_seams() {
    // A 200 × 130 mm drum, a table piece sewn to its far edge (y = 130, pinned), a 200 × 120 mm
    // sheet 3 mm over the drum sewn to it at y = 0, and a strip sewn to the sheet's far edge
    // (y = 120) lying over the drum and the table. Near y = 120 the sheet lies on the drum near
    // two other seams (sheet–strip and drum–table): they are not neighbours, and collide.
    let drum = rectangle(0.0, 0.0, 200.0, 130.0, 10.0);
    let table = rectangle(0.0, 130.0, 200.0, 40.0, 10.0);
    let sheet = rectangle(0.0, 0.0, 200.0, 120.0, 10.0);
    let strip = rectangle(0.0, 120.0, 200.0, 40.0, 10.0);
    let fabric = Fabric::COTTON;
    let gap = contact_distance(&fabric);
    let all = |mesh: &Mesh| (0..mesh.vertex_count() as u32).collect::<Vec<_>>();
    let seams = [
        seam_between(1, (0, &drum, 0.0), (2, &sheet, 0.0)),
        seam_between(2, (0, &drum, 130.0), (1, &table, 130.0)),
        seam_between(3, (2, &sheet, 120.0), (3, &strip, 120.0)),
    ];
    let setup = ClothSetup::sewn(
        &[
            piece(
                1,
                &drum,
                fabric,
                flat(&drum, 1.0),
                border(&drum, 0.0, 0.0, 200.0, 130.0),
                0,
            ),
            piece(2, &table, fabric, flat(&table, 1.0), all(&table), 0),
            piece(3, &sheet, fabric, flat(&sheet, 1.003), Vec::new(), 0),
            piece(4, &strip, fabric, flat(&strip, 1.003), Vec::new(), 0),
        ],
        &seams,
    )
    .with_cloth_collision(true);
    // The sheet's vertices within 8 mm of its seam with the strip; the drum under them is within
    // 18 mm of its seam with the table (before ticket 46's review the two were neighbours: their
    // pieces are sewn at y = 0, and their distances to a seam of each added up to less than the
    // slack).
    let collision = toile_sim::collide::Collision::new(&setup).unwrap();
    let (drum_slots, sheet_slots) = (setup.pieces[0].slots.clone(), setup.pieces[2].slots.clone());
    let band: Vec<usize> = (0..sheet.vertex_count())
        .filter(|&v| sheet.positions[v].y >= 112.0)
        .collect();
    assert!(band.len() > 20, "{} vertices", band.len());
    for &v in &band {
        assert!(collision.seam_distance(sheet_slots[v]) <= 0.008);
    }
    let drum_set: std::collections::HashSet<u32> = drum_slots.iter().copied().collect();
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let (mut pushing, mut lowest) = (0, f32::MAX);
    let gaps = |solver: &CpuSolver| {
        let setup = solver.setup();
        let (lo, up) = (&setup.pieces[0].slots, &setup.pieces[2].slots);
        band.iter()
            .filter_map(|&v| {
                let p = solver.x[up[v] as usize];
                Some(p.y - height_under(&drum, lo, &solver.x, p)?)
            })
            .fold(f32::MAX, f32::min)
    };
    for frame in 0..240 {
        solver.frame();
        let contacts = solver.contacts().unwrap();
        let radius = |s: u32| solver.setup().contacts[s as usize].radius;
        let n = band
            .iter()
            .flat_map(|&v| contacts.list(sheet_slots[v] as usize).contacts)
            .filter(|c| {
                c.v.iter().any(|s| drum_set.contains(s))
                    && c.distance(&solver.x) < radius(c.v[0]) + radius(c.v[2])
            })
            .count();
        pushing = pushing.max(n);
        if frame % 5 == 4 {
            lowest = lowest.min(gaps(&solver));
        }
    }
    let end = gaps(&solver);
    println!(
        "near two other seams: {pushing} contacts of the sheet's band with the drum pushing, lowest gap {:.2} mm (at the end {:.2} mm), contact distance {:.2} mm",
        lowest * 1.0e3,
        end * 1.0e3,
        gap * 1.0e3
    );
    assert!(pushing > 10, "{pushing} contacts pushing");
    assert!(lowest > 0.0, "{lowest}");
    assert!(end > gap - 0.5e-3, "{end}");
}
