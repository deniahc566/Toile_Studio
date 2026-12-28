//! The CPU reference solver: a hanging piece settles, keeps its size, sags the right way, stays
//! symmetric, and the warp/weft stiffness matters; the setup's colouring and bending.

use glam::{DVec2, Vec3};
use toile_engine::geometry::{Point, Segment};
use toile_engine::{ElasticBand, PieceId};
use toile_mesher::{Mesh, MeshInput, mesh};
use toile_sim::color::is_valid_coloring;
use toile_sim::energy::hinge_energy;
use toile_sim::place::{START_TOP, START_Z, initial_positions, top_corners};
use toile_sim::{ClothPiece, ClothSetup, CpuSolver, Fabric, SimParams, is_calm};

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

/// A hanging piece with a vertical warp (grain angle 0).
fn hanging(mesh: &Mesh, fabric: Fabric) -> ClothPiece<'_> {
    let positions = initial_positions(mesh);
    let pins = top_corners(mesh, &positions);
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

fn run(setup: ClothSetup, params: SimParams, frames: usize) -> CpuSolver {
    let mut solver = CpuSolver::new(setup, params);
    for _ in 0..frames {
        solver.frame();
    }
    solver
}

/// The largest relative stretch of a triangle edge.
fn max_stretch(solver: &CpuSolver) -> f32 {
    solver
        .setup()
        .rest_edges()
        .iter()
        .map(|&([a, b], rest)| solver.x[a as usize].distance(solver.x[b as usize]) / rest - 1.0)
        .fold(f32::MIN, f32::max)
}

#[test]
fn the_first_position_is_flat_in_front_of_the_avatar_and_pinned_at_the_top_corners() {
    let mesh = rectangle(-100.0, 200.0, 300.0, 20.0);
    let positions = initial_positions(&mesh);
    let top = positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let bottom = positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!((top - START_TOP).abs() < 1.0e-6);
    assert!((top - bottom - 0.3).abs() < 1.0e-5);
    // Wrapped on a cylinder without stretch: the sides in the plane z = START_Z, the middle nearer.
    let near = positions.iter().map(|p| p.z).fold(f32::MIN, f32::max);
    let far = positions.iter().map(|p| p.z).fold(f32::MAX, f32::min);
    assert!((far - START_Z).abs() < 1.0e-6);
    assert!((0.01..0.02).contains(&(near - START_Z)), "{near}");
    for &[a, b] in &mesh.edges() {
        let rest = mesh.positions[a as usize].distance(mesh.positions[b as usize]) as f32 * 1.0e-3;
        let now = positions[a as usize].distance(positions[b as usize]);
        assert!((now / rest - 1.0).abs() < 2.0e-3, "{now} vs {rest}");
    }
    // The triangles face the viewer (+z).
    for &[a, b, c] in &mesh.triangles {
        let [a, b, c] = [a, b, c].map(|i| positions[i as usize]);
        assert!((b - a).cross(c - a).z > 0.0);
    }
    let pins = top_corners(&mesh, &positions);
    assert_eq!(pins.len(), 2);
    let mut xs: Vec<f32> = pins.iter().map(|&v| positions[v as usize].x).collect();
    xs.sort_by(f32::total_cmp);
    assert!((xs[0] + xs[1]).abs() < 1.0e-6 && xs[1] > 0.09, "{xs:?}");
    assert!(pins.iter().all(|&v| positions[v as usize].y == START_TOP));
}

#[test]
fn the_colouring_is_valid_and_the_slots_follow_it() {
    let mesh = rectangle(0.0, 300.0, 200.0, 15.0);
    let other = rectangle(400.0, 100.0, 100.0, 10.0);
    let setup = ClothSetup::build(&[hanging(&mesh, Fabric::COTTON), {
        let mut p = hanging(&other, Fabric::COTTON);
        p.piece = PieceId(2);
        p
    }]);
    assert_eq!(
        setup.vertex_count(),
        mesh.vertex_count() + other.vertex_count()
    );
    let mut colors = vec![u32::MAX; setup.vertex_count()];
    for (c, range) in setup.colors.iter().enumerate() {
        for slot in range.clone() {
            colors[slot as usize] = c as u32;
        }
    }
    assert!(
        colors.iter().all(|&c| c != u32::MAX),
        "every slot has a colour"
    );
    assert!(is_valid_coloring(&colors, setup.elements()));
    // Triangles with their bending hinges (two-ring coupling) need more than 3 colours, but few.
    assert!(
        (4..=8).contains(&setup.colors.len()),
        "{} colours",
        setup.colors.len()
    );
    // Each piece maps its mesh vertices to distinct slots with the same first positions.
    let piece = &setup.pieces[1];
    let first = initial_positions(&other);
    for (v, &slot) in piece.slots.iter().enumerate() {
        assert_eq!(setup.positions[slot as usize], first[v]);
    }
    // Every adjacency entry points back to an element that has the slot at that corner.
    for slot in 0..setup.vertex_count() {
        for &e in setup.entries(slot) {
            let (kind, corner, element) = toile_sim::split_entry(e);
            let v = match kind {
                toile_sim::KIND_TRIANGLE => setup.triangles[element as usize].v[corner as usize],
                _ => setup.hinges[element as usize].v[corner as usize],
            };
            assert_eq!(v as usize, slot);
        }
    }
}

#[test]
fn a_pinned_square_settles_its_energy_goes_down_and_nothing_is_nan() {
    let mesh = rectangle(-150.0, 300.0, 300.0, 20.0);
    let setup = ClothSetup::build(&[hanging(&mesh, Fabric::COTTON)]);
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let total = |s: &CpuSolver| s.kinetic_energy() + s.gravity_energy() + s.elastic_energy();
    let start = total(&solver);
    let mut last = start;
    let mut calm_from = None;
    for frame in 0..360 {
        solver.frame();
        assert!(solver.x.iter().all(|x| x.is_finite()), "frame {frame}");
        let now = total(&solver);
        // Implicit Euler only takes energy away (a little slack for the unconverged steps).
        assert!(
            now <= last + 1.0e-4 * start.abs().max(1.0),
            "frame {frame}: {now} > {last}"
        );
        last = now;
        if is_calm(solver.rms_speed(), solver.max_speed()) {
            calm_from.get_or_insert(frame);
        } else {
            calm_from = None;
        }
    }
    assert!(last < start);
    // At rest by the app's rule within 5 s, and it stays so.
    let calm_from = calm_from.expect("at rest at the end");
    assert!(calm_from < 300, "at rest only from frame {calm_from}");
}

#[test]
fn a_stiff_cloth_keeps_its_edge_lengths() {
    let mesh = rectangle(-150.0, 300.0, 300.0, 20.0);
    let setup = ClothSetup::build(&[hanging(&mesh, Fabric::COTTON)]);
    let solver = run(setup, SimParams::default(), 240);
    let stretch = max_stretch(&solver);
    assert!(stretch < 0.05, "an edge is {:.1} % longer", stretch * 100.0);
}

#[test]
fn gravity_pulls_the_free_edge_down_and_a_symmetric_piece_stays_symmetric() {
    let mesh = rectangle(-150.0, 300.0, 200.0, 20.0);
    let setup = ClothSetup::build(&[hanging(&mesh, Fabric::COTTON)]);
    let first = setup.positions.clone();
    let solver = run(setup, SimParams::default(), 180);
    // Every free vertex is lower than at the start, or level (the top edge near the pins).
    let pinned = &solver.setup().pinned;
    let mut lowest_drop = 0.0f32;
    for (i, x) in solver.x.iter().enumerate() {
        if pinned[i] {
            assert_eq!(*x, first[i]);
            continue;
        }
        assert!(x.y <= first[i].y + 1.0e-3, "vertex {i} rose to {}", x.y);
        lowest_drop = lowest_drop.max(first[i].y - x.y);
    }
    // The curved top edge between the pins drapes down.
    assert!(lowest_drop > 0.003, "the cloth sagged {lowest_drop} m");
    // Mirror symmetry about x = 0: each vertex has a mirror vertex at rest; their positions mirror.
    // (The mesh is not exactly symmetric, so compare the shapes: the mean x stays 0, the lowest
    // points on both sides are at the same height.)
    let mean_x: f32 = solver.x.iter().map(|x| x.x).sum::<f32>() / solver.x.len() as f32;
    assert!(mean_x.abs() < 2.0e-3, "mean x {mean_x}");
    let low = |side: f32| {
        solver
            .x
            .iter()
            .filter(|x| x.x * side > 0.12)
            .map(|x| x.y)
            .fold(f32::MAX, f32::min)
    };
    assert!(
        (low(1.0) - low(-1.0)).abs() < 3.0e-3,
        "{} vs {}",
        low(1.0),
        low(-1.0)
    );
}

#[test]
fn a_mirrored_setup_gives_a_mirrored_result() {
    // The same mesh mirrored in x (triangles turned back to counterclockwise): the results mirror
    // to rounding, vertex by vertex.
    let mesh = rectangle(-150.0, 300.0, 200.0, 25.0);
    let mut mirrored = mesh.clone();
    for p in &mut mirrored.positions {
        p.x = -p.x;
    }
    for t in &mut mirrored.triangles {
        t.swap(1, 2);
    }
    let a = run(
        ClothSetup::build(&[hanging(&mesh, Fabric::COTTON)]),
        SimParams::default(),
        90,
    );
    let b = run(
        ClothSetup::build(&[hanging(&mirrored, Fabric::COTTON)]),
        SimParams::default(),
        90,
    );
    let (sa, sb) = (&a.setup().pieces[0].slots, &b.setup().pieces[0].slots);
    let mut worst = 0.0f32;
    for v in 0..mesh.vertex_count() {
        let pa = a.x[sa[v] as usize];
        let pb = b.x[sb[v] as usize];
        worst = worst.max(pa.distance(Vec3::new(-pb.x, pb.y, pb.z)));
    }
    assert!(worst < 2.0e-3, "the mirrored run differs by {worst} m");
}

#[test]
fn a_stiffer_warp_stretches_less_along_the_warp() {
    // A soft, heavy fabric so that the stretch is visible; the warp vertical (along the hang).
    let soft = Fabric {
        stretch_warp: 400.0,
        stretch_weft: 400.0,
        density_gsm: 400.0,
        ..Fabric::COTTON
    };
    let mesh = rectangle(-100.0, 200.0, 400.0, 20.0);
    let length = |warp: f32, weft: f32| {
        let fabric = Fabric {
            stretch_warp: warp,
            stretch_weft: weft,
            ..soft
        };
        let solver = run(
            ClothSetup::build(&[hanging(&mesh, fabric)]),
            SimParams::default(),
            180,
        );
        // The mean height of the bottom edge below the top.
        let bottom: Vec<f32> = solver.setup().pieces[0]
            .slots
            .iter()
            .zip(&mesh.positions)
            .filter(|(_, p)| p.y > 399.0)
            .map(|(&s, _)| START_TOP - solver.x[s as usize].y)
            .collect();
        bottom.iter().sum::<f32>() / bottom.len() as f32
    };
    let stiff_warp = length(2000.0, 20.0);
    let soft_warp = length(20.0, 2000.0);
    assert!(
        stiff_warp + 0.01 < soft_warp,
        "stiff warp hangs to {stiff_warp} m, soft warp to {soft_warp} m"
    );
}

#[test]
fn a_flat_hinge_has_no_bending_energy() {
    let mesh = rectangle(0.0, 200.0, 100.0, 20.0);
    let setup = ClothSetup::build(&[hanging(&mesh, Fabric::COTTON)]);
    assert!(!setup.hinges.is_empty());
    // Flat (the pattern in metres), then moved and turned: no energy.
    let flat: Vec<Vec3> = setup
        .pattern
        .iter()
        .map(|&[x, y]| Vec3::new(x * 1.0e-3, -y * 1.0e-3, 0.0))
        .collect();
    let turn = glam::Quat::from_rotation_y(0.7);
    for hinge in &setup.hinges {
        let x = hinge.v.map(|v| flat[v as usize]);
        assert!(hinge_energy(hinge, x) < 1.0e-12);
        let turned = x.map(|p| turn * p + Vec3::new(0.3, -0.2, 0.1));
        assert!(hinge_energy(hinge, turned) < 1.0e-10);
    }
}

#[test]
fn bending_matches_the_plate_energy() {
    // A piece bent into a cylinder of radius R stores bend / 2 / R² per square metre (the curvature
    // across the axis); with a warp/weft difference, the stiffness of the bent direction.
    let mesh = rectangle(0.0, 200.0, 200.0, 8.0);
    let fabric = Fabric {
        bend_warp: 2.0e-5,
        bend_weft: 2.0e-5,
        ..Fabric::COTTON
    };
    let setup = ClothSetup::build(&[hanging(&mesh, fabric)]);
    let area: f32 = 0.04;
    let radius = 0.15f32;
    for axis_along_y in [true, false] {
        // Wrap the pattern (metres) around a cylinder whose axis is along y or x.
        let wrapped: Vec<Vec3> = setup
            .pattern
            .iter()
            .map(|&[x, y]| {
                let (u, w) = (x * 1.0e-3, y * 1.0e-3);
                let (s, t) = if axis_along_y { (u, w) } else { (w, u) };
                let angle = s / radius;
                Vec3::new(radius * angle.sin(), t, radius * (1.0 - angle.cos()))
            })
            .collect();
        let energy: f32 = setup
            .hinges
            .iter()
            .map(|h| hinge_energy(h, h.v.map(|v| wrapped[v as usize])))
            .sum();
        let expected = 0.5 * 2.0e-5 / (radius * radius) * area;
        let ratio = energy / expected;
        // The edges near the outline have no hinge on one side: a little less than the plate.
        assert!(
            (0.85..1.1).contains(&ratio),
            "axis along y {axis_along_y}: ratio {ratio}"
        );
    }
}

#[test]
fn the_reset_puts_the_cloth_back() {
    let mesh = rectangle(-100.0, 200.0, 200.0, 25.0);
    let setup = ClothSetup::build(&[hanging(&mesh, Fabric::COTTON)]);
    let mut solver = run(setup.clone(), SimParams::default(), 20);
    assert_ne!(solver.x, setup.positions);
    solver.reset();
    assert_eq!(solver.x, setup.positions);
    assert_eq!(solver.kinetic_energy(), 0.0);
}

#[test]
fn a_free_piece_falls_with_gravity_face_on_and_edge_on() {
    // No pins (so its vertices start each step with gravity), no air drag: after 0.5 s the
    // centre has fallen ½ g t², whether it falls across its plane or in it.
    let mesh = rectangle(-150.0, 300.0, 300.0, 10.0);
    for edge_on in [false, true] {
        let mut piece = hanging(&mesh, Fabric::COTTON);
        piece.pins.clear();
        piece.positions = mesh
            .positions
            .iter()
            .map(|p| {
                let (x, y) = ((p.x * 1.0e-3) as f32, (p.y * 1.0e-3) as f32);
                if edge_on {
                    Vec3::new(x, 1.6 - y, 0.3)
                } else {
                    Vec3::new(x, 1.6, y)
                }
            })
            .collect();
        let start: f32 =
            piece.positions.iter().map(|p| p.y).sum::<f32>() / mesh.vertex_count() as f32;
        let params = SimParams {
            air_damping: 0.0,
            ..SimParams::default()
        };
        let solver = run(ClothSetup::build(&[piece]), params, 30);
        let fallen = start - solver.x.iter().map(|x| x.y).sum::<f32>() / solver.x.len() as f32;
        let exact = 0.5 * 9.81 * 0.25;
        assert!(
            (fallen / exact - 1.0).abs() < 0.02,
            "edge-on {edge_on}: fell {fallen} m, not {exact} m"
        );
        assert!(max_stretch(&solver) < 0.01);
    }
}

#[test]
fn an_elastic_gathers_the_edge_it_is_on() {
    // v2 ticket 37: a hanging jersey square with an elastic of 70 % on its hem. Its rest shape
    // along that edge is the elastic's length, and the elastic (500 N/m) is stiffer than the
    // jersey (123 N/m along the weft): the hem comes in toward 140 mm, the top stays.
    let mesh = rectangle(0.0, 200.0, 200.0, 10.0);
    let jersey = Fabric::preset("cotton-spandex-jersey").unwrap();
    let hem = |ratio: Option<f64>| {
        let mut piece = hanging(&mesh, jersey);
        piece.elastic = ratio
            .map(|ratio| ElasticBand {
                path: vec![Point::new(0.0, 200.0), Point::new(200.0, 200.0)],
                ratio,
                edge: true,
            })
            .into_iter()
            .collect();
        let setup = ClothSetup::build(&[piece]);
        let slots = setup.pieces[0].slots.clone();
        let solver = run(setup, SimParams::default(), 240);
        // The hem's length along its vertices (it may wave).
        let mut hem: Vec<usize> = (0..mesh.vertex_count())
            .filter(|&v| mesh.positions[v].y > 199.999)
            .collect();
        hem.sort_by(|&a, &b| mesh.positions[a].x.total_cmp(&mesh.positions[b].x));
        let x = solver.state().positions;
        let at = |v: usize| x[slots[v] as usize];
        let length: f32 = hem.windows(2).map(|w| at(w[0]).distance(at(w[1]))).sum();
        let chord = at(hem[0]).distance(at(*hem.last().unwrap()));
        println!("chord {:.1} mm", chord * 1e3);
        length
    };
    let (free, held) = (hem(None), hem(Some(0.7)));
    println!(
        "hem {:.1} mm, with the elastic {:.1} mm",
        free * 1e3,
        held * 1e3
    );
    assert!(free > 0.18, "{free}");
    assert!(held > 0.135 && held < 0.16, "{held} of {free}");
}

#[test]
fn an_elastic_never_makes_the_cloth_beside_it_softer() {
    // v2 ticket 37: the elastic is sewn to the cloth, so along its edge the two pull together.
    // Here the cloth (a canvas) is stiffer than the elastic's 500 N/m.
    let mesh = rectangle(0.0, 200.0, 200.0, 20.0);
    let canvas = Fabric::preset("canvas").unwrap();
    assert!(canvas.stretch_weft > 500.0);
    let stiffness = |elastic: bool| {
        let mut piece = hanging(&mesh, canvas);
        if elastic {
            piece.elastic.push(ElasticBand {
                path: vec![Point::new(0.0, 200.0), Point::new(200.0, 200.0)],
                ratio: 0.8,
                edge: true,
            });
        }
        ClothSetup::build(&[piece])
            .triangles
            .iter()
            .map(|t| {
                let [a, b, c, d] = t.dm_inv;
                let area = 0.5 / (a * d - b * c).abs();
                [t.stiffness[0] / area, t.stiffness[1] / area]
            })
            .collect::<Vec<_>>()
    };
    let (plain, held) = (stiffness(false), stiffness(true));
    let mut stiffer = 0;
    for (p, h) in plain.iter().zip(&held) {
        for k in 0..2 {
            // Areas are of the rest shape, which the elastic shortens.
            assert!(h[k] >= p[k] * 0.999, "{h:?} of {p:?}");
        }
        stiffer += usize::from(h[0] > p[0] + 400.0);
    }
    assert!(stiffer > 0, "no triangle holds the elastic");
}
