//! The torso's outline is one curve (v2 ticket 40): from the hip to under the armpit, neither the
//! side nor the back turns sharply, on any body.

use glam::DVec3;
use toile_avatar::{BodyKind, Measurements, Shape};

/// The largest distance from `from` along `to` still inside the trunk, metres.
fn reach(shape: &Shape, from: DVec3, to: DVec3) -> f64 {
    let (mut low, mut high) = (0.0, 0.4);
    for _ in 0..30 {
        let r = 0.5 * (low + high);
        if shape.trunk_distance(from + to * r) < 0.0 {
            low = r;
        } else {
            high = r;
        }
    }
    low
}

/// The sharpest turn of an outline sampled every `STEP`: its second derivative, 1/m.
fn turn(outline: &[f64]) -> f64 {
    outline
        .windows(3)
        .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs() / (STEP * STEP))
        .fold(0.0, f64::max)
}

const STEP: f64 = 0.01;

/// Kind, height, bust, waist, hip.
const BODIES: [(&str, BodyKind, [f64; 4]); 7] = [
    ("women S", BodyKind::Female, [157.0, 83.0, 65.0, 89.0]),
    ("women M", BodyKind::Female, [162.5, 88.0, 70.0, 94.0]),
    ("women XL", BodyKind::Female, [167.0, 97.0, 79.0, 102.0]),
    ("plus", BodyKind::Female, [165.0, 116.0, 100.0, 128.0]),
    ("slim", BodyKind::Female, [175.0, 76.0, 60.0, 86.0]),
    ("men M", BodyKind::Male, [167.5, 94.0, 79.0, 96.0]),
    ("men XL", BodyKind::Male, [175.0, 106.0, 93.0, 106.0]),
];

#[test]
fn the_side_and_back_of_the_torso_turn_gently() {
    let mut failed = Vec::new();
    for (name, kind, [height, bust, waist, hip]) in BODIES {
        let shape = Shape::new(Measurements::proportional_of(
            kind, height, bust, waist, hip,
        ));
        let scale = shape.scale();
        let steps = ((1.24 - 0.93) * scale / STEP) as usize;
        let (mut side, mut back) = (Vec::new(), Vec::new());
        for i in 0..=steps {
            let y = 0.93 * scale + STEP * i as f64;
            let z = shape.torso_center_z(y);
            side.push(reach(&shape, DVec3::new(0.0, y, z), DVec3::X));
            back.push(reach(&shape, DVec3::new(0.05 * scale, y, z), DVec3::NEG_Z));
        }
        let (side, back) = (turn(&side), turn(&back));
        println!("{name}: side {side:.1}, back {back:.1} 1/m");
        if side > MOST || back > MOST {
            failed.push(format!("{name}: side {side:.1}, back {back:.1}"));
        }
    }
    assert!(failed.is_empty(), "over {MOST} 1/m: {failed:?}");
}

/// The body before this ticket turned up to 14 /m at its sides.
const MOST: f64 = 10.0;
