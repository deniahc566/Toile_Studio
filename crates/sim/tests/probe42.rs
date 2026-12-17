//! Probe (ticket 42, not committed): the strip release, the drape dropped flat, the 5 mm lift.

use std::f64::consts::PI;

use glam::{DVec2, Vec3};
use toile_engine::geometry::{Path, Point, Segment};
use toile_mesher::{MeshInput, mesh};
use toile_sim::energy::{hinge_energy, hinge_sum, membrane_energy};
use toile_sim::lab::{grain, piece, vertices};
use toile_sim::{ClothSetup, CpuSolver, Fabric, SimParams, is_calm};

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn energies(s: &CpuSolver) -> (f64, f64, f64, f64) {
    let x = &s.x;
    let setup = s.setup();
    let membrane: f64 = setup
        .triangles
        .iter()
        .map(|t| membrane_energy(t, [0, 1, 2].map(|c| x[t.v[c] as usize])) as f64)
        .sum();
    let bending: f64 = setup
        .hinges
        .iter()
        .map(|h| hinge_energy(h, h.v.map(|v| x[v as usize])) as f64)
        .sum();
    let g = s.params().gravity;
    let gravity: f64 = x
        .iter()
        .zip(&setup.masses)
        .map(|(x, m)| (-m * g.dot(*x)) as f64)
        .sum();
    let kinetic: f64 =
        s.v.iter()
            .zip(&setup.masses)
            .map(|(v, m)| 0.5 * (*m as f64) * v.length_squared() as f64)
            .sum();
    (kinetic, membrane, bending, gravity)
}

fn area_ratios(s: &CpuSolver) -> (f32, f32) {
    let setup = s.setup();
    let mut lo = f32::MAX;
    let mut hi = 0.0f32;
    for t in &setup.triangles {
        let a = |x: &[Vec3]| {
            (x[t.v[1] as usize] - x[t.v[0] as usize])
                .cross(x[t.v[2] as usize] - x[t.v[0] as usize])
                .length()
        };
        let [pa, pb, pc] = [0, 1, 2].map(|c| setup.pattern[t.v[c] as usize]);
        let rest =
            ((pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1])).abs() * 1.0e-6;
        let r = a(&s.x) / rest;
        lo = lo.min(r);
        hi = hi.max(r);
    }
    (lo, hi)
}

fn max_q(s: &CpuSolver) -> f32 {
    let x = &s.x;
    s.setup()
        .hinges
        .iter()
        .map(|h| {
            let v = hinge_sum(h, h.v.map(|v| x[v as usize]));
            v.dot(v) * h.w[3]
        })
        .fold(0.0, f32::max)
}

/// The strip release of ticket 38: a 60 × 60 mm strip of KEY clamped on one side (20 mm of
/// pinned strip), released flat. Gain = max over 3 s of (total − total at the start).
fn strip_release(key: &str, h: f64, params: SimParams, frames: usize, verbose: bool) -> (f64, f64) {
    let fabric = Fabric::preset(key).unwrap();
    let mesh = toile_sim::lab::strip(DVec2::new(1.0, 0.0), -20.0, 60.0, 60.0, &[0.0], h);
    let positions = mesh
        .positions
        .iter()
        .map(|p| Vec3::new((p.x * 1e-3) as f32, 0.0, (p.y * 1e-3) as f32))
        .collect();
    let pins = vertices(&mesh, |p| p.x <= 1e-9);
    let setup = ClothSetup::build(&[piece(&mesh, fabric, grain(0.0), positions, pins)]);
    let mut solver = CpuSolver::new(setup, params);
    let (k, m, b, g) = energies(&solver);
    let start = k + m + b + g;
    let mut gain = f64::MIN;
    let mut gravity_work = 0.0f64;
    let mut min_area = f32::MAX;
    for frame in 0..=frames {
        let (k, m, b, g0) = energies(&solver);
        let total = k + m + b + g0;
        if total - start > gain {
            gain = total - start;
        }
        gravity_work = gravity_work.max(g - g0);
        min_area = min_area.min(area_ratios(&solver).0);
        if verbose && frame % 6 == 0 {
            println!(
                "  t {:.2} total {:+.3e} (KE {:.2e} memb {:.2e} bend {:.2e} grav {:+.3e}) q {:.3} area {:.2}",
                frame as f64 / 60.0,
                total - start,
                k,
                m,
                b,
                g0 - g,
                max_q(&solver),
                area_ratios(&solver).0
            );
        }
        if frame < frames {
            solver.frame();
        }
    }
    println!(
        "STRIP {key} h {h} {}x{}: gain {:+.3} mJ, gravity gives {:.3} mJ, min area {:.2}, finite {}",
        params.substeps,
        params.iterations,
        gain * 1e3,
        gravity_work * 1e3,
        min_area,
        solver.x.iter().all(|x| x.is_finite())
    );
    (gain, gravity_work)
}

#[test]
#[ignore]
fn strip() {
    let key: String = env("KEY", "denim".to_string());
    let frames: usize = env("FRAMES", 180);
    let verbose = env("VERBOSE", 0u32) == 1;
    let params = SimParams {
        substeps: env("SUBSTEPS", 6),
        iterations: env("ITERATIONS", 6),
        ..SimParams::INTERACTIVE
    };
    let edges: Vec<f64> = std::env::var("EDGES")
        .unwrap_or("5,7,10,14,20".into())
        .split(',')
        .map(|v| v.parse().unwrap())
        .collect();
    std::thread::scope(|scope| {
        let threads: Vec<_> = edges
            .iter()
            .map(|&h| {
                let key = key.clone();
                scope.spawn(move || strip_release(&key, h, params, frames, verbose))
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
    });
}

const SAMPLE_RADIUS: f64 = 150.0;
const DISC_RADIUS: f64 = 90.0;

fn circle(r: f64) -> Vec<(Point, Segment)> {
    let k = 4.0 / 3.0 * (PI / 8.0).tan();
    let points = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    (0..4)
        .map(|i| {
            let (x0, y0) = points[i];
            let (x1, y1) = points[(i + 1) % 4];
            (
                Point::new(r * x0, r * y0),
                Segment::Cubic {
                    ctrl1: Point::new(r * (x0 - k * y0), r * (y0 + k * x0)),
                    ctrl2: Point::new(r * (x1 + k * y1), r * (y1 - k * x1)),
                    to: Point::new(r * x1, r * y1),
                },
            )
        })
        .collect()
}

fn projected_area(x: &[Vec3], triangles: &[[u32; 3]], cell: f32, half: f32) -> f64 {
    let n = (2.0 * half / cell).ceil() as usize;
    let mut covered = vec![false; n * n];
    let index = |v: f32| ((v + half) / cell).max(0.0) as usize;
    for t in triangles {
        let p = t.map(|i| (x[i as usize].x, x[i as usize].z));
        let (min_x, max_x) = (
            p[0].0.min(p[1].0).min(p[2].0),
            p[0].0.max(p[1].0).max(p[2].0),
        );
        let (min_z, max_z) = (
            p[0].1.min(p[1].1).min(p[2].1),
            p[0].1.max(p[1].1).max(p[2].1),
        );
        for i in index(min_x)..(index(max_x) + 1).min(n) {
            for j in index(min_z)..(index(max_z) + 1).min(n) {
                let (cx, cz) = (
                    (i as f32 + 0.5) * cell - half,
                    (j as f32 + 0.5) * cell - half,
                );
                let side = |a: (f32, f32), b: (f32, f32)| {
                    (b.0 - a.0) * (cz - a.1) - (cx - a.0) * (b.1 - a.1)
                };
                let s = [side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0])];
                if s.iter().all(|&v| v >= 0.0) || s.iter().all(|&v| v <= 0.0) {
                    covered[i * n + j] = true;
                }
            }
        }
    }
    covered.iter().filter(|&&c| c).count() as f64 * (cell * cell) as f64
}

fn lift(seed: u64, vertex: usize) -> f32 {
    if seed == 0 {
        return 0.0;
    }
    let mut h = (vertex as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ seed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 31;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 29;
    let unit = (h >> 11) as f64 / (1u64 << 53) as f64;
    ((unit - 0.5) * 2.0e-4) as f32
}

/// The drape dropped flat at full gravity: DC, seconds, worst rms after 2 s, min area, max gain.
fn drape_flat(key: &str, h: f64, seed: u64, max_seconds: f64) -> String {
    let fabric = Fabric::preset(key).unwrap();
    let mut input = MeshInput::new(circle(SAMPLE_RADIUS), h);
    let edge = circle(DISC_RADIUS);
    input.internal_lines = vec![Path {
        start: edge[0].0,
        segments: edge.iter().map(|&(_, s)| s).collect(),
        closed: true,
    }];
    let mesh = mesh(&input).unwrap();
    let positions = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| Vec3::new((p.x * 1.0e-3) as f32, lift(seed, i), (p.y * 1.0e-3) as f32))
        .collect();
    let pins = vertices(&mesh, |p| p.length() <= DISC_RADIUS + 0.05);
    let setup = ClothSetup::build(&[piece(&mesh, fabric, grain(0.0), positions, pins)]);
    let slots = setup.pieces[0].slots.clone();
    let triangles: Vec<[u32; 3]> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|v| slots[v as usize]))
        .collect();
    let mut solver = CpuSolver::new(setup, SimParams::INTERACTIVE);
    let disc = PI * (DISC_RADIUS * 1.0e-3).powi(2);
    let sample = PI * (SAMPLE_RADIUS * 1.0e-3).powi(2);
    let half = (SAMPLE_RADIUS * 1.0e-3) as f32 + 0.01;
    let dc = |x: &[Vec3]| (projected_area(x, &triangles, 0.001, half) - disc) / (sample - disc);
    let (k, m, b, g) = energies(&solver);
    let start = k + m + b + g;
    let mut gain = f64::MIN;
    let mut last = dc(&solver.x);
    let mut seconds = 0.0;
    let mut worst = 0.0f32;
    let mut min_area = f32::MAX;
    let mut at_rest = false;
    while seconds < max_seconds {
        let mut peak = (0.0f32, 0.0f32);
        for _ in 0..30 {
            solver.frame();
            peak = (
                peak.0.max(solver.rms_speed()),
                peak.1.max(solver.max_speed()),
            );
            let (k, m, b, g) = energies(&solver);
            gain = gain.max(k + m + b + g - start);
            min_area = min_area.min(area_ratios(&solver).0);
        }
        seconds += 0.5;
        if seconds > 2.0 {
            worst = worst.max(peak.0);
        }
        let now = dc(&solver.x);
        let still = (now - last).abs() < 0.002;
        last = now;
        if still && is_calm(peak.0, peak.1) {
            at_rest = true;
            break;
        }
    }
    format!(
        "DRAPE {key} h {h} seed {seed}: DC {:.1} % after {seconds} s (rest {at_rest}), worst rms after 2 s {worst:.3}, min area {min_area:.2}, final min area {:.2}, max q {:.3}, gain {:+.2} mJ",
        last * 100.0,
        area_ratios(&solver).0,
        max_q(&solver),
        gain * 1e3
    )
}

#[test]
#[ignore]
fn drape() {
    let keys: Vec<String> = std::env::var("KEYS")
        .unwrap_or("silk-satin,cotton-poplin,cotton-jersey,wool-suiting,denim".into())
        .split(',')
        .map(String::from)
        .collect();
    let h: f64 = env("H", 10.0);
    let seeds: u64 = env("SEEDS", 1);
    let seconds: f64 = env("SECONDS", 40.0);
    let mut jobs = Vec::new();
    for key in &keys {
        for seed in 0..seeds {
            jobs.push((key.clone(), seed));
        }
    }
    let threads: usize = env("THREADS", 4);
    let results = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some((key, seed)) = jobs.get(i) else {
                        break;
                    };
                    let line = drape_flat(key, h, *seed, seconds);
                    println!("{line}");
                    results.lock().unwrap().push(line);
                }
            });
        }
    });
}

fn strip_setup(key: &str, h: f64) -> (ClothSetup, toile_mesher::Mesh) {
    let fabric = Fabric::preset(key).unwrap();
    let mesh = toile_sim::lab::strip(DVec2::new(1.0, 0.0), -20.0, 60.0, 60.0, &[0.0], h);
    let positions = mesh
        .positions
        .iter()
        .map(|p| Vec3::new((p.x * 1e-3) as f32, 0.0, (p.y * 1e-3) as f32))
        .collect();
    let pins = vertices(&mesh, |p| p.x <= 1e-9);
    let setup = ClothSetup::build(&[piece(&mesh, fabric, grain(0.0), positions, pins)]);
    (setup, mesh)
}

/// Two runs side by side: the profile of the strip's middle line (y per x station) and q by x.
#[test]
#[ignore]
fn compare() {
    let key: String = env("KEY", "denim".to_string());
    let h: f64 = env("H", 10.0);
    let frames: usize = env("FRAMES", 24);
    let (setup, _mesh) = strip_setup(&key, h);
    let a = SimParams {
        substeps: env("SA", 6),
        iterations: env("IA", 6),
        ..SimParams::INTERACTIVE
    };
    let b = SimParams {
        substeps: env("SB", 6),
        iterations: env("IB", 200),
        ..SimParams::INTERACTIVE
    };
    let mut sa = CpuSolver::new(setup.clone(), a);
    let mut sb = CpuSolver::new(setup.clone(), b);
    let fabric = Fabric::preset(&key).unwrap();
    println!("{key}: {fabric:?}");
    // Stations along x (pattern mm) of the vertices near the middle line z = 30 mm.
    let profile = |s: &CpuSolver| {
        let mut rows: Vec<(f32, f32, f32)> = Vec::new();
        for (i, p) in setup.pattern.iter().enumerate() {
            if (p[1] - 30.0).abs() < h as f32 * 0.6 && p[0] >= -1.0 {
                rows.push((p[0], s.x[i].x * 1e3, s.x[i].y * 1e3));
            }
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.iter()
            .map(|r| format!("{:.0}:({:.1},{:.1})", r.0, r.1, r.2))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let qs = |s: &CpuSolver| {
        // Max q of the hinges by the x of their edge's middle (5 mm bins).
        let mut bins = vec![0.0f32; 14];
        for hg in &s.setup().hinges {
            let p0 = setup.pattern[hg.v[0] as usize];
            let p1 = setup.pattern[hg.v[1] as usize];
            let x = 0.5 * (p0[0] + p1[0]);
            if x < -1.0 {
                continue;
            }
            let bin = ((x / 5.0).floor().max(0.0) as usize).min(13);
            let v = hinge_sum(hg, hg.v.map(|v| s.x[v as usize]));
            bins[bin] = bins[bin].max(v.dot(v) * hg.w[3]);
        }
        bins.iter()
            .map(|q| format!("{q:.2}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    for frame in 0..=frames {
        if frame % env("EVERY", 2usize) == 0 {
            let (k, m, bb, g) = energies(&sa);
            let (k2, m2, b2, g2) = energies(&sb);
            println!(
                "frame {frame}: A total {:+.2e} bend {:.2e} KE {:.2e} | B total {:+.2e} bend {:.2e} KE {:.2e}",
                k + m + bb + g,
                bb,
                k,
                k2 + m2 + b2 + g2,
                b2,
                k2
            );
            println!("  A q {}", qs(&sa));
            println!("  B q {}", qs(&sb));
            println!("  A {}", profile(&sa));
            println!("  B {}", profile(&sb));
        }
        sa.frame();
        sb.frame();
    }
}

/// A copy of the CPU solver (no body, no seams) with variants.
mod mini {
    use glam::{Mat3, Vec3};
    use toile_sim::energy::{
        FOLD_CAP, hinge_energy, hinge_force, hinge_sum, hinge_weight, membrane_energy,
        membrane_force, outer, solve3,
    };
    use toile_sim::{
        ClothSetup, Drag, Hinge, KIND_HINGE, KIND_TRIANGLE, SimParams, Triangle, split_entry,
    };

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Variant {
        /// 1: global energy check after each step, velocities scaled so H does not rise.
        pub energy_check: u32,
        /// 1: per-vertex residual work removed from the velocity.
        pub residual: u32,
        /// 0: rest |s|²; 1: dihedral; 2: height-normalised.
        pub hinge: u32,
        /// Area barrier: stiffness × min(kw, kf) (0: none), below J0.
        pub barrier: f32,
        pub j0: f32,
    }

    pub struct Mini {
        pub setup: ClothSetup,
        pub params: SimParams,
        pub x: Vec<Vec3>,
        pub v: Vec<Vec3>,
        pub prev: Vec<Vec3>,
        pub inertia: Vec<Vec3>,
        pub drag: Option<Drag>,
        pub variant: Variant,
        /// Per-wing weights (u for wing 1, v for wing 2) per hinge, for hinge 2.
        wings: Vec<([f32; 4], [f32; 4])>,
        pub removed: f64,
        pub scaled_steps: u64,
    }

    /// Per-wing weights of each hinge from the rest pattern (mm).
    fn wing_weights(setup: &ClothSetup) -> Vec<([f32; 4], [f32; 4])> {
        setup
            .hinges
            .iter()
            .map(|h| {
                let p = h.v.map(|v| {
                    let [x, y] = setup.pattern[v as usize];
                    glam::DVec2::new(x as f64 * 1e-3, y as f64 * 1e-3)
                });
                let cot =
                    |a: glam::DVec2, b: glam::DVec2| a.dot(b) / a.perp_dot(b).abs().max(1e-18);
                let alpha = cot(p[1] - p[0], p[2] - p[0]);
                let beta = cot(p[0] - p[1], p[2] - p[1]);
                let gamma = cot(p[1] - p[0], p[3] - p[0]);
                let delta = cot(p[0] - p[1], p[3] - p[1]);
                // w2 = −(α + β) scale.
                let scale = if (alpha + beta).abs() > 0.0 {
                    -(h.w[2] as f64) / (alpha + beta)
                } else {
                    0.0
                };
                (
                    [
                        (beta * scale) as f32,
                        (alpha * scale) as f32,
                        (-(alpha + beta) * scale) as f32,
                        0.0,
                    ],
                    [
                        (delta * scale) as f32,
                        (gamma * scale) as f32,
                        0.0,
                        (-(gamma + delta) * scale) as f32,
                    ],
                )
            })
            .collect()
    }

    /// q = sin²(θ / 2) from the normals, and ∂c/∂x for each corner (c = cos θ).
    pub fn dihedral(x: [Vec3; 4]) -> (f32, [Vec3; 4]) {
        let e = x[1] - x[0];
        let f = x[2] - x[0];
        let g = x[3] - x[0];
        let n1 = e.cross(f);
        let n2 = g.cross(e);
        let a = n1.dot(n1);
        let b = n2.dot(n2);
        let p = (a * b).sqrt();
        if !(p > 1.0e-30) {
            return (0.0, [Vec3::ZERO; 4]);
        }
        let c = n1.dot(n2) / p;
        let a1 = n2 / p - n1 * (c / a);
        let a2 = n1 / p - n2 * (c / b);
        let d0 = (x[1] - x[2]).cross(a1) + (x[3] - x[1]).cross(a2);
        let d1 = f.cross(a1) + a2.cross(g);
        let d2 = a1.cross(e);
        let d3 = e.cross(a2);
        (0.5 * (1.0 - c), [d0, d1, d2, d3])
    }

    fn psi(q: f32) -> f32 {
        if q <= FOLD_CAP {
            q / (1.0 - q)
        } else {
            let r = 1.0 / (1.0 - FOLD_CAP);
            q * r * r - FOLD_CAP * r * (r - 1.0)
        }
    }

    impl Mini {
        pub fn new(setup: ClothSetup, params: SimParams, variant: Variant) -> Self {
            let n = setup.positions.len();
            Self {
                x: setup.positions.clone(),
                v: vec![Vec3::ZERO; n],
                prev: setup.positions.clone(),
                inertia: setup.positions.clone(),
                wings: wing_weights(&setup),
                setup,
                params,
                drag: None,
                variant,
                removed: 0.0,
                scaled_steps: 0,
            }
        }

        pub fn frame(&mut self) {
            if self.variant.energy_check == 2 {
                let h = self.params.step();
                let keep = (1.0 - self.params.air_damping * h).max(0.0) as f64;
                let (k, m, b, g, d) = self.energies();
                let before = k * keep.powi(2 * self.params.substeps as i32) + m + b + g + d;
                for _ in 0..self.params.substeps.max(1) {
                    self.step(h);
                }
                let (k, m, b, g, d) = self.energies();
                let after = k + m + b + g + d;
                if after > before && k > 0.0 {
                    let gain = after - before;
                    let s = ((k - gain).max(0.0) / k).sqrt() as f32;
                    for v in &mut self.v {
                        *v *= s;
                    }
                    self.removed += gain.min(k);
                    self.scaled_steps += 1;
                }
                return;
            }
            for _ in 0..self.params.substeps.max(1) {
                self.step(self.params.step());
            }
        }

        fn barrier_k(&self, t: &Triangle) -> f32 {
            // Area × min stiffness: the smaller of the warp and weft parts.
            self.variant.barrier * t.stiffness[0].min(t.stiffness[1])
        }

        pub fn triangle_energy(&self, t: &Triangle, x: [Vec3; 3]) -> f32 {
            let mut e = membrane_energy(t, x);
            if self.variant.barrier > 0.0 {
                let [a, b, c, d] = t.dm_inv;
                let e1 = x[1] - x[0];
                let e2 = x[2] - x[0];
                let fw = e1 * a + e2 * c;
                let ff = e1 * b + e2 * d;
                let j = fw.cross(ff).length();
                let j0 = self.variant.j0;
                if j < j0 {
                    e += self.barrier_k(t) * (j0 - j) * (j0 - j) / j;
                }
            }
            e
        }

        fn triangle_force(&self, t: &Triangle, corner: u32, x: [Vec3; 3]) -> (Vec3, Mat3) {
            let (mut g, mut hm) = membrane_force(t, corner, x);
            if self.variant.barrier > 0.0 {
                let [a, b, c, d] = t.dm_inv;
                let e1 = x[1] - x[0];
                let e2 = x[2] - x[0];
                let fw = e1 * a + e2 * c;
                let ff = e1 * b + e2 * d;
                let n = fw.cross(ff);
                let j = n.length();
                let j0 = self.variant.j0;
                if j < j0 && j > 0.0 {
                    let (g0, g1) = match corner {
                        0 => (-(a + c), -(b + d)),
                        1 => (a, b),
                        _ => (c, d),
                    };
                    let u = ff * g0 - fw * g1;
                    let grad = u.cross(n) / j;
                    let k = self.barrier_k(t);
                    let d1 = k * (1.0 - j0 * j0 / (j * j));
                    let d2 = k * 2.0 * j0 * j0 / (j * j * j);
                    g += grad * d1;
                    hm += outer(grad, grad * d2);
                }
            }
            (g, hm)
        }

        pub fn hinge_e(&self, k: usize, hinge: &Hinge, x: [Vec3; 4]) -> f32 {
            match self.variant.hinge {
                0 => hinge_energy(hinge, x),
                1 => {
                    let inv = hinge.w[3];
                    if inv <= 0.0 {
                        return 0.0;
                    }
                    0.5 / inv * psi(dihedral(x).0)
                }
                _ => {
                    let inv = hinge.w[3];
                    if inv <= 0.0 {
                        return 0.0;
                    }
                    let (u, w) = self.wings[k];
                    let a1 = (x[0] - x[2]) * u[0] + (x[1] - x[2]) * u[1];
                    let a2 = (x[0] - x[3]) * w[0] + (x[1] - x[3]) * w[1];
                    let s = a1 + a2;
                    let dd = a1.length() + a2.length();
                    if !(dd > 0.0) {
                        return 0.0;
                    }
                    let q = s.dot(s) / (dd * dd);
                    0.5 / inv * psi(q)
                }
            }
        }

        fn hinge_f(&self, k: usize, hinge: &Hinge, corner: u32, x: [Vec3; 4]) -> (Vec3, Mat3) {
            match self.variant.hinge {
                0 => hinge_force(hinge, corner, x),
                1 => {
                    let inv = hinge.w[3];
                    if inv <= 0.0 {
                        return (Vec3::ZERO, Mat3::ZERO);
                    }
                    let (q, dc) = dihedral(x);
                    let r = 1.0 / (1.0 - q.min(FOLD_CAP));
                    let g = r * r;
                    let dq = dc[corner as usize] * -0.5;
                    let half_s2 = 0.5 / inv;
                    let gradient = dq * (half_s2 * g);
                    let curve = if q <= FOLD_CAP {
                        half_s2 * 2.0 * r * g
                    } else {
                        0.0
                    };
                    let w = hinge_weight(hinge, corner);
                    let block = Mat3::from_diagonal(Vec3::splat(w * w * g)) + outer(dq, dq * curve);
                    (gradient, block)
                }
                _ => {
                    let inv = hinge.w[3];
                    if inv <= 0.0 {
                        return (Vec3::ZERO, Mat3::ZERO);
                    }
                    let (u, w) = self.wings[k];
                    let a1 = (x[0] - x[2]) * u[0] + (x[1] - x[2]) * u[1];
                    let a2 = (x[0] - x[3]) * w[0] + (x[1] - x[3]) * w[1];
                    let s = a1 + a2;
                    let l1 = a1.length();
                    let l2 = a2.length();
                    let dd = l1 + l2;
                    if !(l1 > 0.0 && l2 > 0.0) {
                        return hinge_force(hinge, corner, x);
                    }
                    let t = s / dd;
                    let q = t.dot(t);
                    let r = 1.0 / (1.0 - q.min(FOLD_CAP));
                    let g = r * r;
                    let wc = hinge_weight(hinge, corner);
                    let m = a1 / l1 * u[corner as usize] + a2 / l2 * w[corner as usize];
                    // ∂t/∂x = (wc I − t mᵀ) / dd; ∇q = 2 (∂t)ᵀ t.
                    let dt_t = (t * wc - m * t.dot(t)) / dd;
                    let grad_q = dt_t * 2.0;
                    let half_s2 = 0.5 / inv;
                    let gradient = grad_q * (half_s2 * g);
                    let curve = if q <= FOLD_CAP {
                        half_s2 * 2.0 * r * g
                    } else {
                        0.0
                    };
                    let jtj = (Mat3::from_diagonal(Vec3::splat(wc * wc))
                        - (outer(t, m) + outer(m, t)) * wc
                        + outer(m, m) * q)
                        / (dd * dd);
                    let block = jtj * (2.0 * half_s2 * g) + outer(grad_q, grad_q * curve);
                    (gradient, block)
                }
            }
        }

        pub fn energies(&self) -> (f64, f64, f64, f64, f64) {
            let x = &self.x;
            let membrane: f64 = self
                .setup
                .triangles
                .iter()
                .map(|t| self.triangle_energy(t, [0, 1, 2].map(|c| x[t.v[c] as usize])) as f64)
                .sum();
            let bending: f64 = self
                .setup
                .hinges
                .iter()
                .enumerate()
                .map(|(k, h)| self.hinge_e(k, h, h.v.map(|v| x[v as usize])) as f64)
                .sum();
            let g = self.params.gravity;
            let gravity: f64 = x
                .iter()
                .zip(&self.setup.masses)
                .map(|(x, m)| (-m * g.dot(*x)) as f64)
                .sum();
            let kinetic: f64 = self
                .v
                .iter()
                .zip(&self.setup.masses)
                .map(|(v, m)| 0.5 * (*m as f64) * v.length_squared() as f64)
                .sum();
            let drag = self.drag.as_ref().map_or(0.0, |d| d.energy(x) as f64);
            (kinetic, membrane, bending, gravity, drag)
        }

        fn total(&self) -> f64 {
            let (k, m, b, g, d) = self.energies();
            k + m + b + g + d
        }

        /// The force (minus the gradient of G) on vertex i and its block.
        fn local(&self, i: usize, h: f32) -> (Vec3, Mat3) {
            let x = &self.x;
            let xi = x[i];
            let k_inertia = self.setup.masses[i] / (h * h);
            let mut force = (self.inertia[i] - xi) * k_inertia;
            let mut hessian = Mat3::from_diagonal(Vec3::splat(k_inertia));
            if let Some(drag) = &self.drag {
                for point in &drag.points {
                    if point.slot as usize == i {
                        let (pull, k) = point.force(xi, drag.reach);
                        force += pull;
                        hessian += Mat3::from_diagonal(Vec3::splat(k));
                    }
                }
            }
            for &e in self.setup.entries(i) {
                let (kind, corner, element) = split_entry(e);
                if kind == KIND_TRIANGLE {
                    let t = &self.setup.triangles[element as usize];
                    let (gradient, block) =
                        self.triangle_force(t, corner, [0, 1, 2].map(|c| x[t.v[c] as usize]));
                    force -= gradient;
                    hessian += block;
                } else if kind == KIND_HINGE {
                    let hinge = &self.setup.hinges[element as usize];
                    let (gradient, block) = self.hinge_f(
                        element as usize,
                        hinge,
                        corner,
                        hinge.v.map(|v| x[v as usize]),
                    );
                    force -= gradient;
                    hessian += block;
                }
            }
            (force, hessian)
        }

        pub fn step(&mut self, h: f32) {
            let gravity = self.params.gravity * (h * h);
            let share = &self.setup.gravity_start;
            let keep = (1.0 - self.params.air_damping * h).max(0.0);
            let check = self.variant.energy_check == 1;
            let before = if check {
                // H with the air-damped velocities.
                let (k, m, b, g, d) = self.energies();
                k * (keep as f64) * (keep as f64) + m + b + g + d
            } else {
                0.0
            };
            for i in 0..self.x.len() {
                let x = self.x[i];
                self.prev[i] = x;
                if self.setup.pinned[i] {
                    self.inertia[i] = x;
                    continue;
                }
                let start = x + self.v[i] * (keep * h);
                self.inertia[i] = start + gravity;
                self.x[i] = start + gravity * share[i];
            }
            for _ in 0..self.params.iterations {
                for c in 0..self.setup.colors.len() {
                    for i in self.setup.colors[c].clone() {
                        let i = i as usize;
                        if self.setup.pinned[i] {
                            continue;
                        }
                        let (force, hessian) = self.local(i, h);
                        if let Some(dx) = solve3(hessian, force) {
                            self.x[i] += dx;
                        }
                    }
                }
            }
            for i in 0..self.x.len() {
                self.v[i] = if self.setup.pinned[i] {
                    Vec3::ZERO
                } else {
                    (self.x[i] - self.prev[i]) / h
                };
            }
            if self.variant.residual > 0 {
                // The residual force r_i (minus the gradient of G at the end); its work over the
                // step r_i · (x − prev): where positive, take it out of the vertex's KE.
                let mut cut = vec![1.0f32; self.x.len()];
                for i in 0..self.x.len() {
                    if self.setup.pinned[i] {
                        continue;
                    }
                    let (r, _) = self.local(i, h);
                    let d = self.x[i] - self.prev[i];
                    let work = r.dot(d);
                    let ke = 0.5 * self.setup.masses[i] * self.v[i].length_squared();
                    if work > 0.0 && ke > 0.0 {
                        cut[i] = ((ke - work).max(0.0) / ke).sqrt();
                    }
                }
                for i in 0..self.x.len() {
                    self.v[i] *= cut[i];
                }
            }
            if check {
                let (k, m, b, g, d) = self.energies();
                let after = k + m + b + g + d;
                if after > before && k > 0.0 {
                    let gain = after - before;
                    let s = ((k - gain).max(0.0) / k).sqrt() as f32;
                    for v in &mut self.v {
                        *v *= s;
                    }
                    self.removed += gain.min(k);
                    self.scaled_steps += 1;
                }
            }
        }

        pub fn rms_speed(&self) -> f32 {
            let mass: f32 = self.setup.masses.iter().sum();
            let ke: f32 = self
                .v
                .iter()
                .zip(&self.setup.masses)
                .map(|(v, m)| 0.5 * m * v.length_squared())
                .sum();
            (2.0 * ke / mass).sqrt()
        }

        pub fn max_speed(&self) -> f32 {
            self.v.iter().map(|v| v.length()).fold(0.0, f32::max)
        }

        pub fn area_min(&self) -> f32 {
            let setup = &self.setup;
            let mut lo = f32::MAX;
            for t in &setup.triangles {
                let a = |x: &[Vec3]| {
                    (x[t.v[1] as usize] - x[t.v[0] as usize])
                        .cross(x[t.v[2] as usize] - x[t.v[0] as usize])
                        .length()
                };
                let [pa, pb, pc] = [0, 1, 2].map(|c| setup.pattern[t.v[c] as usize]);
                let rest = ((pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1]))
                    .abs()
                    * 1.0e-6;
                lo = lo.min(a(&self.x) / rest);
            }
            lo
        }

        pub fn max_q(&self) -> f32 {
            self.setup
                .hinges
                .iter()
                .map(|h| {
                    let v = hinge_sum(h, h.v.map(|v| self.x[v as usize]));
                    v.dot(v) * h.w[3]
                })
                .fold(0.0, f32::max)
        }
    }
}

fn variant() -> mini::Variant {
    mini::Variant {
        energy_check: env("CHECK", 0),
        residual: env("RESID", 0),
        hinge: env("HINGE", 0),
        barrier: env("BARRIER", 0.0),
        j0: env("J0", 0.6),
    }
}

fn mini_strip(
    key: &str,
    h: f64,
    params: SimParams,
    frames: usize,
    var: mini::Variant,
    verbose: bool,
) -> String {
    let (setup, _) = strip_setup(key, h);
    let mut m = mini::Mini::new(setup, params, var);
    let (k, a, b, g, _) = m.energies();
    let start = k + a + b + g;
    let mut gain = f64::MIN;
    let mut grav_work = 0.0f64;
    let mut min_area = f32::MAX;
    let mut max_q = 0.0f32;
    for frame in 0..=frames {
        let (k, a, b, g0, _) = m.energies();
        gain = gain.max(k + a + b + g0 - start);
        grav_work = grav_work.max(g - g0);
        min_area = min_area.min(m.area_min());
        max_q = max_q.max(m.max_q());
        if verbose && frame % 6 == 0 {
            println!(
                "  t {:.2} total {:+.3e} KE {:.2e} bend {:.2e} q {:.3}",
                frame as f64 / 60.0,
                k + a + b + g0 - start,
                k,
                b,
                m.max_q()
            );
        }
        if frame < frames {
            m.frame();
        }
    }
    format!(
        "MINI STRIP {key} h {h} {}x{} {:?}: gain {:+.3} mJ, gravity {:.3} mJ, removed {:.3} mJ in {} steps, max q {max_q:.3}, min area {min_area:.2}",
        params.substeps,
        params.iterations,
        var,
        gain * 1e3,
        grav_work * 1e3,
        m.removed * 1e3,
        m.scaled_steps
    )
}

#[test]
#[ignore]
fn mstrip() {
    let key: String = env("KEY", "denim".to_string());
    let frames: usize = env("FRAMES", 180);
    let verbose = env("VERBOSE", 0u32) == 1;
    let params = SimParams {
        substeps: env("SUBSTEPS", 6),
        iterations: env("ITERATIONS", 6),
        ..SimParams::INTERACTIVE
    };
    let edges: Vec<f64> = std::env::var("EDGES")
        .unwrap_or("5,7,10,14,20".into())
        .split(',')
        .map(|v| v.parse().unwrap())
        .collect();
    let var = variant();
    std::thread::scope(|scope| {
        let threads: Vec<_> = edges
            .iter()
            .map(|&h| {
                let key = key.clone();
                scope.spawn(move || mini_strip(&key, h, params, frames, var, verbose))
            })
            .collect();
        for t in threads {
            println!("{}", t.join().unwrap());
        }
    });
}

fn drape_setup(key: &str, h: f64, seed: u64) -> (ClothSetup, toile_mesher::Mesh) {
    let fabric = Fabric::preset(key).unwrap();
    let mut input = MeshInput::new(circle(SAMPLE_RADIUS), h);
    let edge = circle(DISC_RADIUS);
    input.internal_lines = vec![Path {
        start: edge[0].0,
        segments: edge.iter().map(|&(_, s)| s).collect(),
        closed: true,
    }];
    let mesh = mesh(&input).unwrap();
    let positions = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| Vec3::new((p.x * 1.0e-3) as f32, lift(seed, i), (p.y * 1.0e-3) as f32))
        .collect();
    let pins = vertices(&mesh, |p| p.length() <= DISC_RADIUS + 0.05);
    let setup = ClothSetup::build(&[piece(&mesh, fabric, grain(0.0), positions, pins)]);
    (setup, mesh)
}

fn mini_drape(
    key: &str,
    h: f64,
    seed: u64,
    max_seconds: f64,
    var: mini::Variant,
    lower: f64,
) -> String {
    let (setup, mesh) = drape_setup(key, h, seed);
    let slots = setup.pieces[0].slots.clone();
    let triangles: Vec<[u32; 3]> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|v| slots[v as usize]))
        .collect();
    let mut m = mini::Mini::new(setup, SimParams::INTERACTIVE, var);
    let disc = PI * (DISC_RADIUS * 1.0e-3).powi(2);
    let sample = PI * (SAMPLE_RADIUS * 1.0e-3).powi(2);
    let half = (SAMPLE_RADIUS * 1.0e-3) as f32 + 0.01;
    let dc = |x: &[Vec3]| (projected_area(x, &triangles, 0.001, half) - disc) / (sample - disc);
    let (k, a, b, g, _) = m.energies();
    let start = k + a + b + g;
    let mut gain = f64::MIN;
    let mut last = dc(&m.x);
    let mut seconds = 0.0;
    let mut worst = 0.0f32;
    let mut min_area = f32::MAX;
    let mut at_rest = false;
    let mut frames = 0usize;
    let lower_frames = (lower * 60.0).round() as usize;
    while seconds < max_seconds {
        let mut peak = (0.0f32, 0.0f32);
        for _ in 0..30 {
            if frames < lower_frames {
                m.params.gravity =
                    SimParams::INTERACTIVE.gravity * ((frames + 1) as f32 / lower_frames as f32);
            } else {
                m.params.gravity = SimParams::INTERACTIVE.gravity;
            }
            m.frame();
            frames += 1;
            peak = (peak.0.max(m.rms_speed()), peak.1.max(m.max_speed()));
            if frames % 3 == 0 {
                let (k, a, b, g, _) = m.energies();
                gain = gain.max(k + a + b + g - start);
                min_area = min_area.min(m.area_min());
            }
        }
        seconds += 0.5;
        if seconds > 2.0 + lower {
            worst = worst.max(peak.0);
        }
        let now = dc(&m.x);
        let still = (now - last).abs() < 0.002;
        last = now;
        if still && is_calm(peak.0, peak.1) && seconds >= lower {
            at_rest = true;
            break;
        }
    }
    format!(
        "MINI DRAPE {key} h {h} seed {seed} lower {lower}: DC {:.1} % after {seconds} s (rest {at_rest}), worst rms {worst:.3}, min area {min_area:.2} (final {:.2}), max q {:.3}, gain {:+.2} mJ, removed {:.2} mJ in {} steps",
        last * 100.0,
        m.area_min(),
        m.max_q(),
        gain * 1e3,
        m.removed * 1e3,
        m.scaled_steps
    )
}

#[test]
#[ignore]
fn mdrape() {
    let keys: Vec<String> = std::env::var("KEYS")
        .unwrap_or("silk-satin,cotton-poplin,cotton-jersey,wool-suiting,denim".into())
        .split(',')
        .map(String::from)
        .collect();
    let h: f64 = env("H", 10.0);
    let seeds: Vec<u64> = std::env::var("SEEDS")
        .unwrap_or("0".into())
        .split(',')
        .map(|v| v.parse().unwrap())
        .collect();
    let seconds: f64 = env("SECONDS", 40.0);
    let lower: f64 = env("LOWER", 0.0);
    let var = variant();
    let mut jobs = Vec::new();
    for key in &keys {
        for &seed in &seeds {
            jobs.push((key.clone(), seed));
        }
    }
    let threads: usize = env("THREADS", 4);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some((key, seed)) = jobs.get(i) else {
                        break;
                    };
                    println!("{}", mini_drape(key, h, *seed, seconds, var, lower));
                }
            });
        }
    });
}

fn rectangle(x0: f64, width: f64, height: f64, h: f64) -> toile_mesher::Mesh {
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

fn principal(m: &mini::Mini) -> f32 {
    let x = &m.x;
    m.setup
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

/// Ticket 34's lift: a 300 × 400 mm sheet of FABRIC (default poplin) at H mm hanging from its top
/// edge; the bottom grabbed and moved 5 cm up and 10 cm forward at 0.2 m/s, held 60 frames.
#[test]
#[ignore]
fn mlift() {
    use glam::DVec3;
    use toile_sim::drag::{Grip, pick};
    use toile_sim::place::initial_positions;
    let h: f64 = env("H", 5.0);
    let key: String = env("KEY", "cotton-poplin".to_string());
    let fabric = Fabric::preset(&key).unwrap();
    let mesh = rectangle(-150.0, 300.0, 400.0, h);
    let positions = initial_positions(&mesh);
    let top = positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let pins: Vec<u32> = (0..positions.len() as u32)
        .filter(|&i| positions[i as usize].y > top - 1.0e-4)
        .collect();
    let setup = ClothSetup::build(&[toile_sim::ClothPiece {
        piece: toile_engine::PieceId(1),
        mesh: &mesh,
        generation: 1,
        warp: DVec2::new(0.0, 1.0),
        weft: DVec2::new(1.0, 0.0),
        fabric,
        positions,
        pins,
        gravity_start: None,
    }]);
    let var = variant();
    let mut m = mini::Mini::new(setup.clone(), SimParams::INTERACTIVE, var);
    let mut frames = 0;
    while frames < 300 || !is_calm(m.rms_speed(), m.max_speed()) && frames < 900 {
        m.frame();
        frames += 1;
    }
    println!(
        "settled after {frames} frames, min area {:.3}, stretch {:.3}",
        m.area_min(),
        principal(&m)
    );
    let (low, _high) = m.x.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.y), hi.max(p.y))
    });
    let cx = (m.x.iter().map(|p| p.x).sum::<f32>() / m.x.len() as f32) as f64;
    let at = (cx + 0.003, low as f64 + 0.012);
    let hit = pick(&m.setup, &m.x, DVec3::new(at.0, at.1, 3.0), DVec3::NEG_Z).unwrap();
    let grip = Grip::new(&m.setup, &m.x, hit.corners, hit.weights).unwrap();
    let by = Vec3::new(0.0, 0.05, 0.1);
    let start = grip.point;
    let pull_frames = (by.length() / 0.2 * 60.0).round() as u32;
    let (mut lag_max, mut stretch_max, mut area_min, mut q_max) =
        (0.0f32, 0.0f32, f32::MAX, 0.0f32);
    let hold: u32 = env("HOLD", 60);
    for frame in 0..pull_frames + hold {
        let target = start + by * ((frame + 1) as f32 / pull_frames as f32).min(1.0);
        m.drag = grip.drag(target).for_setup(&m.setup);
        m.frame();
        let lag = grip.point_at(&m.x).distance(target);
        lag_max = lag_max.max(lag);
        stretch_max = stretch_max.max(principal(&m));
        area_min = area_min.min(m.area_min());
        q_max = q_max.max(m.max_q());
        if env("VERBOSE", 0u32) == 1 && frame % 6 == 0 {
            println!(
                "  f {frame} lag {:.1} mm stretch {:.1} % area {:.2} q {:.3}",
                lag * 1e3,
                principal(&m) * 100.0,
                m.area_min(),
                m.max_q()
            );
        }
    }
    let end_lag = grip.point_at(&m.x).distance(start + by);
    println!(
        "LIFT {key} h {h} {var:?}: max lag {:.1} mm (end {:.1}), max stretch {:.1} %, min area {area_min:.2}, max q {q_max:.3}, removed {:.2} mJ, finite {}",
        lag_max * 1e3,
        end_lag * 1e3,
        stretch_max * 100.0,
        m.removed * 1e3,
        m.x.iter().all(|x| x.is_finite())
    );
}

/// A 120 × 40 mm strip of KEY at H mm, clamped at x ≤ 0, its far end held by a drag and brought
/// over the top back to the clamp (a 180° fold) at 0.1 m/s, held 3 s.
#[test]
#[ignore]
fn mfold() {
    use toile_sim::drag::Grip;
    let h: f64 = env("H", 5.0);
    let key: String = env("KEY", "cotton-poplin".to_string());
    let fabric = Fabric::preset(&key).unwrap();
    let mesh = toile_sim::lab::strip(DVec2::new(1.0, 0.0), -10.0, 120.0, 40.0, &[0.0], h);
    let positions = mesh
        .positions
        .iter()
        .map(|p| Vec3::new((p.x * 1e-3) as f32, 0.0, (p.y * 1e-3) as f32))
        .collect();
    let pins = vertices(&mesh, |p| p.x <= 1e-9);
    let mut setup = ClothSetup::build(&[piece(&mesh, fabric, grain(0.0), positions, pins)]);
    let var = variant();
    // No gravity: a slow fold by hand.
    for s in setup.gravity_start.iter_mut() {
        *s = 0.0;
    }
    let params = SimParams {
        gravity: Vec3::ZERO,
        ..SimParams::INTERACTIVE
    };
    let mut m = mini::Mini::new(setup.clone(), params, var);
    // Grip the far end's middle.
    let slots = setup.pieces[0].slots.clone();
    let end = vertices(&mesh, |p| {
        p.x >= 120.0 - 1e-9 && (p.y - 20.0).abs() < h * 0.6
    })[0];
    let slot = slots[end as usize];
    let grip = Grip::vertex(&m.setup, &m.x, slot);
    let start = grip.point;
    let radius: f32 = env("R", 0.004);
    // Path: a half circle in the x-y plane about x = 60 mm, then hold at (0, 2r).
    let frames: u32 = (std::f32::consts::PI * 0.06 / 0.1 * 60.0) as u32;
    let (mut area_min, mut q_max) = (f32::MAX, 0.0f32);
    for frame in 0..frames + 180 {
        let t = ((frame + 1) as f32 / frames as f32).min(1.0);
        let a = std::f32::consts::PI * t;
        let centre = Vec3::new(0.06, radius, start.z);
        let target = centre
            + Vec3::new(
                0.06 * a.cos(),
                (0.06 * a.sin()).max(0.0) - radius * a.cos() * 0.0,
                0.0,
            ) * 1.0;
        let target = if t >= 1.0 {
            Vec3::new(0.0, 2.0 * radius, start.z)
        } else {
            target
        };
        m.drag = grip.drag_with(target, 200.0, 2.0).for_setup(&m.setup);
        m.frame();
        area_min = area_min.min(m.area_min());
        q_max = q_max.max(m.max_q());
        if env("VERBOSE", 0u32) == 1 && frame % 30 == 0 {
            println!(
                "  f {frame} area {:.2} q {:.3} rms {:.3} end {:?} target {:?}",
                m.area_min(),
                m.max_q(),
                m.rms_speed(),
                grip.point_at(&m.x),
                target
            );
        }
    }
    println!(
        "FOLD {key} h {h} {var:?}: min area {area_min:.2} (end {:.2}), max q {q_max:.3} (end {:.3}), stretch end {:.1} %, rms end {:.4}",
        m.area_min(),
        m.max_q(),
        principal(&m) * 100.0,
        m.rms_speed()
    );
}

/// A static tight fold: a 120 × 40 mm strip, x ≤ 50 pinned flat at y = 0, x ≥ 70 pinned mirrored
/// at y = GAP (folded back over), the 20 mm between them free (no gravity): at rest, the smallest
/// triangle area and the largest q.
#[test]
#[ignore]
fn mtight() {
    let h: f64 = env("H", 5.0);
    let key: String = env("KEY", "cotton-poplin".to_string());
    let gap: f64 = env("GAP", 2.0);
    let free: f64 = env("FREE", 20.0);
    let (c0, c1) = (60.0 - free / 2.0, 60.0 + free / 2.0);
    let fabric = Fabric::preset(&key).unwrap();
    let mesh = toile_sim::lab::strip(DVec2::new(1.0, 0.0), 0.0, 120.0, 40.0, &[c0, c1], h);
    let r = gap / 2.0;
    let a = ((free / std::f64::consts::PI).powi(2) * 2.0 - r * r)
        .max(0.25)
        .sqrt()
        * 0.9;
    let positions = mesh
        .positions
        .iter()
        .map(|p| {
            let (x, z) = (p.x, p.y);
            let (px, py) = if x <= c0 {
                (x, 0.0)
            } else if x >= c1 {
                (120.0 - x - (120.0 - c1 - c0), gap)
            } else {
                let phi = std::f64::consts::PI * (x - c0) / free;
                (c0 + a * phi.sin(), r * (1.0 - phi.cos()))
            };
            Vec3::new((px * 1e-3) as f32, (py * 1e-3) as f32, (z * 1e-3) as f32)
        })
        .collect();
    let pins = vertices(&mesh, |p| p.x <= c0 + 1e-9 || p.x >= c1 - 1e-9);
    let mut setup = ClothSetup::build(&[piece(&mesh, fabric, grain(0.0), positions, pins)]);
    for s in setup.gravity_start.iter_mut() {
        *s = 0.0;
    }
    let params = SimParams {
        gravity: Vec3::ZERO,
        ..SimParams::INTERACTIVE
    };
    let var = variant();
    let mut m = mini::Mini::new(setup, params, var);
    let frames: usize = env("FRAMES", 600);
    let mut area_min = f32::MAX;
    for f in 0..frames {
        m.frame();
        area_min = area_min.min(m.area_min());
        if env("VERBOSE", 0u32) == 1 && f % 60 == 0 {
            println!(
                "  f {f} area {:.3} q {:.3} rms {:.4}",
                m.area_min(),
                m.max_q(),
                m.rms_speed()
            );
        }
    }
    let (_, mem, bend, _, _) = m.energies();
    println!(
        "TIGHT {key} h {h} gap {gap} free {free} {var:?}: end min area {:.3} (run min {area_min:.3}), max q {:.3}, rms {:.4}, membrane {:.2e} bending {:.2e}",
        m.area_min(),
        m.max_q(),
        m.rms_speed(),
        mem,
        bend
    );
}

#[test]
#[ignore]
fn cant() {
    use toile_sim::lab::Cantilever;
    let key: String = env("KEY", "silk-satin".to_string());
    let warp: bool = env("WARP", 1u8) == 1;
    let div: f64 = env("DIV", 8.0);
    let seconds: f64 = env("SECONDS", 30.0);
    let fabric = Fabric::preset(&key).unwrap();
    let c = Cantilever::bending_length(&fabric, warp);
    let strip = Cantilever::new(fabric, warp, c / div);
    let mut solvers: Vec<(CpuSolver, Vec<u32>)> = [0.7, 1.4]
        .iter()
        .map(|&f| {
            let setup = strip.setup(f);
            let slots = setup.pieces[0].slots.clone();
            (CpuSolver::new(setup, SimParams::INTERACTIVE), slots)
        })
        .collect();
    let mut t = 0.0;
    while t < seconds {
        let mut line = format!("t {t:5.1}");
        for (s, slots) in &mut solvers {
            let mut peak = 0.0f32;
            for _ in 0..30 {
                s.frame();
                peak = peak.max(s.rms_speed());
            }
            line += &format!(" | {:.3}° rms {:.1e}", strip.angle(&s.x, slots), peak);
        }
        t += 0.5;
        println!("{line}");
    }
}
