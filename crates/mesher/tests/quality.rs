//! Meshes of typical pieces: quality, area, boundary, forced counts, internal lines (also from
//! an engine piece), errors, and the time for a large piece.

use std::collections::HashMap;
use std::time::Instant;

use toile_engine::geometry::{Path, Point, Segment};
use toile_engine::{Command, Engine};
use toile_mesher::{Mesh, MeshError, MeshInput, mesh, sample_segment};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// A closed outline of straight lines through `corners`.
fn polygon(corners: &[Point], h: f64) -> MeshInput {
    let outline = corners
        .iter()
        .enumerate()
        .map(|(i, &from)| {
            (
                from,
                Segment::Line {
                    to: corners[(i + 1) % corners.len()],
                },
            )
        })
        .collect();
    MeshInput::new(outline, h)
}

fn rectangle(width: f64, height: f64, h: f64) -> MeshInput {
    polygon(
        &[p(0.0, 0.0), p(width, 0.0), p(width, height), p(0.0, height)],
        h,
    )
}

/// A circle of four cubic quarter arcs (the usual 0.5523 handles), clockwise on the screen.
fn circle(center: Point, r: f64, h: f64) -> MeshInput {
    let k = 0.552_284_749_8 * r;
    let at = |x: f64, y: f64| p(center.x + x, center.y + y);
    let quarters = [
        (at(r, 0.0), at(r, k), at(k, r), at(0.0, r)),
        (at(0.0, r), at(-k, r), at(-r, k), at(-r, 0.0)),
        (at(-r, 0.0), at(-r, -k), at(-k, -r), at(0.0, -r)),
        (at(0.0, -r), at(k, -r), at(r, -k), at(r, 0.0)),
    ];
    let outline = quarters
        .iter()
        .map(|&(from, ctrl1, ctrl2, to)| (from, Segment::Cubic { ctrl1, ctrl2, to }))
        .collect();
    MeshInput::new(outline, h)
}

fn l_shape(h: f64) -> MeshInput {
    polygon(
        &[
            p(0.0, 0.0),
            p(300.0, 0.0),
            p(300.0, 120.0),
            p(120.0, 120.0),
            p(120.0, 400.0),
            p(0.0, 400.0),
        ],
        h,
    )
}

/// The cross product (b − a) × (c − a): negative for a triangle that goes counterclockwise on
/// the screen (y down).
fn cross(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Checks that hold for every mesh; returns the outline points (the expected boundary).
fn check(input: &MeshInput, mesh: &Mesh) -> Vec<Point> {
    let h = input.edge_length;
    // The boundary: the points along each segment, ends exact, in order.
    let mut boundary = Vec::new();
    for (k, (from, segment)) in input.outline.iter().enumerate() {
        let list = mesh.segment_vertices(k);
        let samples = sample_segment(*from, segment, list.len() as u32 - 1);
        for (&vertex, &sample) in list.iter().zip(&samples) {
            assert_eq!(mesh.positions[vertex as usize], sample, "segment {k}");
        }
        assert_eq!(mesh.positions[list[0] as usize], *from, "corner {k}");
        boundary.extend_from_slice(&samples[..samples.len() - 1]);
    }
    assert_eq!(mesh.boundary_len(), boundary.len());

    // Every triangle counterclockwise on the screen, with an area.
    for &[a, b, c] in &mesh.triangles {
        let [a, b, c] = [a, b, c].map(|i| mesh.positions[i as usize]);
        assert!(cross(a, b, c) < 0.0, "{a:?} {b:?} {c:?}");
    }

    // The mesh covers the outline polygon exactly.
    let area = polygon_area(&boundary);
    assert!(
        (mesh.area() - area).abs() <= 1e-9 * area,
        "{} {area}",
        mesh.area()
    );

    // The edges used by one triangle are exactly the outline edges.
    let mut uses: HashMap<[u32; 2], u32> = HashMap::new();
    for &[a, b, c] in &mesh.triangles {
        for [x, y] in [[a, b], [b, c], [c, a]] {
            *uses.entry([x.min(y), x.max(y)]).or_default() += 1;
        }
    }
    let n = mesh.boundary_len() as u32;
    let mut outline_edges: Vec<[u32; 2]> = (0..n)
        .map(|i| [i.min((i + 1) % n), i.max((i + 1) % n)])
        .collect();
    outline_edges.sort_unstable();
    let mut open: Vec<[u32; 2]> = uses
        .iter()
        .filter(|&(_, &count)| count == 1)
        .map(|(&edge, _)| edge)
        .collect();
    open.sort_unstable();
    assert_eq!(
        open, outline_edges,
        "the boundary of the mesh is the outline"
    );
    assert!(uses.values().all(|&count| count <= 2));

    // Drawing sees each edge once.
    let mut drawn: Vec<[u32; 2]> = mesh
        .each_edge()
        .map(|[a, b]| [a.min(b), a.max(b)])
        .collect();
    drawn.sort_unstable();
    assert_eq!(drawn, mesh.edges());

    // Every vertex is in a triangle.
    let mut used = vec![false; mesh.vertex_count()];
    for &index in mesh.triangles.iter().flatten() {
        used[index as usize] = true;
    }
    assert!(used.iter().all(|&u| u), "unused vertex");

    let quality = mesh.quality();
    println!(
        "{} vertices, {} triangles: angles {:.1}°..{:.1}°, edges {:.2}..{:.2} (mean {:.2}) × h",
        mesh.vertex_count(),
        mesh.triangle_count(),
        quality.min_angle,
        quality.max_angle,
        quality.min_edge / h,
        quality.max_edge / h,
        quality.mean_edge / h,
    );
    boundary
}

fn check_quality(mesh: &Mesh, h: f64) {
    let quality = mesh.quality();
    assert!(quality.min_angle >= 20.0, "min angle {}", quality.min_angle);
    assert!(
        quality.max_edge <= 1.5 * h,
        "max edge {}",
        quality.max_edge / h
    );
}

#[test]
fn a_rectangle() {
    let input = rectangle(400.0, 600.0, 20.0);
    let mesh = mesh(&input).unwrap();
    check(&input, &mesh);
    check_quality(&mesh, 20.0);
    // 20 edges along the top, 30 down the side.
    assert_eq!(mesh.segment_vertices(0).len(), 21);
    assert_eq!(mesh.segment_vertices(1).len(), 31);
    assert_eq!(mesh.boundary_len(), 100);
    // About area / (√3/2 h²) vertices.
    let expected = 400.0 * 600.0 / (3f64.sqrt() / 2.0 * 400.0);
    let count = mesh.vertex_count() as f64;
    assert!(
        (0.85 * expected..1.25 * expected).contains(&count),
        "{count} {expected}"
    );
}

#[test]
fn a_circle_of_cubic_curves() {
    let r = 150.0;
    for h in [10.0, 20.0, 45.0] {
        let input = circle(p(500.0, 300.0), r, h);
        let mesh = mesh(&input).unwrap();
        let boundary = check(&input, &mesh);
        check_quality(&mesh, h);
        // The boundary points are on the circle (to the error of the cubic arcs, 0.03%).
        for point in &boundary {
            let d = point.distance(p(500.0, 300.0));
            assert!((d - r).abs() < 3e-4 * r, "{d}");
        }
        // The mesh area is the circle's, less the slivers between chords and arcs.
        let circle_area = std::f64::consts::PI * r * r;
        let chord_loss = boundary.len() as f64 * (h / 40.0) * h;
        assert!(mesh.area() <= circle_area * 1.001);
        assert!(mesh.area() >= circle_area - chord_loss, "{h}");
    }
}

#[test]
fn a_concave_l_shape() {
    let input = l_shape(20.0);
    let mesh = mesh(&input).unwrap();
    check(&input, &mesh);
    check_quality(&mesh, 20.0);
    // No triangle covers the notch of the L.
    for &[a, b, c] in &mesh.triangles {
        let [a, b, c] = [a, b, c].map(|i| mesh.positions[i as usize]);
        let center = p((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0);
        assert!(!(center.x > 120.0 && center.y > 120.0), "{center:?}");
    }
}

#[test]
fn a_piece_with_internal_lines() {
    let mut input = rectangle(300.0, 200.0, 20.0);
    // A straight line inside, a curved one, and one from an outline point to inside.
    input.internal_lines = vec![
        Path {
            start: p(40.0, 50.0),
            segments: vec![Segment::Line { to: p(260.0, 50.0) }],
            closed: false,
        },
        Path {
            start: p(60.0, 150.0),
            segments: vec![Segment::Cubic {
                ctrl1: p(100.0, 100.0),
                ctrl2: p(200.0, 190.0),
                to: p(240.0, 120.0),
            }],
            closed: false,
        },
        Path {
            start: p(160.0, 0.0),
            segments: vec![Segment::Line { to: p(160.0, 30.0) }],
            closed: false,
        },
    ];
    let mesh = mesh(&input).unwrap();
    check(&input, &mesh);
    check_quality(&mesh, 20.0);
    assert_eq!(mesh.constraints.len(), 3);
    let edges = mesh.edges();
    for (line, list) in mesh.constraints.iter().enumerate() {
        assert!(list.len() >= 3, "{line}: {list:?}");
        // The line's vertices are joined by mesh edges, in order.
        for pair in list.windows(2) {
            let edge = [pair[0].min(pair[1]), pair[0].max(pair[1])];
            assert!(edges.binary_search(&edge).is_ok(), "{line}: {pair:?}");
        }
    }
    // The straight line keeps its ends and stays on y = 50.
    let first = &mesh.constraints[0];
    assert_eq!(mesh.positions[first[0] as usize], p(40.0, 50.0));
    assert_eq!(
        mesh.positions[*first.last().unwrap() as usize],
        p(260.0, 50.0)
    );
    assert!(first.iter().all(|&v| mesh.positions[v as usize].y == 50.0));
    // The third line starts at the outline vertex at (160, 0).
    let third = &mesh.constraints[2];
    assert!((third[0] as usize) < mesh.boundary_len());
    assert_eq!(mesh.positions[third[0] as usize], p(160.0, 0.0));
}

#[test]
fn a_piece_meshes_with_its_internal_line_as_edges() {
    // The engine's piece and internal line (ticket 08) go through `MeshInput::from_piece`.
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddPiece {
            points: vec![p(0.0, 0.0), p(300.0, 0.0), p(300.0, 200.0), p(0.0, 200.0)],
            name: "Piece".into(),
        })
        .unwrap();
    let id = engine.pieces().next().unwrap().id();
    assert!(
        MeshInput::from_piece(engine.piece(id).unwrap())
            .internal_lines
            .is_empty()
    );
    let bend = p(150.0, 120.0);
    engine
        .apply(Command::AddInternalLine {
            piece: id,
            points: vec![p(40.0, 50.0), bend, p(260.0, 50.0)],
        })
        .unwrap();
    let input = MeshInput::from_piece(engine.piece(id).unwrap());
    assert_eq!(input.internal_lines.len(), 1);
    let mesh = mesh(&input).unwrap();
    check(&input, &mesh);
    check_quality(&mesh, 20.0);
    assert_eq!(mesh.constraints.len(), 1);
    let line = &mesh.constraints[0];
    assert!(line.len() > 10, "{line:?}");
    assert_eq!(mesh.positions[line[0] as usize], p(40.0, 50.0));
    assert_eq!(
        mesh.positions[*line.last().unwrap() as usize],
        p(260.0, 50.0)
    );
    assert!(line.iter().any(|&v| mesh.positions[v as usize] == bend));
    // The line's vertices are joined by mesh edges, in order.
    let edges = mesh.edges();
    for pair in line.windows(2) {
        let edge = [pair[0].min(pair[1]), pair[0].max(pair[1])];
        assert!(edges.binary_search(&edge).is_ok(), "{pair:?}");
    }
}

#[test]
fn forced_counts_are_kept() {
    let mut input = rectangle(400.0, 300.0, 20.0);
    input.segment_edges = vec![Some(7), None, Some(33), Some(1)];
    let mesh = mesh(&input).unwrap();
    check(&input, &mesh);
    let counts: Vec<usize> = (0..4).map(|k| mesh.segment_vertices(k).len() - 1).collect();
    assert_eq!(counts, [7, 15, 33, 1]);
    // Two sides of a seam with the same count have matching points (same arc-length steps).
    let mut curved = circle(p(0.0, 0.0), 100.0, 20.0);
    curved.segment_edges = vec![Some(9); 4];
    let mesh = toile_mesher::mesh(&curved).unwrap();
    check(&curved, &mesh);
    assert!((0..4).all(|k| mesh.segment_vertices(k).len() == 10));
}

#[test]
fn the_same_input_gives_the_same_mesh_and_a_small_edit_changes_it_locally() {
    let input = l_shape(15.0);
    let first = mesh(&input).unwrap();
    assert_eq!(mesh(&input).unwrap(), first);
    let mut moved = l_shape(15.0);
    // Move the far corner of the long arm.
    let corner = p(0.0, 430.0);
    moved.outline[4].1 = Segment::Line { to: corner };
    moved.outline[5].0 = corner;
    let second = mesh(&moved).unwrap();
    check(&moved, &second);
    let before: std::collections::HashSet<(u64, u64)> = first
        .positions
        .iter()
        .map(|q| (q.x.to_bits(), q.y.to_bits()))
        .collect();
    let kept = second
        .positions
        .iter()
        .filter(|q| before.contains(&(q.x.to_bits(), q.y.to_bits())))
        .count();
    println!("kept {kept} of {} vertices", second.vertex_count());
    assert!(kept as f64 > 0.6 * second.vertex_count() as f64);
}

#[test]
fn bad_outlines_give_errors() {
    let h = 20.0;
    // A bow tie: the outline crosses itself.
    let bow_tie = polygon(
        &[p(0.0, 0.0), p(200.0, 120.0), p(200.0, 0.0), p(0.0, 100.0)],
        h,
    );
    assert_eq!(mesh(&bow_tie), Err(MeshError::OutlineCrosses));
    // An outline that touches itself at a point.
    let touching = polygon(
        &[
            p(0.0, 0.0),
            p(100.0, 0.0),
            p(100.0, 100.0),
            p(50.0, 0.0),
            p(0.0, 100.0),
        ],
        h,
    );
    assert_eq!(mesh(&touching), Err(MeshError::OutlineCrosses));
    // A loop of a curve over its own start.
    let mut looped = rectangle(200.0, 100.0, h);
    looped.outline[0].1 = Segment::Cubic {
        ctrl1: p(400.0, 300.0),
        ctrl2: p(-200.0, 300.0),
        to: p(200.0, 0.0),
    };
    assert_eq!(mesh(&looped), Err(MeshError::OutlineCrosses));
    // Flat outlines and too few points.
    let flat = polygon(&[p(0.0, 0.0), p(100.0, 100.0), p(50.0, 50.0)], h);
    assert_eq!(mesh(&flat), Err(MeshError::NoArea));
    let two = polygon(&[p(0.0, 0.0), p(100.0, 0.0)], h);
    assert!(mesh(&two).is_err());
    assert_eq!(mesh(&polygon(&[p(0.0, 0.0)], h)), Err(MeshError::NoArea));
    assert_eq!(mesh(&MeshInput::new(Vec::new(), h)), Err(MeshError::NoArea));
    // A repeated point.
    let repeated = polygon(
        &[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 0.0), p(0.0, 100.0)],
        h,
    );
    assert_eq!(mesh(&repeated), Err(MeshError::OutlineCrosses));
    // Values that are not numbers, and bad edge lengths.
    let nan = polygon(&[p(0.0, 0.0), p(f64::NAN, 0.0), p(0.0, 100.0)], h);
    assert!(matches!(mesh(&nan), Err(MeshError::Input(_))));
    for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            mesh(&rectangle(100.0, 100.0, bad)),
            Err(MeshError::EdgeLengthNotValid)
        );
    }
    // Too many vertices.
    assert_eq!(
        mesh(&rectangle(10_000.0, 10_000.0, 5.0)),
        Err(MeshError::TooLarge)
    );
    let mut long = rectangle(100.0, 100.0, 20.0);
    long.segment_edges = vec![Some(u32::MAX); 4];
    assert_eq!(mesh(&long), Err(MeshError::TooLarge));
}

#[test]
fn internal_lines_that_cross_are_split_where_they_cross() {
    let line = |a: Point, b: Point| Path {
        start: a,
        segments: vec![Segment::Line { to: b }],
        closed: false,
    };
    // Two diagonals; a line that goes a little past another one; a line that ends on another.
    for lines in [
        [
            (p(30.0, 30.0), p(170.0, 70.0)),
            (p(30.0, 70.0), p(170.0, 30.0)),
        ],
        [
            (p(40.0, 50.0), p(160.0, 50.0)),
            (p(100.0, 0.0), p(100.0, 51.0)),
        ],
        [
            (p(40.0, 50.0), p(160.0, 50.0)),
            (p(100.0, 0.0), p(100.0, 50.0)),
        ],
    ] {
        let mut input = rectangle(200.0, 100.0, 20.0);
        input.internal_lines = lines.iter().map(|&(a, b)| line(a, b)).collect();
        let result = mesh(&input).unwrap();
        check(&input, &result);
        // The two lines have the point where they meet in common.
        let [first, second] = &result.constraints[..] else {
            panic!("two lines");
        };
        assert!(first.iter().any(|v| second.contains(v)), "{lines:?}");
    }
}

#[test]
fn bad_internal_lines_give_errors() {
    let mut outside = rectangle(200.0, 100.0, 20.0);
    outside.internal_lines.push(Path {
        start: p(50.0, 50.0),
        segments: vec![Segment::Line { to: p(300.0, 50.0) }],
        closed: false,
    });
    assert_eq!(mesh(&outside), Err(MeshError::InternalLineCrosses));
    // In a concave piece, a line across the notch leaves the piece.
    let mut notch = l_shape(20.0);
    notch.internal_lines.push(Path {
        start: p(60.0, 300.0),
        segments: vec![Segment::Line { to: p(250.0, 60.0) }],
        closed: false,
    });
    assert_eq!(mesh(&notch), Err(MeshError::InternalLineCrosses));
}

#[test]
fn many_shapes_never_panic() {
    // Random polygons (most cross themselves) and random curves: a mesh or an error, no panic.
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let (mut ok, mut failed) = (0, 0);
    for round in 0..300 {
        let corners = 3 + round % 9;
        let points: Vec<Point> = if round % 3 == 0 {
            // Any points: most of these outlines cross themselves.
            (0..corners)
                .map(|_| p(random() * 300.0, random() * 300.0))
                .collect()
        } else {
            // A star around (150, 150): a simple polygon.
            let mut turns: Vec<f64> = (0..corners).map(|_| random()).collect();
            turns.sort_by(f64::total_cmp);
            turns
                .iter()
                .map(|&turn| {
                    let (angle, r) = (turn * std::f64::consts::TAU, 20.0 + random() * 130.0);
                    p(150.0 + r * angle.cos(), 150.0 + r * angle.sin())
                })
                .collect()
        };
        let mut input = polygon(&points, 5.0 + random() * 40.0);
        if round % 2 == 0 {
            // Curves with handles near their line.
            for (from, segment) in &mut input.outline {
                let to = segment.end();
                let near = |t: f64, random: &mut dyn FnMut() -> f64| {
                    let q = from.lerp(to, t);
                    p(q.x + (random() - 0.5) * 60.0, q.y + (random() - 0.5) * 60.0)
                };
                let (ctrl1, ctrl2) = (near(1.0 / 3.0, &mut random), near(2.0 / 3.0, &mut random));
                *segment = Segment::Cubic { ctrl1, ctrl2, to };
            }
        }
        match mesh(&input) {
            Ok(result) => {
                check(&input, &result);
                ok += 1;
            }
            Err(_) => failed += 1,
        }
    }
    println!("{ok} meshed, {failed} errors");
    assert!(ok > 120, "{ok}");
}

#[test]
fn a_large_piece_at_10_mm() {
    // 1 m × 1.5 m, with curved sides, at 10 mm.
    let mut input = rectangle(1000.0, 1500.0, 10.0);
    input.outline[1].1 = Segment::Cubic {
        ctrl1: p(1100.0, 500.0),
        ctrl2: p(900.0, 1000.0),
        to: p(1000.0, 1500.0),
    };
    let start = Instant::now();
    let mesh = mesh(&input).unwrap();
    let time = start.elapsed();
    println!(
        "1 m × 1.5 m at 10 mm: {} vertices, {} triangles in {:.0} ms",
        mesh.vertex_count(),
        mesh.triangle_count(),
        time.as_secs_f64() * 1000.0
    );
    check(&input, &mesh);
    check_quality(&mesh, 10.0);
    assert!(mesh.vertex_count() > 15_000);
}
