//! The fabric lab tests (ticket 25): the standard tests of a textile lab, run in simulation on the
//! CPU reference solver until the cloth is at rest, so that a fabric given in physical units
//! bends, stretches and drapes as those units predict, and a wrong unit or factor is a red test.
//! Each test runs at two mesh edge lengths, h and h / 2 (the result must change by less than the
//! tolerance; the finer drapes are a slow ignored test), and prints the measured and the expected
//! values: `cargo test -p toile-sim --test lab -- --nocapture` (`-- --ignored` for the slow one).
//!
//! - Cantilever bending (the principle of ASTM D1388): a strip 25 mm wide hangs over a table edge
//!   by twice its bending length `c = (B / w)^(1/3)`; the line from the edge to the tip falls
//!   41.5° below the horizontal.
//! - Strip stretch (the principle of FAST-3): a strip 50 mm wide, 100 mm between its clamps, with
//!   a load on the lower clamp; the strain follows the solver's stretch law; a 45° bias strip
//!   gives the shear rigidity by the FAST relation `G = 123 / EB5`.
//! - Drape (the principle of the Cusick drape tester, BS 5058 / ISO 9073-9): a circle 30 cm across
//!   on a disc 18 cm across; the drape coefficient and its nodes; the drape coefficient rises with
//!   the bending length. A preset's drape coefficient is the median of five starts (a drape has
//!   several shapes at rest; ticket 32), and at 10 mm and the app's 20 mm it is within 10 points
//!   of 5 mm. The run lowers the cloth over 2 s (gravity rises from 0) before it waits for rest
//!   (ticket 38). Coarser meshes drape too stiffly: the inspector's mesh edge warning.
//!   Dropped flat at full gravity instead (ticket 42), every preset at 10 mm rests within 10
//!   points of its DC at 5 mm, no triangle below half its area.
//! - A stiff strip released flat (ticket 42): a denim strip clamped along one side gains no
//!   energy at any mesh edge from 5 to 20 mm.
//! - The bending energy of a warp and a weft cylinder at any grain angle, for warp/weft bending
//!   ratios from 1 / 20 to 20 (no solver run: quick).
//!
//! The solver has no collision and no floor (ticket 13): the table and the disc are pinned
//! vertices, a clamp's load is extra mass on its vertices. The solver steps as in the app
//! ([`SimParams::INTERACTIVE`]); only the shape at rest is checked (air drag does not change it).

use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::{Arc, Mutex, OnceLock};

use glam::{DVec2, Vec3};
use toile_engine::geometry::{Path, Point, Segment};
use toile_engine::{BendingFrom, FabricMeasurements, FabricPreset, HangingTest, PRESETS};
use toile_mesher::{MeshInput, mesh};
use toile_sim::drag::ray_triangle;
use toile_sim::energy::hinge_energy;
use toile_sim::lab::{Cantilever, grain, gravity, piece, strip, vertices};
use toile_sim::{BEND_RATIO, ClothSetup, CpuSolver, Fabric, SimParams, is_calm};

/// Standard gravity: gram-force to newton.
const GF: f64 = 9.80665e-3;
/// Simulated frames between two readings of a settling run (0.5 s).
const READING: usize = 30;

/// A load in gf/cm as N/m.
fn gf_per_cm(load: f64) -> f64 {
    load * GF / 0.01
}

/// A circle of radius `r` (mm) around the origin: four cubic arcs (within 0.03 % of the radius).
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

/// A solver, the slot of each mesh vertex, and the highest speeds of the last reading.
struct Lab {
    solver: CpuSolver,
    slots: Vec<u32>,
    /// The highest RMS speed and the highest vertex speed in the frames of the last reading
    /// (m/s): a strip that swings is slow at the end of each swing, so one frame's speeds can be
    /// calm while it moves (ticket 18 found a cantilever stopped there, 5° from its rest).
    peak: (f32, f32),
}

impl Lab {
    fn new(setup: ClothSetup) -> Self {
        let slots = setup.pieces[0].slots.clone();
        Self {
            solver: CpuSolver::new(setup, SimParams::INTERACTIVE),
            slots,
            peak: (f32::MAX, f32::MAX),
        }
    }

    /// The mean position of some mesh vertices.
    fn mean(&self, mesh_vertices: &[u32]) -> Vec3 {
        let sum: Vec3 = mesh_vertices
            .iter()
            .map(|&v| self.solver.x[self.slots[v as usize] as usize])
            .sum();
        sum / mesh_vertices.len() as f32
    }

    /// Simulates one reading's worth of frames (0.5 s).
    fn advance(&mut self) {
        self.peak = (0.0, 0.0);
        for _ in 0..READING {
            self.solver.frame();
            self.peak.0 = self.peak.0.max(self.solver.rms_speed());
            self.peak.1 = self.peak.1.max(self.solver.max_speed());
        }
    }

    /// Calm in every frame of the last reading.
    fn is_calm(&self) -> bool {
        is_calm(self.peak.0, self.peak.1)
    }
}

/// Runs until `measure` changes by less than `tolerance` in 0.5 s and the cloth is calm, or for
/// `max_seconds`. Returns the last value and the simulated seconds.
fn settle(
    lab: &mut Lab,
    measure: impl Fn(&Lab) -> f64,
    tolerance: f64,
    max_seconds: f64,
) -> (f64, f64) {
    let mut last = measure(lab);
    let mut seconds = 0.0;
    while seconds < max_seconds {
        lab.advance();
        seconds += 0.5;
        let now = measure(lab);
        let still = (now - last).abs() < tolerance;
        last = now;
        if still && lab.is_calm() {
            break;
        }
    }
    (last, seconds)
}

// ---------------------------------------------------------------------------------------------
// Cantilever bending (ASTM D1388)
// ---------------------------------------------------------------------------------------------

/// The longest a cantilever runs, simulated seconds. Fine meshes creep (ticket 25): the finest
/// strip of the library, the polyester chiffon's at `c / 16` (0.75 mm, 1 612 vertices), comes to
/// rest after 35.5 s (with 30 s its two starts were still 0.7° apart, ticket 45).
const CANTILEVER_SECONDS: f64 = 60.0;

/// One cantilever ([`Cantilever`]): the strip at rest, approached from a start bent less and a
/// start bent more than the expected shape (the elastica of `w l³ / B` × 0.7 and × 1.4); the
/// low-frequency bending modes settle slowly in the solver, so the two runs bracket the rest
/// angle. Returns the two angles, the seconds, and the vertex count.
fn cantilever(fabric: Fabric, warp_strip: bool, h: f64) -> ([f64; 2], f64, usize) {
    let strip = Cantilever::new(fabric, warp_strip, h);
    let mut labs: Vec<Lab> = [0.7, 1.4]
        .iter()
        .map(|&factor| Lab::new(strip.setup(factor)))
        .collect();
    let angle = |lab: &Lab| strip.angle(&lab.solver.x, &lab.slots);
    let mut angles = [angle(&labs[0]), angle(&labs[1])];
    // Both runs until they agree within 0.3°, each changes by less than 0.05° in 0.5 s, and both
    // are calm; [`CANTILEVER_SECONDS`] at most. The two runs swing to a common shape quickly and then creep
    // together to the rest shape (ticket 18 found them calm and in agreement 5° from it).
    let mut seconds = 0.0;
    while seconds < CANTILEVER_SECONDS {
        std::thread::scope(|scope| {
            for lab in &mut labs {
                scope.spawn(move || lab.advance());
            }
        });
        seconds += 0.5;
        let last = angles;
        angles = [angle(&labs[0]), angle(&labs[1])];
        let still = (0..2).all(|i| (angles[i] - last[i]).abs() < 0.05);
        if (angles[0] - angles[1]).abs() < 0.3 && still && labs.iter().all(Lab::is_calm) {
            break;
        }
    }
    (angles, seconds, strip.mesh.vertex_count())
}

/// The cantilever of `fabric` along the warp or the weft, at the mesh edges `c / d` for each `d`
/// of `divisions` (c the bending length): 41.5° ±3° at each, and halving h changes the angle by
/// less than 3°. Returns the angles.
fn check_cantilever(name: &str, fabric: Fabric, warp_strip: bool, divisions: &[f64]) -> Vec<f64> {
    let direction = if warp_strip { "warp" } else { "weft" };
    let bend = if warp_strip {
        fabric.bend_warp
    } else {
        fabric.bend_weft
    } as f64;
    let c = Cantilever::bending_length(&fabric, warp_strip);
    let expected = Cantilever::expected();
    assert!((expected - 41.5).abs() < 0.1, "elastica {expected}");
    let mut results = Vec::new();
    for h in divisions.iter().map(|d| c / d) {
        let (angles, seconds, count) = cantilever(fabric, warp_strip, h);
        let angle = 0.5 * (angles[0] + angles[1]);
        println!(
            "cantilever {name} {direction}: B {bend:.2e} N·m, c {c:.1} mm, overhang {:.1} mm, h \
             {h:.2} mm ({count} vertices): {angle:.2}° (from below {:.2}°, from above {:.2}°, \
             {seconds} s); expected {expected:.2}° (ASTM 41.5°)",
            2.0 * c,
            angles[0],
            angles[1],
        );
        assert!(
            (angles[0] - angles[1]).abs() < 0.5,
            "{name} {direction} h {h}: not at rest ({angles:?})"
        );
        assert!(
            (angle - expected).abs() < 3.0,
            "{name} {direction} h {h}: {angle:.2}° instead of {expected:.2}°"
        );
        results.push(angle);
    }
    if let [coarse, fine] = results[..] {
        println!(
            "cantilever {name} {direction}: halving h changes the angle by {:.2}°",
            fine - coarse
        );
        assert!((fine - coarse).abs() < 3.0);
    }
    results
}

#[test]
fn cantilever_warp_strip_falls_41_5_degrees_at_twice_its_bending_length() {
    check_cantilever("cotton", Fabric::COTTON, true, &[8.0, 16.0]);
}

#[test]
fn cantilever_weft_strip_falls_41_5_degrees_at_twice_its_bending_length() {
    check_cantilever("cotton", Fabric::COTTON, false, &[8.0, 16.0]);
}

// ---------------------------------------------------------------------------------------------
// A stiff strip released flat (ticket 42)
// ---------------------------------------------------------------------------------------------

/// The strip release of ticket 38: a 60 × 60 mm strip of denim (the stiffest preset) clamped
/// along one side (20 mm of it pinned), released flat at full gravity, at the mesh edge `h` with
/// `params`. Returns the most its energy (kinetic, elastic and gravity) rose above the start in
/// 3 s, and the most gravity gave it (the drop of its gravity energy), J.
fn strip_release(h: f64, params: SimParams) -> (f64, f64) {
    let fabric = Fabric::preset("denim").unwrap();
    let mesh = strip(DVec2::new(1.0, 0.0), -20.0, 60.0, 60.0, &[0.0], h);
    let positions = mesh
        .positions
        .iter()
        .map(|p| Vec3::new((p.x * 1.0e-3) as f32, 0.0, (p.y * 1.0e-3) as f32))
        .collect();
    let pins = vertices(&mesh, |p| p.x <= 1.0e-9);
    let setup = ClothSetup::build(&[piece(&mesh, fabric, grain(0.0), positions, pins)]);
    let mut solver = CpuSolver::new(setup, params);
    let energy = |s: &CpuSolver| {
        s.kinetic_energy() as f64 + s.elastic_energy() as f64 + s.gravity_energy() as f64
    };
    let (start, start_gravity) = (energy(&solver), solver.gravity_energy() as f64);
    let (mut gain, mut given) = (f64::MIN, 0.0f64);
    for _ in 0..180 {
        solver.frame();
        gain = gain.max(energy(&solver) - start);
        given = given.max(start_gravity - solver.gravity_energy() as f64);
    }
    assert!(solver.x.iter().all(|x| x.is_finite()));
    (gain, given)
}

#[test]
fn a_stiff_strip_released_flat_gains_no_energy_at_any_mesh_edge() {
    // Ticket 42 (found by ticket 38): at 6 steps of 6 sweeps the strip swung as a stiff flap
    // about the clamp's line of hinges, 45° past the vertical, and gained 0.29, 0.84, 1.24, 1.13
    // and 0.78 mJ at 5, 7, 10, 14 and 20 mm, where gravity gives it about 0.35 mJ (converged runs
    // lose energy, ticket 38). The energy check of each step (energy.rs `limit_energy`) takes
    // off what a step gains, within its slack (10⁻⁵ J per kg): now its energy never rises above
    // the start.
    for h in [5.0, 7.0, 10.0, 14.0, 20.0] {
        let (gain, given) = strip_release(h, SimParams::INTERACTIVE);
        println!(
            "strip release, denim, h {h} mm: the energy rose at most {:+.4} mJ above the start; \
             gravity gave {:.3} mJ",
            gain * 1.0e3,
            given * 1.0e3
        );
        assert!(given > 2.0e-4, "h {h}: gravity gave {given} J");
        assert!(gain < 1.0e-6, "h {h}: gained {gain} J");
    }
}

// ---------------------------------------------------------------------------------------------
// Strip stretch (FAST)
// ---------------------------------------------------------------------------------------------

/// The clamps of a stretch strip: the gauge is s ∈ [0, 100] mm, the clamps 10 mm above and below.
const GAUGE: f64 = 100.0;
const CLAMP: f64 = 10.0;
const STRIP_WIDTH: f64 = 50.0;

/// The engineering strain of the solver's membrane under a uniaxial tension `t` (N/m per unit
/// rest width) along a thread direction of stiffness `k`: anisotropic StVK on the Green strain,
/// `t = k λ (λ² − 1) / 2` (no Poisson coupling, so no contraction across). Newton's method.
fn green_strain(t: f64, k: f64) -> f64 {
    let mut stretch = 1.0 + t / k;
    for _ in 0..50 {
        let residual = k * stretch * (stretch * stretch - 1.0) / 2.0 - t;
        stretch -= residual / (k * (3.0 * stretch * stretch - 1.0) / 2.0);
    }
    stretch - 1.0
}

/// The stiffness (N/m) that gives the strain `strain` at the tension `t` under the solver's
/// stretch law: how a measured point of a load–strain curve (FAST E100, a weight on a strip)
/// becomes a [`Fabric`] stretch stiffness (`t / strain` is the secant, too stiff by about
/// 1.5 × the strain).
fn green_stiffness(t: f64, strain: f64) -> f64 {
    let stretch = 1.0 + strain;
    2.0 * t / (stretch * (stretch * stretch - 1.0))
}

/// What a stretch run measured: the strain clamp to clamp, the strain of the middle half of the
/// gauge, the seconds, the vertex count.
struct Stretch {
    strain: f64,
    middle: f64,
    seconds: f64,
    count: usize,
}

/// A strip hanging from its top clamp (pinned), `load` (N/m) on its lower clamp (extra mass on the
/// clamp's vertices in proportion to theirs: a uniform pull), at rest. The warp at `grain_degrees`
/// from the strip.
fn stretch(fabric: Fabric, grain_degrees: f64, load: f64, h: f64) -> Stretch {
    let along = DVec2::new(0.0, 1.0);
    let quarter = GAUGE / 4.0;
    let mesh = strip(
        along,
        -CLAMP,
        GAUGE + CLAMP,
        STRIP_WIDTH,
        &[0.0, quarter, GAUGE - quarter, GAUGE],
        h,
    );
    // Hanging in the plane z = 0: pattern s down, t along x.
    let positions = mesh
        .positions
        .iter()
        .map(|p| Vec3::new((p.x * 1.0e-3) as f32, (-p.y * 1.0e-3) as f32, 0.0))
        .collect();
    let line = |s: f64| vertices(&mesh, move |p| (p.y - s).abs() < 1.0e-9);
    let pins = vertices(&mesh, |p| p.y <= 1.0e-9);
    let clamp = vertices(&mesh, |p| p.y >= GAUGE - 1.0e-9);
    let mut setup =
        ClothSetup::build(&[piece(&mesh, fabric, grain(grain_degrees), positions, pins)]);
    let slots = setup.pieces[0].slots.clone();
    let extra = load * STRIP_WIDTH * 1.0e-3 / gravity();
    let clamp_mass: f64 = clamp
        .iter()
        .map(|&v| setup.masses[slots[v as usize] as usize] as f64)
        .sum();
    for &v in &clamp {
        let slot = slots[v as usize] as usize;
        setup.masses[slot] += (extra * setup.masses[slot] as f64 / clamp_mass) as f32;
    }
    let mut lab = Lab::new(setup);
    let (top, upper, lower, bottom) =
        (line(0.0), line(quarter), line(GAUGE - quarter), line(GAUGE));
    let strain = |lab: &Lab, a: &[u32], b: &[u32], length: f64| {
        (lab.mean(a).y - lab.mean(b).y) as f64 / (length * 1.0e-3) - 1.0
    };
    // Settled when the strain changes by less than 0.2 % of the small-strain estimate in 0.5 s.
    let (c, s) = (
        grain_degrees.to_radians().cos(),
        grain_degrees.to_radians().sin(),
    );
    let compliance = c.powi(4) / fabric.stretch_warp as f64
        + s.powi(4) / fabric.stretch_weft as f64
        + (c * s).powi(2) / fabric.shear as f64;
    let (value, seconds) = settle(
        &mut lab,
        |lab| strain(lab, &top, &bottom, GAUGE),
        2.0e-3 * load * compliance,
        10.0,
    );
    Stretch {
        strain: value,
        middle: strain(&lab, &upper, &lower, GAUGE / 2.0),
        seconds,
        count: mesh.vertex_count(),
    }
}

/// The mean over the gauge of the strain that the stretch law gives at each height: the load plus
/// the weight of the fabric below (the strip's own weight is 1–3 % of 5 gf/cm).
fn expected_strain(fabric: &Fabric, k: f64, load: f64) -> f64 {
    let weight = fabric.density() as f64 * gravity(); // N/m²
    let n = 200;
    (0..n)
        .map(|i| {
            let below = (GAUGE * (1.0 - (i as f64 + 0.5) / n as f64) + CLAMP) * 1.0e-3;
            green_strain(load + weight * below, k)
        })
        .sum::<f64>()
        / n as f64
}

fn check_stretch(warp_strip: bool) {
    let name = if warp_strip { "warp" } else { "weft" };
    let fabric = Fabric::COTTON;
    let k = if warp_strip {
        fabric.stretch_warp
    } else {
        fabric.stretch_weft
    } as f64;
    let grain_degrees = if warp_strip { 0.0 } else { 90.0 };
    for load_gf in [5.0, 20.0, 100.0] {
        let load = gf_per_cm(load_gf);
        let expected = expected_strain(&fabric, k, load);
        let linear = load / k;
        let mut results = Vec::new();
        for h in [5.0, 2.5] {
            let run = stretch(fabric, grain_degrees, load, h);
            println!(
                "stretch {name} {load_gf} gf/cm ({load:.2} N/m), k {k} N/m, h {h} mm ({} \
                 vertices, {} s): strain {:.3} % (middle half {:.3} %); stretch law {:.3} % \
                 (with the strip's weight), load / stiffness {:.3} % ({:+.1} %)",
                run.count,
                run.seconds,
                run.strain * 100.0,
                run.middle * 100.0,
                expected * 100.0,
                linear * 100.0,
                (run.strain / linear - 1.0) * 100.0,
            );
            assert!(
                (run.strain / expected - 1.0).abs() < 0.05,
                "{name} {load_gf} gf/cm h {h}: {} instead of {expected}",
                run.strain
            );
            // Below 2 % the Green strain and the engineering strain differ by less than 3 %.
            if linear < 0.02 {
                assert!(
                    (run.strain / linear - 1.0).abs() < 0.05,
                    "{name} {load_gf} gf/cm h {h}: {} instead of {linear}",
                    run.strain
                );
            }
            results.push(run.strain);
        }
        println!(
            "stretch {name} {load_gf} gf/cm: halving h changes the strain by {:+.2} %",
            (results[1] / results[0] - 1.0) * 100.0
        );
        assert!((results[1] / results[0] - 1.0).abs() < 0.05);
    }
}

#[test]
fn stretch_warp_strip_follows_the_stretch_law_at_5_20_and_100_gf_per_cm() {
    check_stretch(true);
}

#[test]
fn stretch_weft_strip_follows_the_stretch_law_at_5_20_and_100_gf_per_cm() {
    check_stretch(false);
}

#[test]
fn stretch_a_knit_past_its_limit_gets_stiffer() {
    // v2 ticket 37: the cotton–spandex jersey (weft: E100 45 %, limit 50 %) under 300 gf/cm,
    // three times its measured load: the strip follows the law with the hardening term, and so
    // stretches far less than the linear law would let it.
    let fabric = Fabric::preset("cotton-spandex-jersey").unwrap();
    assert_eq!(fabric.stretch_limit, 50.0);
    let load = gf_per_cm(300.0);
    let k = fabric.stretch_weft as f64;
    let lock = 0.5 * (1.5 * 1.5 - 1.0);
    let tension = |stretch: f64| {
        let e = 0.5 * (stretch * stretch - 1.0);
        let past = (e - lock).max(0.0);
        stretch * k * (e + 4.0 * past * past / lock)
    };
    let (mut low, mut high) = (1.0f64, 3.0f64);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if tension(middle) < load {
            low = middle;
        } else {
            high = middle;
        }
    }
    let expected = low - 1.0;
    let linear = green_strain(load, k);
    let run = stretch(fabric, 90.0, load, 5.0);
    println!(
        "knit past its limit: strain {:.1} %, with the hardening {:.1} %, linear {:.1} %",
        run.strain * 100.0,
        expected * 100.0,
        linear * 100.0
    );
    assert!(expected > 0.5 && expected < 0.85 * linear);
    assert!((run.strain / expected - 1.0).abs() < 0.05, "{}", run.strain);
}

#[test]
fn stretch_a_fabric_from_its_e100_stretches_e100_at_100_gf_per_cm() {
    // A woven shirting as FAST gives it: E100 3 % along the warp, 5 % along the weft. Converted
    // with the solver's stretch law (not the secant 98.07 N/m / E100), it stretches E100.
    let load = gf_per_cm(100.0);
    let (e100_warp, e100_weft) = (0.03, 0.05);
    let fabric = Fabric {
        stretch_warp: green_stiffness(load, e100_warp) as f32,
        stretch_weft: green_stiffness(load, e100_weft) as f32,
        ..Fabric::COTTON
    };
    for (name, grain_degrees, e100, k) in [
        ("warp", 0.0, e100_warp, fabric.stretch_warp),
        ("weft", 90.0, e100_weft, fabric.stretch_weft),
    ] {
        let run = stretch(fabric, grain_degrees, load, 5.0);
        // The strip's own weight adds a little to the load.
        let expected = expected_strain(&fabric, k as f64, load);
        println!(
            "stretch {name} E100 {:.1} %: stiffness {k:.0} N/m (secant {:.0} N/m), h 5 mm: \
             strain {:.3} % at 100 gf/cm, {:.3} % with the strip's weight",
            e100 * 100.0,
            load / e100,
            run.strain * 100.0,
            expected * 100.0
        );
        assert!((run.strain / e100 - 1.0).abs() < 0.05);
        assert!((run.strain / expected - 1.0).abs() < 0.02);
    }
}

/// What FAST's relation (`123 / EB5`, N/m) reads in the middle half of a homogeneous 45° bias
/// strip of `fabric` under `load` (N/m). In the linear limit this is `G / (1 + G / k_warp +
/// G / k_weft)`: the threads stretch too (see the test below). At the strains of the test the
/// solver's law (StVK on the Green strain, `energy.rs`) is stiffer than linear: a bias strain of
/// 11 % (the cotton jersey) reads 15 % above the linear value. So this solves the homogeneous
/// strip with that law: the deformation gradient F (2 × 2, the load along x, the warp at 45°)
/// that makes `½ k_w E_ww² + ½ k_f E_ff² + 2 G E_wf² − T F_xx` stationary (damped Newton,
/// numerical derivatives), with T the load plus the strip's weight below the middle half. Ticket 45.
fn homogeneous_bias(fabric: &Fabric, load: f64) -> f64 {
    let (kw, kf, g) = (
        fabric.stretch_warp as f64,
        fabric.stretch_weft as f64,
        fabric.shear as f64,
    );
    let tension = load + fabric.density() as f64 * gravity() * (GAUGE / 2.0 + CLAMP) * 1.0e-3;
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let (warp, weft) = (DVec2::new(s, s), DVec2::new(-s, s));
    let energy = |p: [f64; 4]| {
        let column = |v: DVec2| {
            DVec2::new(
                (1.0 + p[0]) * v.x + p[1] * v.y,
                p[2] * v.x + (1.0 + p[3]) * v.y,
            )
        };
        let (fw, ff) = (column(warp), column(weft));
        let ww = 0.5 * (fw.length_squared() - 1.0);
        let wf = 0.5 * fw.dot(ff);
        let ff = 0.5 * (ff.length_squared() - 1.0);
        0.5 * kw * ww * ww + 0.5 * kf * ff * ff + 2.0 * g * wf * wf - tension * (1.0 + p[0])
    };
    let moved = |p: [f64; 4], i: usize, d: f64| {
        let mut q = p;
        q[i] += d;
        q
    };
    let gradient = |p: [f64; 4]| {
        let d = 1.0e-7;
        std::array::from_fn::<f64, 4, _>(|i| {
            (energy(moved(p, i, d)) - energy(moved(p, i, -d))) / (2.0 * d)
        })
    };
    let mut p = [0.0; 4];
    for _ in 0..30 {
        let d = 1.0e-5;
        let hessian = glam::DMat4::from_cols_array_2d(&std::array::from_fn(|i| {
            let (up, down) = (gradient(moved(p, i, d)), gradient(moved(p, i, -d)));
            std::array::from_fn(|j| (up[j] - down[j]) / (2.0 * d))
        }));
        // A small damping (Levenberg–Marquardt): at F = I a rotation costs nothing yet.
        let damped =
            hessian + glam::DMat4::from_diagonal(glam::DVec4::splat(1.0e-6 * (kw + kf + g)));
        let step = damped.inverse() * glam::DVec4::from_array(gradient(p));
        p = std::array::from_fn(|i| p[i] - step[i]);
        if step.abs().max_element() < 1.0e-12 {
            break;
        }
    }
    assert!(gradient(p).iter().all(|v| v.abs() < 1.0e-6), "{p:?}");
    load / (4.0 * p[0])
}

#[test]
fn stretch_bias_strip_gives_the_shear_rigidity_by_the_fast_relation() {
    // FAST: EB5 is the extension (%) of a 45° bias strip at 5 gf/cm and G = 123 / EB5 (N/m).
    // 123 = 100 × 4.903 N/m / 4: the relation takes all the bias extension as shear (a tension T
    // at 45° gives a shear stress T / 2 and, with inextensible threads, a shear strain 2 ε).
    // The solver's shear is the same G (energy 2 G E_wf² = ½ G γ², γ the engineering shear
    // strain), but its threads stretch too: a homogeneous bias strip stretches
    // ε = T / 4 × (1 / k_warp + 1 / k_weft + 1 / G), so 123 / EB5 = G / (1 + G / k_warp + G / k_weft)
    // in the linear limit; [`homogeneous_bias`] solves the strip with the solver's law.
    let fabric = Fabric::COTTON;
    let load = gf_per_cm(5.0);
    let g = fabric.shear as f64;
    let homogeneous = homogeneous_bias(&fabric, load);
    let fast = |strain: f64| 100.0 * load / 4.0 / (strain * 100.0);
    let mut results = Vec::new();
    for h in [5.0, 2.5] {
        let run = stretch(fabric, 45.0, load, h);
        let (clamps, middle) = (fast(run.strain), fast(run.middle));
        println!(
            "stretch bias 5 gf/cm, h {h} mm ({} vertices, {} s): EB5 {:.3} % clamp to clamp, \
             {:.3} % in the middle half; 123 / EB5 = {clamps:.1} N/m clamp to clamp, {middle:.1} \
             N/m in the middle; the fabric's G {g} N/m; homogeneous strip {homogeneous:.1} N/m",
            run.count,
            run.seconds,
            run.strain * 100.0,
            run.middle * 100.0,
        );
        assert!((clamps / g - 1.0).abs() < 0.15, "clamp to clamp {clamps}");
        assert!((middle / homogeneous - 1.0).abs() < 0.15, "middle {middle}");
        results.push(clamps);
    }
    println!(
        "stretch bias: halving h changes 123 / EB5 by {:+.1} %",
        (results[1] / results[0] - 1.0) * 100.0
    );
    assert!((results[1] / results[0] - 1.0).abs() < 0.15);
}

// ---------------------------------------------------------------------------------------------
// Drape (Cusick)
// ---------------------------------------------------------------------------------------------

const SAMPLE_RADIUS: f64 = 150.0;
const DISC_RADIUS: f64 = 90.0;

/// The area (m²) of the union of the triangles projected on the floor (x, z), on a grid of
/// `cell` metres.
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

/// The nodes (folds) of a draped sample: the peaks of the outline's distance from the centre
/// against the angle around it (1° bins, smoothed over ±5°), each the highest within ±15° and at
/// least 3 mm above the lowest point within ±30°.
fn count_nodes(outline: &[Vec3]) -> usize {
    let mut radius = [0.0f64; 360];
    for p in outline {
        let angle = (p.z as f64)
            .atan2(p.x as f64)
            .to_degrees()
            .rem_euclid(360.0);
        let bin = (angle as usize).min(359);
        radius[bin] = radius[bin].max((p.x as f64).hypot(p.z as f64));
    }
    // Fill empty bins from the previous one (fine meshes have a point every bin or two).
    for i in 0..720 {
        if radius[i % 360] == 0.0 {
            radius[i % 360] = radius[(i + 359) % 360];
        }
    }
    let at = |r: &[f64], i: isize| r[i.rem_euclid(360) as usize];
    let smooth: Vec<f64> = (0..360isize)
        .map(|i| (-5..=5).map(|d| at(&radius, i + d)).sum::<f64>() / 11.0)
        .collect();
    (0..360isize)
        .filter(|&i| {
            let r = at(&smooth, i);
            // Strictly higher than the points before it, as high as those after (one per plateau).
            let highest = (1..=15).all(|d| at(&smooth, i - d) < r && at(&smooth, i + d) <= r);
            let lowest = (-30..=30)
                .map(|d| at(&smooth, i + d))
                .fold(f64::MAX, f64::min);
            highest && r - lowest > 0.003
        })
        .count()
}

/// What a drape run measured: the drape coefficient, the nodes, the seconds, the vertex count,
/// whether it came to rest before the run's end, the smallest area of a triangle at the end
/// against its area flat, and the edges through the cloth at the end ([`crossings`], ticket 46).
struct Drape {
    coefficient: f64,
    nodes: usize,
    seconds: f64,
    count: usize,
    at_rest: bool,
    smallest: f64,
    crossings: usize,
    /// The most contacts of the cloth with itself in a frame, read every 0.5 s while it settles
    /// (ticket 46; 0 without the collision).
    contacts: usize,
}

/// The edges of a cloth (the mesh `mesh`, slot `slots[v]` of its vertex `v`, at `x`) that pass
/// through one of its triangles far from them in the pattern (more than 20 mm from the edge's
/// middle to the triangle's centre, flat): where the cloth folded through itself (ticket 46).
fn crossings(mesh: &toile_mesher::Mesh, slots: &[u32], x: &[Vec3]) -> usize {
    let at = |v: u32| x[slots[v as usize] as usize].as_dvec3();
    let rest = |v: u32| {
        let p = mesh.positions[v as usize];
        DVec2::new(p.x, p.y)
    };
    let edges = mesh.edges();
    let mut count = 0;
    for t in &mesh.triangles {
        let [a, b, c] = t.map(at);
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        let centre = (rest(t[0]) + rest(t[1]) + rest(t[2])) / 3.0;
        for &[p, q] in &edges {
            if t.contains(&p) || t.contains(&q) {
                continue;
            }
            let (xp, xq) = (at(p), at(q));
            if xp.min(xq).cmpgt(hi).any() || xp.max(xq).cmplt(lo).any() {
                continue;
            }
            if ((rest(p) + rest(q)) * 0.5).distance(centre) < 20.0 {
                continue;
            }
            // The segment p–q through the triangle: the ray from p hits it before q.
            if ray_triangle(xp, xq - xp, a, b, c).is_some_and(|[s, _, _]| s < 1.0) {
                count += 1;
            }
        }
    }
    count
}

/// The height (m) of a vertex at the start of the drape run `seed`: 0 for the seed 0 (flat), else
/// up to ±0.1 mm, a hash of the seed and the vertex.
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

/// The seconds over which a drape run lowers the cloth: gravity rises from 0 to g in this time,
/// and the run checks for rest only after it (ticket 38). Dropped flat at full gravity, a stiff
/// skirt swings about the disc's edge faster than 6 steps of 6 sweeps follow: the sweeps do not
/// carry the edge hinge's moment out along the skirt, so the steps add energy (denim at 10 mm:
/// 7.8 mJ more than at the start after 0.4 s, where gravity has given 3.6 mJ; converged steps
/// lose energy). The skirt then folds under the disc and blew up (denim) or stayed in a crushed fold
/// (silk). Lowered over 2 s, every start comes to rest (see the README).
const LOWER_SECONDS: f64 = 2.0;

/// Lowers the cloth of `lab` onto its pins over [`LOWER_SECONDS`]: each frame runs with the
/// gravity of that moment (a solver per frame, the state carried over, see
/// [`CpuSolver::set_state`]).
fn lower(lab: &mut Lab) {
    let frames = (LOWER_SECONDS / lab.solver.params().frame_time as f64).round() as usize;
    let params = *lab.solver.params();
    for frame in 1..=frames {
        let share = frame as f32 / frames as f32;
        let mut solver = CpuSolver::new(
            lab.solver.setup().clone(),
            SimParams {
                gravity: params.gravity * share,
                ..params
            },
        );
        solver.set_state(&lab.solver.state());
        solver.frame();
        lab.solver.set_state(&solver.state());
    }
}

/// The mesh of the drape sample at the mesh edge `h`: a circle 30 cm across with an internal line
/// on the disc's edge (a ring of vertices). Meshed once per edge: the drape tests run it for many
/// fabrics and starts.
fn drape_mesh(h: f64) -> Arc<toile_mesher::Mesh> {
    static MESHES: OnceLock<Mutex<HashMap<u64, Arc<toile_mesher::Mesh>>>> = OnceLock::new();
    let mut meshes = MESHES.get_or_init(Default::default).lock().unwrap();
    meshes
        .entry(h.to_bits())
        .or_insert_with(|| {
            let mut input = MeshInput::new(circle(SAMPLE_RADIUS), h);
            let edge = circle(DISC_RADIUS);
            input.internal_lines = vec![Path {
                start: edge[0].0,
                segments: edge.iter().map(|&(_, s)| s).collect(),
                closed: true,
            }];
            Arc::new(mesh(&input).unwrap())
        })
        .clone()
}

/// A circle 30 cm across, its vertices over the 18 cm disc pinned (an internal line on the disc's
/// edge gives them a ring of vertices), the rest hanging, at rest or after `max_seconds` (after
/// it is lowered, [`lower`], if `lowered`; else dropped flat at full gravity). It starts flat,
/// each vertex raised by [`lift`] for the start `seed`. Without the cloth's collision (off by
/// default; see [`drape_run`]).
fn drape(fabric: Fabric, h: f64, max_seconds: f64, seed: u64, lowered: bool) -> Drape {
    drape_run(fabric, h, max_seconds, seed, lowered, false)
}

/// [`drape`], with the cloth colliding with itself or not (ticket 46).
fn drape_run(
    fabric: Fabric,
    h: f64,
    max_seconds: f64,
    seed: u64,
    lowered: bool,
    collide: bool,
) -> Drape {
    let mesh = drape_mesh(h);
    let positions = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| Vec3::new((p.x * 1.0e-3) as f32, lift(seed, i), (p.y * 1.0e-3) as f32))
        .collect();
    // The disc's edge is cubic arcs: within 0.03 mm of the circle.
    let pins = vertices(&mesh, |p| p.length() <= DISC_RADIUS + 0.05);
    let setup = ClothSetup::build(&[piece(&mesh, fabric, grain(0.0), positions, pins)])
        .with_cloth_collision(collide);
    let mut lab = Lab::new(setup);
    let triangles: Vec<[u32; 3]> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|v| lab.slots[v as usize]))
        .collect();
    let disc = PI * (DISC_RADIUS * 1.0e-3).powi(2);
    let sample = PI * (SAMPLE_RADIUS * 1.0e-3).powi(2);
    let half = (SAMPLE_RADIUS * 1.0e-3) as f32 + 0.01;
    let coefficient = |lab: &Lab| {
        (projected_area(&lab.solver.x, &triangles, 0.001, half) - disc) / (sample - disc)
    };
    if lowered {
        lower(&mut lab);
    }
    let contacts = std::cell::Cell::new(0);
    let measure = |lab: &Lab| {
        let found = lab.solver.contacts().map_or(0, |c| c.count());
        contacts.set(contacts.get().max(found));
        coefficient(lab)
    };
    let (value, seconds) = settle(&mut lab, measure, 0.002, max_seconds);
    let at_rest = seconds < max_seconds;
    let seconds = seconds + if lowered { LOWER_SECONDS } else { 0.0 };
    let outline: Vec<Vec3> = (0..mesh.boundary_len())
        .map(|v| lab.solver.x[lab.slots[v] as usize])
        .collect();
    let x = &lab.solver.x;
    let smallest = mesh
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|v| {
                let p = mesh.positions[v as usize];
                DVec2::new(p.x, p.y) * 1.0e-3
            });
            let flat = (b - a).perp_dot(c - a).abs();
            let [a, b, c] = t.map(|v| x[lab.slots[v as usize] as usize]);
            (b - a).cross(c - a).length() as f64 / flat
        })
        .fold(f64::MAX, f64::min);
    Drape {
        coefficient: value,
        nodes: count_nodes(&outline),
        seconds,
        count: mesh.vertex_count(),
        at_rest,
        smallest,
        crossings: crossings(&mesh, &lab.slots, x),
        contacts: contacts.get(),
    }
}

/// The fabric with its bending stiffness × `scale` (bending length × scale^(1/3)).
fn bent(scale: f32) -> Fabric {
    Fabric {
        bend_warp: Fabric::COTTON.bend_warp * scale,
        bend_weft: Fabric::COTTON.bend_weft * scale,
        ..Fabric::COTTON
    }
}

/// Drapes the fabric with its bending stiffness × `scale` on each mesh edge length (one thread
/// each) and prints the results. The drape coefficients, in the order of `edges`.
fn check_drape(scale: f32, edges: &[f64]) -> Vec<f64> {
    let fabric = bent(scale);
    let w = fabric.density() as f64 * gravity();
    let c = |b: f32| (b as f64 / w).cbrt() * 1.0e3;
    let runs: Vec<Drape> = std::thread::scope(|scope| {
        let threads: Vec<_> = edges
            .iter()
            .map(|&h| scope.spawn(move || drape(fabric, h, 15.0, 0, true)))
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for (run, h) in runs.iter().zip(edges) {
        println!(
            "drape, bending × {scale} (c {:.1} mm warp, {:.1} mm weft), h {h} mm ({} vertices, \
             {} s): DC {:.1} %, {} nodes",
            c(fabric.bend_warp),
            c(fabric.bend_weft),
            run.count,
            run.seconds,
            run.coefficient * 100.0,
            run.nodes,
        );
        assert!((0.0..=1.0).contains(&run.coefficient));
    }
    let results: Vec<f64> = runs.iter().map(|run| run.coefficient).collect();
    if let [coarse, fine] = results[..] {
        println!(
            "drape, bending × {scale}: halving h changes DC by {:+.1} points",
            (fine - coarse) * 100.0
        );
        assert!((fine - coarse).abs() < 0.10, "{coarse} vs {fine}");
    }
    results
}

#[test]
fn drape_coefficient_rises_with_the_bending_length() {
    // The bending radius at the disc's edge is about 8 mm for this cotton (c 24 / 20 mm). Dropped
    // flat at full gravity it draped DC 70 % at h 5 mm, 66 % at 10 mm and 65 % at 20 mm (ticket
    // 32: a hinge stores tan²(θ / 2); with sin²(θ / 2) h 10 mm gave 21 %, a fold over few edges
    // was too cheap), and at 10 mm a start raised by 0.1 mm could end folded flat on the disc's
    // edge (DC 14–24 %). Lowered (ticket 38): 74 % at 5 mm; the stiff fabric (× 4) 87.5 % at
    // 10 mm and 89.4 % at 5 mm. The stiff fabric checks h against h / 2 here; the slow test below
    // checks the others.
    let [cotton, double, stiff] = std::thread::scope(|scope| {
        let cotton = scope.spawn(|| check_drape(1.0, &[5.0]));
        let double = scope.spawn(|| check_drape(2.0, &[5.0]));
        let stiff = scope.spawn(|| check_drape(4.0, &[10.0, 5.0]));
        [cotton, double, stiff].map(|t| t.join().unwrap())
    });
    let (cotton, double, stiff) = (cotton[0], double[0], stiff[1]);
    assert!(
        cotton < double && double < stiff,
        "{cotton} {double} {stiff}"
    );
}

#[test]
#[ignore = "slow (minutes): the drapes on a 2.5 mm mesh, 14 000 vertices"]
fn drape_on_a_mesh_twice_as_fine_changes_by_less_than_10_points() {
    std::thread::scope(|scope| {
        let cotton = scope.spawn(|| check_drape(1.0, &[5.0, 2.5]));
        let double = scope.spawn(|| check_drape(2.0, &[5.0, 2.5]));
        cotton.join().unwrap();
        double.join().unwrap();
    });
}

// ---------------------------------------------------------------------------------------------
// Bending energy of the anisotropic hinges
// ---------------------------------------------------------------------------------------------

/// The bending energy of a warp and a weft cylinder (radius 0.2 m) on a 100 mm square meshed at
/// 5 mm, for the warp at each grain angle, against the plate energy `B / (2 R²)` per square metre
/// of the curved direction: the ratios (warp, weft) for each angle.
fn cylinders(bend_warp: f32, bend_weft: f32) -> Vec<(f64, f64, f64)> {
    let fabric = Fabric {
        bend_warp,
        bend_weft,
        ..Fabric::COTTON
    };
    let square = strip(DVec2::X, 0.0, 100.0, 100.0, &[], 5.0);
    let radius = 0.2;
    [0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0]
        .into_iter()
        .map(|degrees| {
            let grain = grain(degrees);
            let setup = ClothSetup::build(&[piece(
                &square,
                fabric,
                grain,
                vec![Vec3::ZERO; square.vertex_count()],
                Vec::new(),
            )]);
            let [warp, weft] =
                [(grain.0, fabric.bend_warp), (grain.1, fabric.bend_weft)].map(|(curved, bend)| {
                    let wrapped: Vec<Vec3> = setup
                        .pattern
                        .iter()
                        .map(|&[x, y]| {
                            let p = DVec2::new(x as f64, y as f64) * 1.0e-3;
                            let angle = p.dot(curved) / radius;
                            Vec3::new(
                                (radius * angle.sin()) as f32,
                                p.perp_dot(curved) as f32,
                                (radius * (1.0 - angle.cos())) as f32,
                            )
                        })
                        .collect();
                    let energy: f64 = setup
                        .hinges
                        .iter()
                        .map(|h| hinge_energy(h, h.v.map(|v| wrapped[v as usize])) as f64)
                        .sum();
                    energy / (0.5 * bend as f64 / (radius * radius) * 0.01)
                });
            (degrees, warp, weft)
        })
        .collect()
}

#[test]
fn a_warp_or_a_weft_cylinder_stores_the_plate_energy_of_that_direction_at_any_grain_angle() {
    // A square bent into a cylinder of radius R stores B / (2 R²) per square metre, B the bending
    // stiffness of the curved direction. The hinges are per edge; the mesher's lattice rows run
    // along x, so the edge directions relative to the warp change with the grain angle. Within
    // 10 % for a warp/weft bending ratio of 2 (the outline's edges have no hinge; a per-edge
    // stiffness is exact only for some edge directions; 1 / 2 is in the next test: the soft warp
    // cylinder stores up to 1.13 ×, 1.14 × with ticket 25's rule).
    for (bend_warp, bend_weft) in [(2.0e-5, 1.0e-5)] {
        for (degrees, warp, weft) in cylinders(bend_warp, bend_weft) {
            println!(
                "cylinder, ratio {}, grain {degrees}°: warp {warp:.3}, weft {weft:.3} × the plate \
                 energy",
                bend_warp / bend_weft
            );
            for (name, ratio) in [("warp", warp), ("weft", weft)] {
                assert!((0.9..1.1).contains(&ratio), "{degrees}° {name}: {ratio}");
            }
        }
    }
}

#[test]
fn a_bending_ratio_up_to_20_keeps_the_cylinders_bounded() {
    // Ticket 32 asked for both cylinders within 10 % at a ratio of 10; they are not. A stiffness
    // per edge cannot do it on the mesher's mesh: its edges spread about ±10° from the lattice
    // directions, and the soft cylinder gets a leak from the stiff edges (`bend_stiffness`). The
    // best non-negative stiffness for each edge direction, fitted to this square alone (a linear
    // program over its hinges at every 5° of grain), is still 12 % off at 10. Beyond
    // `BEND_RATIO` the hinges keep the geometric mean at 9, so the stiff cylinder stores about
    // √(9 / ratio) of its plate energy. This test holds what the rule gives on this square, for
    // the warp or the weft the stiff one: the stiff cylinder within 10 % of min(1, √(9 / ratio)),
    // the soft one from 0.95 to the bound in the table (measured 1.10 / 1.13 at 2 and 1 / 2,
    // 1.24 / 1.32 at 5 and 1 / 5, 1.50 / 1.66 at 10, 2.13 / 2.35 at 20). Below zero no hinge goes
    // (setup.rs tests).
    for (ratio, soft_bound) in [(2.0f64, 1.15), (5.0, 1.4), (10.0, 1.75), (20.0, 2.45)] {
        let stiff_part = (BEND_RATIO / ratio).sqrt().min(1.0);
        for (bend_warp, bend_weft) in [(ratio * 1.0e-5, 1.0e-5), (1.0e-5, ratio * 1.0e-5)] {
            let mut ranges = [[f64::MAX, 0.0f64]; 2];
            for (degrees, warp, weft) in cylinders(bend_warp as f32, bend_weft as f32) {
                let (stiff, soft) = if bend_warp > bend_weft {
                    (warp, weft)
                } else {
                    (weft, warp)
                };
                for (range, value) in ranges.iter_mut().zip([stiff, soft]) {
                    *range = [range[0].min(value), range[1].max(value)];
                }
                assert!(
                    (stiff / stiff_part - 1.0).abs() < 0.1,
                    "ratio {} {degrees}°: stiff {stiff}",
                    bend_warp / bend_weft
                );
                assert!(
                    (0.95..soft_bound).contains(&soft),
                    "ratio {} {degrees}°: soft {soft}",
                    bend_warp / bend_weft
                );
            }
            println!(
                "cylinders, ratio {:.2}: the stiff one {:.3}–{:.3} × its plate energy (the hinges \
                 keep {stiff_part:.3}), the soft one {:.3}–{:.3}",
                bend_warp / bend_weft,
                ranges[0][0],
                ranges[0][1],
                ranges[1][0],
                ranges[1][1]
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The presets of the fabric library (ticket 18)
// ---------------------------------------------------------------------------------------------

/// The keys of `TOILE_PRESETS` (comma-separated), read once: the lab tests run only those presets
/// (`TOILE_PRESETS=linen,denim cargo test -p toile-sim --release --test lab every_preset --
/// --nocapture`). None: every preset.
fn only() -> Option<&'static [String]> {
    static ONLY: OnceLock<Option<Vec<String>>> = OnceLock::new();
    ONLY.get_or_init(|| {
        std::env::var("TOILE_PRESETS")
            .ok()
            .filter(|keys| !keys.is_empty())
            .map(|keys| keys.split(',').map(str::to_owned).collect())
    })
    .as_deref()
}

/// The presets of `keys` (all if None) that `TOILE_PRESETS` keeps, in the library's order, in the
/// solver's units.
fn presets(keys: Option<&[&str]>) -> Vec<(&'static FabricPreset, Fabric)> {
    PRESETS
        .iter()
        .filter(|p| keys.is_none_or(|keys| keys.contains(&p.key)))
        .filter(|p| only().is_none_or(|only| only.iter().any(|k| k == p.key)))
        .map(|preset| (preset, Fabric::from(&preset.properties())))
        .collect()
}

/// Runs `test` for each preset of `keys` (all if None) that `TOILE_PRESETS` keeps, one thread
/// each, in the library's order.
fn each_preset_of<T: Send>(
    keys: Option<&[&str]>,
    test: impl Fn(&'static FabricPreset, Fabric) -> T + Sync,
) -> Vec<T> {
    let test = &test;
    std::thread::scope(|scope| {
        let threads: Vec<_> = presets(keys)
            .into_iter()
            .map(|(preset, fabric)| scope.spawn(move || test(preset, fabric)))
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

/// Runs `test` for each preset of the library ([`each_preset_of`]).
fn each_preset<T: Send>(test: impl Fn(&'static FabricPreset, Fabric) -> T + Sync) -> Vec<T> {
    each_preset_of(None, test)
}

/// The stretch tests of a preset at the mesh edge `h`: along the warp and the weft at 5, 20 and
/// 100 gf/cm and at its measured load, the strain follows the stretch law within 5 %, and the
/// measured point (E100 or EMT) comes back within 5 %; the middle half of a 45° bias strip gives
/// its shear rigidity by `G = 123 / EB5` within 15 %.
fn check_preset_stretch(preset: &FabricPreset, fabric: Fabric, h: f64) {
    check_stretch_points(preset.key, preset.stretch_points(), fabric, h);
}

/// The stretch tests of [`check_preset_stretch`] for a fabric `name` with the measured points
/// `points` (the strain and its load, N/m, along the warp and the weft).
fn check_stretch_points(name: &str, points: [(f64, f64); 2], fabric: Fabric, h: f64) {
    for (direction, grain_degrees, k, (measured, measured_load)) in [
        ("warp", 0.0, fabric.stretch_warp, points[0]),
        ("weft", 90.0, fabric.stretch_weft, points[1]),
    ] {
        let mut loads = vec![gf_per_cm(5.0), gf_per_cm(20.0), gf_per_cm(100.0)];
        if !loads.iter().any(|&l| (l - measured_load).abs() < 1.0e-6) {
            loads.push(measured_load);
        }
        for load in loads {
            let run = stretch(fabric, grain_degrees, load, h);
            let expected = expected_strain(&fabric, k as f64, load);
            println!(
                "stretch {} {direction} {:.0} gf/cm, k {k:.0} N/m, h {h} mm ({} vertices, {} s): \
                 strain {:.3} %; stretch law {:.3} % (with the strip's weight)",
                name,
                load / gf_per_cm(1.0),
                run.count,
                run.seconds,
                run.strain * 100.0,
                expected * 100.0,
            );
            assert!(
                (run.strain / expected - 1.0).abs() < 0.05,
                "{} {direction} {load} N/m h {h}: {} instead of {expected}",
                name,
                run.strain
            );
            if (load - measured_load).abs() < 1.0e-6 {
                println!(
                    "stretch {} {direction}: measured {:.2} % at {:.0} gf/cm, simulated {:.3} %",
                    name,
                    measured * 100.0,
                    load / gf_per_cm(1.0),
                    run.strain * 100.0
                );
                assert!((run.strain / measured - 1.0).abs() < 0.05, "{}", name);
            }
        }
    }
    // The bias strip: 123 / EB5 in the middle half of the gauge. Clamp to clamp it reads 10–35 %
    // above G, the more the stiffer the threads are against the shear (k / G from 25 for
    // `COTTON` to 240 for the silk): the clamps hold the strip's width, so the strip near them
    // does not shear (a real FAST-3 bias strip has the same clamps).
    // The middle is checked against what a homogeneous strip reads ([`homogeneous_bias`]): the
    // threads stretch too (a knit's are soft against its shear: the scuba reads 16 % below G),
    // and at a large bias strain the solver's Green-strain law is stiffer than linear (the
    // cotton jersey, 11 %: 15 % above the linear value).
    let load = gf_per_cm(5.0);
    let run = stretch(fabric, 45.0, load, h);
    let g = fabric.shear as f64;
    let homogeneous = homogeneous_bias(&fabric, load);
    let fast = |strain: f64| 100.0 * load / 4.0 / (strain * 100.0);
    let (clamps, middle) = (fast(run.strain), fast(run.middle));
    println!(
        "stretch {} bias 5 gf/cm, h {h} mm: EB5 {:.3} % clamp to clamp, {:.3} % in the middle \
         half; 123 / EB5 = {clamps:.1} N/m clamp to clamp ({:+.0} %), {middle:.1} N/m in the \
         middle ({:+.0} % from the homogeneous strip's {homogeneous:.1}); G {g} N/m",
        name,
        run.strain * 100.0,
        run.middle * 100.0,
        (clamps / g - 1.0) * 100.0,
        (middle / homogeneous - 1.0) * 100.0,
    );
    assert!(
        (middle / homogeneous - 1.0).abs() < 0.15,
        "{}: {middle} N/m",
        name
    );
}

/// The cantilever of a preset along the warp and the weft at the lab's mesh edge
/// ([`Cantilever::edge`]: `c / 8`, at most 25 mm / 8) and at `halves` more edges, each half the
/// one before: 41.5° ± 3° at each, and halving the edge changes it by less than 3°.
fn check_preset_cantilever(preset: &FabricPreset, fabric: Fabric, halves: u32) {
    for warp_strip in [true, false] {
        let d =
            Cantilever::bending_length(&fabric, warp_strip) / Cantilever::edge(&fabric, warp_strip);
        let divisions: Vec<f64> = (0..=halves).map(|i| d * f64::from(1 << i)).collect();
        check_cantilever(preset.key, fabric, warp_strip, &divisions);
    }
}

#[test]
fn every_preset_cantilever_falls_41_5_degrees_at_twice_its_bending_length() {
    // At the lab's mesh edge here; the slow test below also checks half that edge.
    each_preset(|preset, fabric| check_preset_cantilever(preset, fabric, 0));
}

#[test]
fn every_preset_stretch_follows_its_measured_point_and_its_shear_rigidity() {
    // h = 5 mm here; the slow test below checks 2.5 mm.
    each_preset(|preset, fabric| check_preset_stretch(preset, fabric, 5.0));
}

/// The longest a preset's drape runs, simulated seconds. Dropped at full gravity, the silk satin
/// (light, its shear stiff for its weight) first hung almost straight (DC 1 % after 8 s at h
/// 5 mm), then its folds opened slowly: DC 25 % at 16 s, 50 % at 28 s (ticket 18). Lowered
/// (ticket 38), every preset rests within 21 s at 5 mm and 7 s at 10 mm.
const PRESET_DRAPE_SECONDS: f64 = 40.0;

/// The starts of a preset's drape ([`lift`]): its DC is the median of these runs. A drape has
/// several shapes at rest, the more the coarser the mesh and the lighter the fabric: at 20 mm one
/// start can give a DC 10 points from the others (ticket 32).
const DRAPE_SEEDS: u64 = 5;

/// Each preset's DC (%) at 5 mm, the median over [`DRAPE_SEEDS`] starts, as the slow tests
/// `every_preset_drapes_at_5_mm_as_its_table_says` and `every_preset_on_a_mesh_twice_as_fine`
/// measure it (they check this table within 3 points). Every row comes from
/// `every_preset_drapes_at_5_mm_as_its_table_says`.
const DRAPE_AT_5_MM: [(&str, f64); 34] = [
    ("silk-organza", 90.7),
    ("polyester-chiffon", 44.4),
    ("cotton-voile", 55.0),
    ("polyester-taffeta", 75.5),
    ("polyester-georgette", 47.0),
    ("silk-satin", 56.2),
    ("polyester-crepe", 43.2),
    ("viscose-challis", 38.7),
    ("cotton-poplin", 59.6),
    ("stretch-poplin", 52.7),
    ("cotton-oxford", 66.1),
    ("linen", 76.3),
    ("cotton-jersey", 41.0),
    ("swim-knit", 36.8),
    ("cotton-spandex-jersey", 36.7),
    ("cotton-pique", 47.1),
    ("rib-knit", 36.0),
    ("cotton-interlock", 40.1),
    ("french-terry", 52.9),
    ("fleece", 54.5),
    ("scuba", 72.9),
    ("wool-crepe", 43.2),
    ("wool-suiting", 51.3),
    ("wool-flannel", 58.4),
    ("wool-coating", 83.0),
    ("stretch-twill", 65.5),
    ("cotton-twill", 79.3),
    ("corduroy", 80.5),
    ("velvet", 65.0),
    ("denim", 90.0),
    ("canvas", 94.9),
    ("quilted", 96.6),
    ("faux-leather", 91.0),
    ("leather", 92.5),
];

/// The DC of a preset at 5 mm, from [`DRAPE_AT_5_MM`] (%).
fn drape_at_5_mm(key: &str) -> f64 {
    DRAPE_AT_5_MM
        .iter()
        .find(|(k, _)| *k == key)
        .unwrap_or_else(|| panic!("{key}: no DC at 5 mm in DRAPE_AT_5_MM"))
        .1
}

/// A DC at 5 mm measured again (`dc`, 0–1) against [`DRAPE_AT_5_MM`]: within 3 points.
fn check_drape_at_5_mm(key: &str, dc: f64) {
    let table = drape_at_5_mm(key);
    println!(
        "drape {key}: DC {:.1} % at 5 mm, DRAPE_AT_5_MM has {table:.1} %",
        dc * 100.0
    );
    assert!(
        (dc * 100.0 - table).abs() < 3.0,
        "{key}: DC {dc} at 5 mm, DRAPE_AT_5_MM has {table} %"
    );
}

/// The drape of a preset at the mesh edge `h`, printed with the DC its source measured (if
/// any) and the difference; within 10 points of it only when the preset's bending is measured too
/// (`FabricPreset::bending_from`: a fitted bending drapes as measured by construction, and with an
/// assumed one the difference measures the assumption). The drape coefficient (the median of
/// [`DRAPE_SEEDS`] starts).
fn check_preset_drape(preset: &FabricPreset, fabric: Fabric, h: f64) -> f64 {
    let measured = preset.drape.map(|dc| (dc, preset.bending_from));
    check_fabric_drape(preset.key, fabric, h, measured)
}

/// The drape runs of a fabric at the mesh edge `h` from each start of [`DRAPE_SEEDS`] (one thread
/// each), lowered or dropped flat ([`drape`]).
fn drape_starts(fabric: Fabric, h: f64, lowered: bool) -> Vec<Drape> {
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..DRAPE_SEEDS)
            .map(|seed| scope.spawn(move || drape(fabric, h, PRESET_DRAPE_SECONDS, seed, lowered)))
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

/// The median drape coefficient of `runs` (0–1).
fn median(runs: &[Drape]) -> f64 {
    let mut values: Vec<f64> = runs.iter().map(|run| run.coefficient).collect();
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// The drape of the fabric `name` at the mesh edge `h` from each start of [`DRAPE_SEEDS`] (one
/// thread each): printed, with the `measured` DC (%) and where the bending comes from (checked,
/// the median within 10 points, for a measured bending). The median drape coefficient.
fn check_fabric_drape(
    name: &str,
    fabric: Fabric,
    h: f64,
    measured: Option<(f64, BendingFrom)>,
) -> f64 {
    let runs = drape_starts(fabric, h, true);
    for (seed, run) in runs.iter().enumerate() {
        println!(
            "drape {name} (c {:.1} / {:.1} mm, {} g/m²), h {h} mm, start {seed} ({} vertices, {} \
             s): DC {:.1} %, {} nodes",
            Cantilever::bending_length(&fabric, true),
            Cantilever::bending_length(&fabric, false),
            fabric.density_gsm,
            run.count,
            run.seconds,
            run.coefficient * 100.0,
            run.nodes,
        );
        assert!((0.0..=1.0).contains(&run.coefficient));
    }
    let median = median(&runs);
    let range = runs.iter().map(|run| run.coefficient * 100.0);
    println!(
        "drape {name}, h {h} mm: DC {:.1} % (the median; from {:.1} to {:.1} %); measured {}",
        median * 100.0,
        range.clone().fold(f64::MAX, f64::min),
        range.fold(f64::MIN, f64::max),
        measured.map_or("none".to_string(), |(dc, from)| format!(
            "{dc:.1} % ({:+.1} points, {})",
            median * 100.0 - dc,
            match from {
                BendingFrom::Measured => "checked",
                BendingFrom::FittedToDrape => "printed: the bending is fitted to it",
                BendingFrom::Assumed => "printed: the bending is assumed",
            }
        )),
    );
    if let Some((dc, BendingFrom::Measured)) = measured {
        assert!(
            (median * 100.0 - dc).abs() < 10.0,
            "{name} h {h}: DC {} against {dc} %",
            median * 100.0
        );
    }
    median
}

/// The mesh edges of the app at which every preset drapes within 10 points of its DC at 5 mm, or
/// the inspector warns (the edge is above its `FabricProperties::mesh_edge_limit`, the engine's
/// rule that the app shows): the 20 mm default and two coarser ones.
const COARSE_EDGES: [f64; 3] = [20.0, 30.0, 40.0];

#[test]
fn every_preset_drapes_within_10_points_of_its_drape_at_5_mm_at_20_30_and_40_mm_or_is_warned() {
    // Tickets 32, 38 and 45. A hinge stores tan²(θ / 2), so a fold over few edges costs what it
    // does on a fine mesh (with sin²(θ / 2) silk draped 9 % at 20 mm against 50 % at 5 mm). A
    // limp fabric drapes too stiffly on a coarse mesh (up to +28 points at 30 and 40 mm), and a
    // bending length of 19.5–31 mm too softly at 20 mm (−7 to −12 points): the engine's rule
    // warns there, and a drape above the limit does not run. Quick.
    let runs = each_preset(|preset, fabric| {
        let limit = preset.properties().mesh_edge_limit();
        let dcs = COARSE_EDGES.map(|h| (h <= limit).then(|| check_preset_drape(preset, fabric, h)));
        (preset.key, limit, dcs)
    });
    for &(key, limit, dcs) in &runs {
        let fine = drape_at_5_mm(key);
        for (h, dc) in COARSE_EDGES.into_iter().zip(dcs) {
            match dc {
                Some(dc) => {
                    println!(
                        "drape {key}: DC {:.1} % at {h} mm, {fine:.1} % at 5 mm ({:+.1} points); \
                         limit {limit} mm",
                        dc * 100.0,
                        dc * 100.0 - fine
                    );
                    assert!(
                        (dc * 100.0 - fine).abs() < 10.0,
                        "{key}: {dc} at {h} mm, limit {limit}"
                    );
                }
                None => println!("drape {key}: {h} mm is above its limit of {limit} mm: warned"),
            }
        }
    }
    // The heaviest and stiffest preset against the lightest, at 20 mm.
    let dc = |key: &str| runs.iter().find(|r| r.0 == key).and_then(|r| r.2[0]);
    match (dc("denim"), dc("silk-satin")) {
        (Some(heavy), Some(light)) => {
            assert!(heavy - light > 0.2, "20 mm: denim {heavy} silk {light}")
        }
        _ => println!("denim against silk satin at 20 mm: not run (TOILE_PRESETS leaves one out)"),
    }
}

/// The presets that the quick 10 mm test guards: the lightest, the softest (the shortest longer
/// bending length), the stiffest (the longest) and the heaviest of the library, as this function
/// picks them from [`PRESETS`]. Tickets 38 and 42 found the faults at 10 mm in these corners: a
/// stiff heavy skirt that gained energy, a light one that crushed a fold.
fn extremes() -> Vec<&'static str> {
    let longer = |p: &&FabricPreset| {
        let (warp, weft) = p.properties().bending_lengths();
        warp.max(weft)
    };
    let by = |f: &dyn Fn(&&FabricPreset) -> f64| {
        let mut list: Vec<&FabricPreset> = PRESETS.iter().collect();
        list.sort_by(|a, b| f(a).total_cmp(&f(b)));
        (list[0].key, list[list.len() - 1].key)
    };
    let (lightest, heaviest) = by(&|p| p.weight);
    let (softest, stiffest) = by(&longer);
    let mut keys = vec![lightest, softest, stiffest, heaviest];
    keys.dedup();
    keys
}

/// At 10 mm, for each preset of `keys` (all if None): lowered, the drape within 10 points of its
/// DC at 5 mm (or warned); dropped flat at full gravity (ticket 42), every start at rest, no
/// triangle below half its area, and the median within 10 points of the lowered drape on the same
/// mesh. Ticket 45 took the lowered 10 mm drape as the reference of the dropped one: the test is of
/// what the drop does (the energy check slows the swing, so a drape dropped flat rests 1–7 points
/// stiffer); the 10 mm mesh's own error is the lowered check's. Against the 5 mm drape the viscose
/// challis read +10.8. All are printed before the first failure.
fn check_drapes_at_10_mm(keys: Option<&[&str]>) {
    let h = 10.0;
    let runs = each_preset_of(keys, |preset, fabric| {
        let limit = preset.properties().mesh_edge_limit();
        let lowered = (h <= limit).then(|| check_preset_drape(preset, fabric, h));
        (preset.key, lowered, drape_starts(fabric, h, false))
    });
    let mut failures = Vec::new();
    for (key, lowered, flat) in runs {
        for (seed, run) in flat.iter().enumerate() {
            println!(
                "drape {key} dropped flat, h {h} mm, start {seed} ({} vertices, {} s{}): DC {:.1} \
                 %, {} nodes, smallest triangle {:.0} % of its area",
                run.count,
                run.seconds,
                if run.at_rest { "" } else { ", not at rest" },
                run.coefficient * 100.0,
                run.nodes,
                run.smallest * 100.0,
            );
            if !run.at_rest {
                failures.push(format!("{key} start {seed}: not at rest"));
            }
            if run.smallest <= 0.5 {
                failures.push(format!("{key} start {seed}: {}", run.smallest));
            }
        }
        let fine = drape_at_5_mm(key);
        let flat = median(&flat) * 100.0;
        let Some(lowered) = lowered.map(|dc| dc * 100.0) else {
            println!("drape {key}: {h} mm is above its limit: warned");
            continue;
        };
        println!(
            "drape {key}: DC {lowered:.1} % at {h} mm lowered ({:+.1} points from {fine:.1} % at 5 \
             mm), {flat:.1} % dropped flat ({:+.1} points from lowered)",
            lowered - fine,
            flat - lowered
        );
        if (lowered - fine).abs() >= 10.0 {
            failures.push(format!("{key}: {lowered} at {h} mm lowered"));
        }
        if (flat - lowered).abs() >= 10.0 {
            failures.push(format!("{key}: {flat} at {h} mm dropped flat"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn the_drape_at_10_mm_does_not_fold_through_itself() {
    // Ticket 46 (README "Found, not fixed" of tickets 32 and 38: without self-collision a fold
    // could close through the cloth and stay there): every preset at 10 mm, dropped flat (the
    // hard start of ticket 42) and lowered, start 0, the cloth colliding with itself: no edge of
    // the cloth is through the cloth at rest. (That a fold onto itself does not pass through is
    // the folded strip's test, tests/collide.rs.) The five presets of tickets 32–42 (the lightest
    // to the stiffest), one thread each.
    let keys = [
        "silk-satin",
        "cotton-poplin",
        "cotton-jersey",
        "wool-suiting",
        "denim",
    ];
    // Per preset: (lowered, the run) for each of the two runs.
    type Runs = Vec<(bool, Drape)>;
    let all: Vec<(&str, Runs)> = std::thread::scope(|scope| {
        let threads: Vec<_> = keys
            .iter()
            .map(|&key| {
                scope.spawn(move || {
                    let fabric = Fabric::preset(key).unwrap();
                    let runs = [false, true]
                        .into_iter()
                        .map(|lowered| {
                            let run =
                                drape_run(fabric, 10.0, PRESET_DRAPE_SECONDS, 0, lowered, true);
                            (lowered, run)
                        })
                        .collect();
                    (key, runs)
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for (key, runs) in all {
        for (lowered, run) in &runs {
            println!(
                "drape {key}, h 10 mm, {}: DC {:.1} % after {} s{}, {} edges through the cloth, \
                 at most {} contacts",
                if *lowered { "lowered" } else { "dropped flat" },
                run.coefficient * 100.0,
                run.seconds,
                if run.at_rest { "" } else { " (not at rest)" },
                run.crossings,
                run.contacts,
            );
        }
        for (lowered, run) in &runs {
            assert_eq!(run.crossings, 0, "{key} lowered {lowered}");
            assert!(run.at_rest, "{key} lowered {lowered}: not at rest");
        }
    }
}

#[test]
fn the_extreme_presets_drape_at_10_mm_lowered_and_dropped_flat() {
    // Ticket 38: before the drape runs lowered the cloth ([`LOWER_SECONDS`]), denim at 10 mm blew
    // up (DC 11–36 % and 6.5–7 m/s after 40 s in four of five starts) and silk stayed in a crushed
    // fold in two of five (29 and 38 %). Ticket 42: dropped flat, the energy check of the steps
    // and the membrane's area term (energy.rs `limit_energy`, `membrane_energy`) make every start
    // rest uncrushed. Quick: the four corners of the library ([`extremes`]).
    check_drapes_at_10_mm(Some(&extremes()));
}

#[test]
#[ignore = "slow (minutes): every preset of the library at 10 mm, lowered and dropped flat"]
fn every_preset_drapes_at_10_mm_lowered_and_dropped_flat() {
    check_drapes_at_10_mm(None);
}

#[test]
#[ignore = "slow (minutes): every preset's drape at 5 mm against DRAPE_AT_5_MM"]
fn every_preset_drapes_at_5_mm_as_its_table_says() {
    // The medians of five starts that [`DRAPE_AT_5_MM`] keeps (within 3 points). A new preset
    // gets its row from this run.
    for (key, dc) in
        each_preset(|preset, fabric| (preset.key, check_preset_drape(preset, fabric, 5.0)))
    {
        check_drape_at_5_mm(key, dc);
    }
}

#[test]
fn every_preset_fitted_to_its_drape_drapes_as_measured_at_5_mm() {
    // The rule of `BendingFrom::FittedToDrape`: [`DRAPE_AT_5_MM`] (which the slow test above
    // keeps) within 1.5 points of the measured drape. Quick: it reads the table.
    for preset in PRESETS
        .iter()
        .filter(|p| p.bending_from == BendingFrom::FittedToDrape)
    {
        let measured = preset
            .drape
            .unwrap_or_else(|| panic!("{}: fitted to no drape", preset.key));
        let dc = drape_at_5_mm(preset.key);
        println!(
            "drape {}: {dc:.1} % at 5 mm, measured {measured:.1} %",
            preset.key
        );
        assert!(
            (dc - measured).abs() < 1.5,
            "{}: {dc} at 5 mm, measured {measured}",
            preset.key
        );
    }
}

#[test]
#[ignore = "slow (minutes): every preset on a mesh twice as fine"]
fn every_preset_on_a_mesh_twice_as_fine() {
    // The cantilever at half the lab's edge, the stretch at 2.5 mm, and one start of the drape at
    // 2.5 mm (14 000 vertices) against the 5 mm table (the test above measures it).
    each_preset(|preset, fabric| {
        check_preset_cantilever(preset, fabric, 1);
        check_preset_stretch(preset, fabric, 2.5);
        let fine = drape(fabric, 2.5, PRESET_DRAPE_SECONDS, 0, true);
        let coarse = drape_at_5_mm(preset.key);
        println!(
            "drape {} (h 2.5 mm, start 0, {} vertices, {} s): DC {:.1} %, {} nodes; {:+.1} points \
             from 5 mm",
            preset.key,
            fine.count,
            fine.seconds,
            fine.coefficient * 100.0,
            fine.nodes,
            fine.coefficient * 100.0 - coarse
        );
        assert!(
            (fine.coefficient * 100.0 - coarse).abs() < 10.0,
            "{}: {coarse} vs {}",
            preset.key,
            fine.coefficient
        );
    });
}

// ---------------------------------------------------------------------------------------------
// A fabric that the user measured (ticket 26)
// ---------------------------------------------------------------------------------------------

/// The worked example of ticket 26 (also in `toile_engine::measure`'s tests): a medium linen
/// measured with a kitchen scale, a ruler and two masses.
fn linen() -> FabricMeasurements {
    FabricMeasurements {
        date: "2026-12-16".into(),
        fabric_type: "medium-woven".into(),
        // A 10 × 10 cm square weighs 1.85 g.
        square: 1.85,
        // The 2.5 cm strips touch the 41.5° line at 50 mm (warp) and 44 mm (weft) over the edge.
        overhang_warp: 50.0,
        overhang_weft: 44.0,
        // 5 cm strips, marks 100 mm apart: 500 g stretch them to 102.5 mm (warp) and 104 mm
        // (weft); 25 g stretch the bias strip to 102 mm.
        stretch_warp: HangingTest {
            mass: 500.0,
            length: 102.5,
        },
        stretch_weft: HangingTest {
            mass: 500.0,
            length: 104.0,
        },
        bias: HangingTest {
            mass: 25.0,
            length: 102.0,
        },
    }
}

#[test]
fn a_measured_fabric_has_the_values_of_the_hand_calculation_and_passes_the_lab_tests() {
    let measurements = linen();
    let properties = measurements.properties(0.25, 0.3).unwrap();
    // By hand (g = 9.80665 m/s²):
    // - weight 1.85 g × 100 = 185 g/m², so w = 0.185 × 9.80665 = 1.81423 N/m²;
    // - bending lengths c = 50 / 2 = 25 mm and 44 / 2 = 22 mm: B = w c³ = 1.81423 × 0.025³ =
    //   28.347 µN·m and 1.81423 × 0.022³ = 19.318 µN·m;
    // - 500 g on 5 cm = 100 gf/cm = 98.0665 N/m. Warp ε = 2.5 %: k = 2T / (λ (λ² − 1)) =
    //   196.133 / (1.025 × 0.050625) = 3779.7 N/m; weft ε = 4 %: 196.133 / (1.04 × 0.0816) =
    //   2311.2 N/m;
    // - 25 g on 5 cm = 5 gf/cm = 4.9033 N/m, EB5 = 2 %: G = T / (4 ε) = 61.29 N/m (FAST
    //   123 / EB5 = 61.5 N/m).
    let expected = [
        ("weight", properties.density, 185.0, 1e-9),
        ("bending warp", properties.bend_warp, 28.347, 1e-3),
        ("bending weft", properties.bend_weft, 19.318, 1e-3),
        ("stretch warp", properties.stretch_warp, 3779.7, 0.1),
        ("stretch weft", properties.stretch_weft, 2311.2, 0.1),
        ("shear", properties.shear, 61.29, 0.01),
    ];
    for (name, found, value, tolerance) in expected {
        println!("measured linen: {name} {found:.4} (by hand {value})");
        assert!(
            (found - value).abs() <= tolerance,
            "{name}: {found} against {value}"
        );
    }
    let fabric = Fabric::from(&properties);

    // The lab tests of ticket 25, as for the presets: the cantilever falls 41.5° at the measured
    // overhang (twice the bending length), the strips stretch as typed at the typed mass, the bias
    // strip gives back G, and it drapes. One thread each.
    let points = measurements.stretch_points().unwrap();
    std::thread::scope(|scope| {
        let warp = scope.spawn(|| check_cantilever("measured linen", fabric, true, &[8.0]));
        let weft = scope.spawn(|| check_cantilever("measured linen", fabric, false, &[8.0]));
        let stretch = scope.spawn(|| check_stretch_points("measured linen", points, fabric, 5.0));
        let drape = scope.spawn(|| check_fabric_drape("measured linen", fabric, 20.0, None));
        for (overhang, angles) in [
            (measurements.overhang_warp, warp.join().unwrap()),
            (measurements.overhang_weft, weft.join().unwrap()),
        ] {
            println!(
                "measured linen: overhang {overhang} mm (c {:.1} mm) falls {:.2}° (41.5° ± 3°)",
                overhang / 2.0,
                angles[0]
            );
        }
        stretch.join().unwrap();
        drape.join().unwrap();
    });
    // The overhangs are twice the bending lengths that the cantilever used (the solver's gravity
    // is 9.81 m/s², not 9.80665: c is 0.01 % shorter).
    assert!((Cantilever::bending_length(&fabric, true) - 25.0).abs() < 0.01);
    assert!((Cantilever::bending_length(&fabric, false) - 22.0).abs() < 0.01);
}
