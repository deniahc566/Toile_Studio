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

/// Kind, height, bust, waist, hip; the most the side and the back may turn, 1/m. A waist small
/// for its hip turns more at the waist itself: its limits are what it measures, and under what
/// the body before this ticket measured (21.5 and 10.3, 25.8 and 12.8, 43.9 and 24.9).
const BODIES: [(&str, BodyKind, [f64; 4], [f64; 2]); 10] = [
    (
        "women S",
        BodyKind::Female,
        [157.0, 83.0, 65.0, 89.0],
        [MOST, MOST],
    ),
    (
        "women M",
        BodyKind::Female,
        [162.5, 88.0, 70.0, 94.0],
        [MOST, MOST],
    ),
    (
        "women XL",
        BodyKind::Female,
        [167.0, 97.0, 79.0, 102.0],
        [MOST, MOST],
    ),
    (
        "plus",
        BodyKind::Female,
        [165.0, 116.0, 100.0, 128.0],
        [MOST, MOST],
    ),
    (
        "slim",
        BodyKind::Female,
        [175.0, 76.0, 60.0, 86.0],
        [MOST, MOST],
    ),
    (
        "men M",
        BodyKind::Male,
        [167.5, 94.0, 79.0, 96.0],
        [MOST, MOST],
    ),
    (
        "men XL",
        BodyKind::Male,
        [175.0, 106.0, 93.0, 106.0],
        [MOST, MOST],
    ),
    // A waist small for the hip: the legs' tops must narrow with the trunk (no ledge).
    (
        "pear",
        BodyKind::Female,
        [165.0, 92.0, 66.0, 106.0],
        [15.0, MOST],
    ),
    (
        "small waist",
        BodyKind::Female,
        [165.0, 88.0, 62.0, 112.0],
        [17.5, 11.5],
    ),
    (
        "short, full hip",
        BodyKind::Female,
        [150.0, 90.0, 56.0, 128.0],
        [29.0, 20.0],
    ),
];

#[test]
fn the_side_and_back_of_the_torso_turn_gently() {
    let mut failed = Vec::new();
    for (name, kind, [height, bust, waist, hip], [most_side, most_back]) in BODIES {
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
        if side > most_side || back > most_back {
            failed.push(format!("{name}: side {side:.1}, back {back:.1}"));
        }
    }
    assert!(failed.is_empty(), "over their limits: {failed:?}");
}

/// The body before this ticket turned up to 14 /m at its sides.
const MOST: f64 = 10.0;

/// The height of the trunk's top above the floor, `x` metres out from the middle, at depth `z`.
fn top(shape: &Shape, x: f64, z: f64) -> f64 {
    let (mut low, mut high) = (
        shape.shoulder_joint().y - 0.1,
        shape.shoulder_joint().y + 0.2,
    );
    for _ in 0..30 {
        let y = 0.5 * (low + high);
        if shape.distance(DVec3::new(x, y, z)) < 0.0 {
            low = y;
        } else {
            high = y;
        }
    }
    low
}

/// v2 ticket 43: the shoulder slopes down all the way from the neck to the shoulder point. It had
/// a level shelf there, with a knob at its end. (The last 4 cm are the round end of the arm.)
#[test]
fn the_shoulder_has_no_shelf() {
    for (label, kind, [height, bust, waist, hip], _) in BODIES {
        let body = Measurements {
            height,
            bust,
            waist,
            hip,
            ..kind.default_body()
        };
        let shape = Shape::new(body);
        let joint = shape.shoulder_joint();
        let mut x = 0.55 * joint.x;
        let mut flattest = f64::MAX;
        while x + 0.02 <= joint.x - 0.04 {
            let slope = (top(&shape, x, joint.z) - top(&shape, x + 0.02, joint.z)) / 0.02;
            flattest = flattest.min(slope);
            x += 0.005;
        }
        println!("{label}: the flattest 2 cm of the shoulder drops {flattest:.2} per metre out");
        assert!(flattest > 0.2, "{label}: a shelf, {flattest:.2}");
    }
}

/// v2 ticket 43: with the arms at 25° the hands and the forearms stay clear of the hips, the
/// thighs and the waist, on wide hips too.
#[test]
fn the_hands_are_clear_of_the_hips() {
    for (label, kind, [height, bust, waist, hip], _) in BODIES {
        let body = Measurements {
            height,
            bust,
            waist,
            hip: hip.max(112.0),
            ..kind.default_body()
        };
        let shape = Shape::new(body);
        let mesh = shape.generate();
        let elbow = shape.shoulder_joint().y - shape.upper_arm() * 25f64.to_radians().cos();
        let least = mesh
            .positions
            .iter()
            .map(|p| DVec3::new(p[0].into(), p[1].into(), p[2].into()))
            .filter(|p| p.y < elbow - 0.02 && shape.arm_distance(*p).abs() < 0.002)
            .map(|p| shape.trunk_distance(p))
            .fold(f64::MAX, f64::min);
        println!("{label}, hip {}: {:.0} mm", body.hip, least * 1e3);
        assert!(
            least > 0.06,
            "{label}: the forearm is {least} m from the trunk"
        );
    }
}
