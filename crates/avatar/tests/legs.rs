//! The mannequin's legs (v2 ticket 38): they thin from the thigh to the knee as a leg does, the
//! calf stands out under the knee, the ankle is the narrowest, and the two legs do not touch.
//!
//! The ranges come from published body data of adults, as shares of the thigh girth at the
//! buttock fold (ANSUR II, US Army, 1986 women and 4082 men: just above the knee 0.60 to 0.70 of
//! it, the calf 0.55 to 0.69, the ankle 0.31 to 0.41). The mid thigh is in no data set together
//! with that girth: the NHANES 1999-2000 adults of 18 to 39 have a calf of 0.71 to 0.72 of their
//! mid thigh, which with ANSUR's calf gives a mid thigh of 0.84 to 0.90 of the thigh.

use glam::{DVec2, DVec3};
use toile_avatar::mannequin::hull_perimeter;
use toile_avatar::{BodyKind, Measurements, Shape};

/// The girth of the left leg at height `y`, metres, as a tape takes it: the convex hull of its
/// section, from rays out of its middle.
fn girth(shape: &Shape, y: f64) -> f64 {
    let inside = |x: f64, z: f64| x > 0.0 && shape.distance(DVec3::new(x, y, z)) < 0.0;
    let ends = |f: &dyn Fn(f64) -> bool, from: f64, to: f64| {
        let steps = 400;
        let hit: Vec<f64> = (0..=steps)
            .map(|i| from + (to - from) * f64::from(i) / f64::from(steps))
            .filter(|&v| f(v))
            .collect();
        0.5 * (hit[0] + hit[hit.len() - 1])
    };
    let x = ends(&|x| inside(x, -0.01), 0.0, 0.3);
    let z = ends(&|z| inside(x, z), -0.2, 0.2);
    let ring = (0..90)
        .map(|k| {
            let (sin, cos) = (f64::from(k) * std::f64::consts::TAU / 90.0).sin_cos();
            let (mut low, mut high) = (0.0, 0.3);
            for _ in 0..24 {
                let r = 0.5 * (low + high);
                if inside(x + r * cos, z + r * sin) {
                    low = r;
                } else {
                    high = r;
                }
            }
            DVec2::new(x + low * cos, z + low * sin)
        })
        .collect();
    hull_perimeter(ring)
}

/// The defaults, and the sizes S to XL of the women's chart (thigh, height and hip as there).
fn bodies() -> Vec<(String, Measurements)> {
    let mut list = vec![
        ("female default".to_string(), Measurements::DEFAULT),
        ("male default".to_string(), Measurements::DEFAULT_MALE),
    ];
    for (name, [height, bust, waist, hip, thigh, crotch]) in VN_WOMEN {
        let mut m = Measurements::proportional_of(BodyKind::Female, height, bust, waist, hip);
        m.thigh = thigh;
        m.crotch_height = crotch;
        list.push((format!("vn-women {name}"), m));
    }
    let mut slim = Measurements::DEFAULT;
    slim.thigh = 46.0;
    list.push(("a slim thigh".into(), slim));
    let mut full = Measurements::DEFAULT;
    full.thigh = 60.0;
    full.hip = 104.0;
    list.push(("a full thigh".into(), full));
    list
}

#[test]
fn the_legs_thin_like_legs() {
    let mut failed = Vec::new();
    for (name, m) in bodies() {
        let shape = Shape::new(m);
        let scale = shape.scale();
        let thigh = m.thigh / 100.0;
        let crotch = shape.measure().crotch_height / 100.0;
        let knee_y = shape.knee().y;
        let ankle_y = 0.11 * scale;
        let mid_y = 0.5 * (crotch + knee_y);
        let [under, mid, knee] = [crotch - 0.02, mid_y, knee_y].map(|y| girth(&shape, y));
        let largest = |from: f64, to: f64| {
            (0..=24)
                .map(|i| girth(&shape, from + (to - from) * f64::from(i) / 24.0))
                .fold(0.0, f64::max)
        };
        let calf = largest(knee_y * 0.55, knee_y * 0.85);
        let ankle = (0..=12)
            .map(|i| girth(&shape, ankle_y + 0.008 * f64::from(i)))
            .fold(f64::MAX, f64::min);
        println!(
            "{name:16} thigh {:5.1} | under the crotch {:5.1} | mid {:5.1} | knee {:5.1} | calf {:5.1} | ankle {:5.1}",
            m.thigh,
            under * 100.0,
            mid * 100.0,
            knee * 100.0,
            calf * 100.0,
            ankle * 100.0
        );
        let mut check = |what: &str, share: f64, range: std::ops::Range<f64>| {
            if !range.contains(&share) {
                failed.push(format!("{name}: {what} {share:.2} of the thigh"));
            }
        };
        check("under the crotch", under / thigh, 0.92..1.03);
        check("the mid thigh", mid / thigh, 0.83..0.905);
        // Knee, calf and ankle follow a thigh far from the usual one only half.
        check("the knee", knee / thigh, 0.59..0.74);
        check("the calf", calf / thigh, 0.57..0.74);
        check("the ankle", ankle / thigh, 0.33..0.46);
        if mid < knee * 1.15 {
            failed.push(format!(
                "{name}: the mid thigh is hardly thicker than the knee"
            ));
        }
        if calf < knee * 0.97 {
            failed.push(format!("{name}: no calf"));
        }
        // Down from the crotch to the knee the leg never gets thicker.
        let steps = ((crotch - 0.02 - knee_y) / 0.01) as usize;
        let mut above = under;
        for i in 1..=steps {
            let y = crotch - 0.02 - 0.01 * i as f64;
            let here = girth(&shape, y);
            if here > above + 0.001 {
                failed.push(format!(
                    "{name}: thicker at {:.0} mm than above",
                    y * 1000.0
                ));
            }
            above = here;
        }
        // The two legs do not touch: between them there is room for two layers of cloth.
        let mut y = knee_y;
        while y < crotch - 0.025 {
            let near = (-30..30)
                .map(|k| shape.distance(DVec3::new(0.0, y, f64::from(k) * 0.004)))
                .fold(f64::MAX, f64::min);
            if near < 0.004 {
                failed.push(format!(
                    "{name}: {:.1} mm from the middle to a leg at {:.0} mm",
                    near * 1000.0,
                    y * 1000.0
                ));
                break;
            }
            y += 0.01;
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// name, height, bust, waist, hip, thigh, crotch height (cm), the chart's.
const VN_WOMEN: [(&str, [f64; 6]); 4] = [
    ("S", [157.0, 83.0, 65.0, 89.0, 50.0, 70.5]),
    ("M", [162.5, 88.0, 70.0, 94.0, 52.0, 73.0]),
    ("L", [165.0, 92.5, 74.5, 98.0, 54.5, 74.0]),
    ("XL", [167.0, 97.0, 79.0, 102.0, 57.0, 75.0]),
];
