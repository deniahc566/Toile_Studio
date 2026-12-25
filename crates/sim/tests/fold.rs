//! v2 ticket 23: a line that folds. A strip 60 mm wide with a crease across it, 150 mm of base and
//! 60 mm of flap: hanging from its top edge (the flap turned up, as a turned hem), lying on a
//! floor, and pulled open and released; at 45, 90, 150 and 180 degrees, toward each side, in
//! three fabrics. It starts folded by geometry. At rest: the angle between the base and the flap,
//! the gap between the layers of a flat fold, and no motion.
//! `cargo test --release -p toile-sim --test fold -- --ignored --nocapture numbers` prints the
//! table.

use std::sync::Arc;

use glam::{DVec2, DVec3, Vec3};
use toile_mesher::Mesh;
use toile_sim::fold::{self, Crease, FoldLine, FoldedShape, Folds};
use toile_sim::lab::{grain, piece, strip, vertices};
use toile_sim::{Body, ClothSetup, CpuSolver, CreaseNormals, Drag, Fabric, SimParams, is_calm};

const BASE: f64 = 150.0;
/// The flap, mm: a turned hem of 3 cm. (`FOLD_FLAP` sets another for `numbers`.)
const FLAP: f64 = 30.0;
const WIDTH: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Lay {
    /// Held at the top edge of the base; the base hangs.
    Hanging,
    /// On a floor, the fold's layers up.
    Lying,
}

struct Strip {
    mesh: Mesh,
    setup: ClothSetup,
    lay: Lay,
}

#[derive(Debug, Clone, Copy)]
struct Options {
    degrees: f64,
    fabric: &'static str,
    h: f64,
    lay: Lay,
    strength: f32,
    contacts: bool,
    /// The cloth starts flat and the crease folds it; else it starts folded by geometry.
    from_flat: bool,
    flap: f64,
}

impl Options {
    fn new(degrees: f64, fabric: &'static str) -> Self {
        Self {
            degrees,
            fabric,
            h: 10.0,
            lay: Lay::Hanging,
            strength: fold::STRENGTH,
            contacts: true,
            from_flat: false,
            flap: FLAP,
        }
    }
}

/// The mesh vertices and triangles as `folded_shape` reads them.
fn shape_of(mesh: &Mesh, degrees: f64) -> FoldedShape {
    let points: Vec<DVec2> = mesh
        .positions
        .iter()
        .map(|p| DVec2::new(p.x, p.y))
        .collect();
    let line = FoldLine {
        a: DVec2::new(BASE, 0.0),
        b: DVec2::new(BASE, WIDTH),
        angle: degrees.to_radians(),
    };
    fold::folded_shape(
        &points,
        &mesh.triangles,
        &[line],
        DVec2::new(0.0, 0.0),
        fold::TURNED_GAP,
        0.0,
    )
}

fn build(o: Options) -> Strip {
    let mesh = strip(DVec2::X, 0.0, BASE + o.flap, WIDTH, &[BASE], o.h);
    let shape = shape_of(&mesh, if o.from_flat { 0.0 } else { o.degrees });
    // The contacts are those of the folded shape, also from a flat start.
    let contacts = shape_of(&mesh, o.degrees).contacts;
    // Local (x along the strip, y across, z toward the right side) to the world.
    let down = o.degrees < 0.0;
    let world = |p: DVec3| {
        let p = p * 1.0e-3;
        match o.lay {
            Lay::Hanging => DVec3::new(p.y, 1.0 - p.x, p.z),
            // Right side up for a fold toward it, right side down for one away from it, so
            // that the flap goes up.
            Lay::Lying if !down => DVec3::new(p.x, 0.001 + p.z, -p.y),
            Lay::Lying => DVec3::new(p.x, 0.001 - p.z, p.y),
        }
        .as_vec3()
    };
    let positions: Vec<Vec3> = shape.positions.iter().map(|&p| world(p)).collect();
    let pins = match o.lay {
        Lay::Hanging => vertices(&mesh, |p| p.x <= 1.0e-9),
        Lay::Lying => Vec::new(),
    };
    let fabric = Fabric::preset(o.fabric).unwrap();
    let mut cloth = piece(&mesh, fabric, grain(90.0), positions, pins);
    // Supported cloth, as the sewn pieces of a garment (`unpin_sewn`): a piece that starts each
    // step in free fall trembles on the floor (see `cpu.rs`).
    cloth.gravity_start = Some(0.0);
    let folds = Folds {
        creases: vec![Crease {
            piece: 0,
            line: mesh.constraints[0].clone(),
            angle: o.degrees.to_radians() as f32,
            strength: o.strength,
        }],
        contacts: if o.contacts {
            contacts.into_iter().map(|c| (0, c)).collect()
        } else {
            Vec::new()
        },
        lifts: Vec::new(),
    };
    let mut setup = ClothSetup::folded(&[cloth], &[], &folds);
    if o.lay == Lay::Lying {
        let floor = Body::from_distance(
            |p| p.y + 1.0,
            DVec3::new(-0.1, -0.05, -0.15),
            DVec3::new(0.3, 0.2, 0.15),
            0.01,
            0.0,
        );
        setup = setup.with_body(Arc::new(floor));
    }
    Strip {
        mesh,
        setup,
        lay: o.lay,
    }
}

/// What a strip at rest measures.
#[derive(Debug, Clone, Copy)]
struct Rest {
    /// The frame at which it came to rest, at most 2400.
    frame: Option<u64>,
    /// The angle between the base and the flap (their mean normals, away from the crease),
    /// degrees, with the sign of the side.
    angle: f64,
    /// The mean fold angle of the crease's hinges, degrees.
    crease: f64,
    /// The least and the mean distance of the flap over the base, mm, toward the side of the
    /// fold (negative: through it).
    gap: [f64; 2],
    /// The farthest a vertex moves in 3 s more, mm.
    drift: f64,
    /// The fastest a vertex is in the last half second of them, mm/s.
    speed: f64,
}

fn run(solver: &mut CpuSolver) -> Option<u64> {
    let mut calm = 0;
    for frame in 1..=2400 {
        solver.frame();
        calm = if is_calm(solver.rms_speed(), solver.max_speed()) {
            calm + 1
        } else {
            0
        };
        if calm >= 90 {
            return Some(frame);
        }
    }
    None
}

fn measure(strip: &Strip, solver: &mut CpuSolver, degrees: f64, frame: Option<u64>) -> Rest {
    let slots = &solver.setup().pieces[0].slots;
    let at = |v: u32| solver.x[slots[v as usize] as usize];
    let x_of = |v: u32| strip.mesh.positions[v as usize].x;
    // The mean normal (area weighted, toward the right side) and centre of a part.
    let part = |keep: &dyn Fn(f64) -> bool| {
        let (mut normal, mut centre, mut n) = (Vec3::ZERO, Vec3::ZERO, 0.0);
        for t in &strip.mesh.triangles {
            let x = t.map(x_of);
            if keep((x[0] + x[1] + x[2]) / 3.0) {
                let p = t.map(at);
                normal += (p[1] - p[0]).cross(p[2] - p[0]);
                centre += (p[0] + p[1] + p[2]) / 3.0;
                n += 1.0;
            }
        }
        (normal.normalize(), centre / n)
    };
    let near = 1.5 * f64::from(10.0f32);
    let (base, _) = part(&|x| x < BASE - near && x > BASE - 60.0);
    let (flap, flap_centre) = part(&|x| x > BASE + near);
    let line: Vec<Vec3> = strip.mesh.constraints[0].iter().map(|&v| at(v)).collect();
    let middle = line.iter().sum::<Vec3>() / line.len() as f32;
    let angle = (base.dot(flap).clamp(-1.0, 1.0) as f64).acos().to_degrees();
    let side = if base.dot(flap_centre - middle) < 0.0 {
        -1.0
    } else {
        1.0
    };
    let creases: Vec<f64> = solver
        .setup()
        .hinges
        .iter()
        .filter(|h| fold::is_crease(h))
        .map(|h| f64::from(fold::fold_angle(h.v.map(|v| solver.x[v as usize]))).to_degrees())
        .collect();
    // Near 180 degrees the sign of each hinge's angle wraps: the mean of the sizes.
    let crease = creases.iter().map(|a| a.abs()).sum::<f64>() / creases.len() as f64
        * creases.iter().map(|a| a.signum()).sum::<f64>().signum();
    // The flap over the base: each flap vertex's distance from the base triangle under it.
    let mut distances = Vec::new();
    if degrees.abs() > 170.0 {
        for v in vertices(&strip.mesh, |p| p.x > BASE + 8.0) {
            let p = at(v);
            let mut best: Option<(f32, f32)> = None;
            for t in &strip.mesh.triangles {
                if t.iter().any(|&i| x_of(i) > BASE + 1.0e-6) {
                    continue;
                }
                let [a, b, c] = t.map(at);
                let n = (b - a).cross(c - a).normalize();
                let d = n.dot(p - a);
                let q = p - n * d;
                let area = (b - a).cross(c - a).dot(n);
                let wb = (q - a).cross(c - a).dot(n) / area;
                let wc = (b - a).cross(q - a).dot(n) / area;
                let inside = wb >= -1.0e-4 && wc >= -1.0e-4 && wb + wc <= 1.0 + 1.0e-4;
                if inside && best.is_none_or(|b| d.abs() < b.0) {
                    best = Some((d.abs(), d));
                }
            }
            if let Some((_, d)) = best {
                distances.push(f64::from(d) * degrees.signum() * 1e3);
            }
        }
    }
    let gap = if distances.is_empty() {
        [f64::NAN; 2]
    } else {
        [
            distances.iter().copied().fold(f64::MAX, f64::min),
            distances.iter().sum::<f64>() / distances.len() as f64,
        ]
    };
    // A light strip that hangs swings a long time: 10 s more, then what is left of the motion.
    for _ in 0..600 {
        solver.frame();
    }
    let before = solver.x.clone();
    let mut speed = 0.0f32;
    for n in 0..180 {
        solver.frame();
        if n >= 150 {
            speed = speed.max(solver.max_speed());
        }
    }
    let drift = before
        .iter()
        .zip(&solver.x)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f32::max);
    Rest {
        frame,
        angle: angle * side,
        crease,
        gap,
        drift: f64::from(drift) * 1e3,
        speed: f64::from(speed) * 1e3,
    }
}

fn rest(o: Options) -> Rest {
    let strip = build(o);
    let mut solver = CpuSolver::new(strip.setup.clone(), SimParams::INTERACTIVE);
    let frame = run(&mut solver);
    measure(&strip, &mut solver, o.degrees, frame)
}

/// Rest, then the end of the flap held 3 cm toward the flat shape for a second, then released.
fn pulled(o: Options) -> (Rest, f64) {
    let strip = build(o);
    let mut solver = CpuSolver::new(strip.setup.clone(), SimParams::INTERACTIVE);
    run(&mut solver);
    let tip = vertices(&strip.mesh, |p| p.x >= BASE + o.flap - 1.0e-9);
    let slot = solver.setup().pieces[0].slots[tip[tip.len() / 2] as usize];
    let from = solver.x[slot as usize];
    // Away from the base, to the fold's side.
    let out = match strip.lay {
        Lay::Hanging => Vec3::Z * o.degrees.signum() as f32,
        Lay::Lying => Vec3::Y,
    };
    let mut farthest = 0.0f32;
    for frame in 1..=60 {
        let target = from + out * (0.05 * (frame as f32 / 30.0).min(1.0));
        solver.set_drag(Some(Drag::vertex(slot, target, Drag::STIFFNESS)));
        solver.frame();
        farthest = farthest.max(solver.x[slot as usize].distance(from));
    }
    solver.set_drag(None);
    let frame = run(&mut solver);
    (
        measure(&strip, &mut solver, o.degrees, frame),
        f64::from(farthest) * 1e3,
    )
}

fn line(name: &str, r: Rest) -> String {
    format!(
        "{name:48} rest {:>5}, angle {:7.1}, crease {:7.1}, gap {:5.2} / {:5.2} mm, 3 s more {:.2} mm, {:.1} mm/s",
        r.frame.map_or("never".into(), |f| f.to_string()),
        r.angle,
        r.crease,
        r.gap[0],
        r.gap[1],
        r.drift,
        r.speed
    )
}

/// The angle at the line within 10 degrees of the fold angle (a flat fold: the layers within 10 mm and not
/// through each other), and at rest.
fn holds(o: Options) {
    let r = rest(o);
    let name = format!("{:?} {} {}", o.lay, o.fabric, o.degrees);
    println!("{}", line(&name, r));
    assert!(r.frame.is_some(), "{name}: not at rest");
    // No jitter: what is left is the slow swing of a strip that hangs.
    assert!(r.drift < 2.0, "{name}: moves {} mm at rest", r.drift);
    if o.degrees.abs() > 170.0 {
        assert!(r.gap[0] > 0.0, "{name}: through itself {:?}", r.gap);
        assert!(r.gap[1] < 8.0, "{name}: open {:?}", r.gap);
    } else {
        // At the line itself. The flap beyond it also bends under its own weight (`angle`).
        assert!(
            (r.crease - o.degrees).abs() < 10.0,
            "{name}: rests at {} degrees",
            r.crease
        );
    }
}

const FABRICS: [&str; 3] = ["cotton-poplin", "denim", "silk-satin"];

fn all(lay: Lay, fabric: &'static str) {
    for degrees in [45.0, 90.0, 150.0, 180.0] {
        for sign in [1.0, -1.0] {
            holds(Options {
                lay,
                ..Options::new(sign * degrees, fabric)
            });
        }
    }
}

#[test]
fn a_crease_holds_a_hanging_strip_of_poplin() {
    all(Lay::Hanging, "cotton-poplin");
}

#[test]
fn a_crease_holds_a_hanging_strip_of_denim() {
    all(Lay::Hanging, "denim");
}

#[test]
fn a_crease_holds_a_hanging_strip_of_silk_satin() {
    all(Lay::Hanging, "silk-satin");
}

#[test]
fn a_crease_holds_a_lying_strip_of_poplin() {
    all(Lay::Lying, "cotton-poplin");
}

#[test]
fn a_crease_holds_a_lying_strip_of_denim() {
    all(Lay::Lying, "denim");
}

#[test]
fn a_crease_holds_a_lying_strip_of_silk_satin() {
    all(Lay::Lying, "silk-satin");
}

/// A line that cannot start folded by geometry (a curved one, or one that ends inside its piece)
/// starts flat and the crease folds it.
#[test]
fn a_flat_strip_folds_by_force() {
    for fabric in ["cotton-poplin", "denim"] {
        for degrees in [45.0, 90.0, 150.0] {
            holds(Options {
                from_flat: true,
                ..Options::new(degrees, fabric)
            });
        }
    }
}

#[test]
#[ignore]
fn numbers() {
    let var = |name: &str| std::env::var(name).ok();
    let strength = var("FOLD_STRENGTH").map_or(fold::STRENGTH, |v| v.parse().unwrap());
    let h: f64 = var("FOLD_H").map_or(10.0, |v| v.parse().unwrap());
    let contacts = var("FOLD_CONTACTS").is_none_or(|v| v != "0");
    let flap: f64 = var("FOLD_FLAP").map_or(FLAP, |v| v.parse().unwrap());
    for fabric in FABRICS {
        for lay in [Lay::Hanging, Lay::Lying] {
            for degrees in [45.0, 90.0, 150.0, 180.0, -45.0, -90.0, -150.0, -180.0] {
                let o = Options {
                    lay,
                    h,
                    strength,
                    contacts,
                    flap,
                    ..Options::new(degrees, fabric)
                };
                println!("{}", line(&format!("{lay:?} {fabric} {degrees}"), rest(o)));
            }
            for degrees in [90.0, 180.0] {
                let o = Options {
                    lay,
                    h,
                    strength,
                    contacts,
                    flap,
                    ..Options::new(degrees, fabric)
                };
                let (r, far) = pulled(o);
                let name = format!("{lay:?} {fabric} {degrees} pulled {far:.0} mm");
                println!("{}", line(&name, r));
                let o = Options {
                    from_flat: true,
                    ..o
                };
                println!(
                    "{}",
                    line(&format!("{lay:?} {fabric} {degrees} from flat"), rest(o))
                );
            }
        }
    }
}

/// A drawing's two normals at a fold line: each triangle's corner on the line takes the normal of
/// its own side, so the two sides of the fold are lit apart.
#[test]
fn each_side_of_a_fold_has_its_normal() {
    for degrees in [90.0, -90.0, 180.0, -180.0] {
        let strip = build(Options::new(degrees, "cotton-poplin"));
        let setup = &strip.setup;
        let creases = CreaseNormals::new(setup);
        let sides: Vec<_> = creases.at(setup, &setup.positions).collect();
        assert!(sides.len() > 3, "{} vertices on the fold line", sides.len());
        for triangle in &setup.triangles {
            let [a, b, c] = [0, 1, 2].map(|k| setup.positions[triangle.v[k] as usize]);
            let face = (b - a).cross(c - a).normalize();
            for k in 0..3 {
                if let Some((_, two)) = sides.iter().find(|(slot, _)| *slot == triangle.v[k]) {
                    let own = two[(triangle.v[3] >> k & 1) as usize];
                    // (At 180° the start shape's layers lie 4 mm apart, so the faces at the
                    // line are a little aslant.)
                    assert!(face.dot(own) > 0.9, "{degrees}: {face} against {own}");
                }
            }
        }
    }
}
