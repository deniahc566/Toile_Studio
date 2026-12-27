//! A tube worn over a tube on a cylinder of 10 cm radius along y.

use glam::{DVec3, Vec3};
use toile_engine::PieceId;

use super::*;
use crate::setup::{PieceSlots, Triangle};

fn body() -> Body {
    Body::from_distance(
        |p| DVec3::new(p.x, 0.0, p.z).length() - 0.1,
        DVec3::new(-0.2, 0.0, -0.2),
        DVec3::new(0.2, 1.2, 0.2),
        0.01,
        0.0,
    )
}

/// An open tube of radius `r` from `from` to `to`, rows about 2 cm apart, 48 round.
fn tube(r: f32, from: f32, to: f32) -> ClothSetup {
    let (around, rows) = (48u32, ((to - from) / 0.02).round() as u32);
    let mut positions = Vec::new();
    for j in 0..=rows {
        let y = from + (to - from) * j as f32 / rows as f32;
        for i in 0..around {
            let a = i as f32 / around as f32 * std::f32::consts::TAU;
            positions.push(Vec3::new(r * a.sin(), y, r * a.cos()));
        }
    }
    let mut triangles = Vec::new();
    for j in 0..rows {
        for i in 0..around {
            let at = |i: u32, j: u32| j * around + i % around;
            for v in [
                [at(i, j), at(i + 1, j), at(i + 1, j + 1)],
                [at(i, j), at(i + 1, j + 1), at(i, j + 1)],
            ] {
                triangles.push(Triangle {
                    v: [v[0], v[1], v[2], 0],
                    dm_inv: [0.0; 4],
                    stiffness: [0.0; 4],
                });
            }
        }
    }
    ClothSetup {
        pieces: vec![PieceSlots {
            piece: PieceId(1),
            slots: (0..positions.len() as u32).collect(),
            triangles: 0..triangles.len() as u32,
            generation: 0,
            layer: 0,
        }],
        positions,
        triangles,
        ..ClothSetup::default()
    }
}

fn at(r: f32, y: f32) -> Vec3 {
    // Between two columns of the tube.
    let a = 0.35_f32;
    Vec3::new(r * a.sin(), y, r * a.cos())
}

fn radius(p: Vec3) -> f32 {
    p.x.hypot(p.z)
}

#[test]
fn the_space_under_the_inner_garment_is_inside_the_covered_body() {
    let body = body();
    let inner = tube(0.13, 0.4, 0.7);
    let covered = over(&body, &inner, &inner.positions, |_| true);
    // Between the body and the cloth: inside, and the way out is out.
    for y in [0.45, 0.55, 0.65] {
        let s = covered.sample(at(0.115, y));
        assert!(s.w < -0.01, "{y}: {}", s.w);
        assert!(s.truncate().normalize().dot(at(1.0, 0.0)) > 0.9, "{y}: {s}");
    }
    // Outside the cloth: the distance from it, less its side of the contact.
    let s = covered.sample(at(0.15, 0.55));
    assert!((s.w - (0.02 - 0.0013)).abs() < 0.0015, "{}", s.w);
    // Under the free edge the body is as it was.
    let p = at(0.11, 0.36);
    assert!((covered.sample(p).w - body.sample(p).w).abs() < 1.0e-4);
    // Far from the garment too.
    let p = at(0.15, 1.0);
    assert_eq!(covered.sample(p), body.sample(p));
}

#[test]
fn the_inner_garment_is_not_drawn_where_it_is_well_covered() {
    let body = body();
    let inner = tube(0.13, 0.4, 0.7);
    let outer = tube(0.14, 0.5, 0.9);
    let drawn = cover(&body, &inner, &inner.positions, &outer, &outer.positions);
    assert_eq!(drawn.positions, inner.positions);
    for (t, &hidden) in inner.triangles.iter().zip(&drawn.hidden) {
        let y = t.v[..3]
            .iter()
            .map(|&v| inner.positions[v as usize].y)
            .fold(f32::MAX, f32::min);
        if y < 0.51 {
            assert!(!hidden, "a triangle at {y} m is seen under the outer hem");
        } else if y > 0.57 {
            // The inner tube's top is its own edge: covered to the last row.
            assert!(hidden, "a covered triangle at {y} m is drawn");
        }
    }
}

#[test]
fn an_inner_garment_that_stands_out_is_drawn_below_the_outer_one() {
    let body = body();
    let inner = tube(0.13, 0.4, 0.7);
    let outer = tube(0.128, 0.5, 0.9);
    let drawn = cover(&body, &inner, &inner.positions, &outer, &outer.positions);
    for (p, q) in inner.positions.iter().zip(&drawn.positions) {
        if p.y > 0.52 {
            assert!(radius(*q) < 0.128 - 0.0015, "{p}: {}", radius(*q));
        } else if p.y < 0.49 {
            assert_eq!(p, q);
        }
    }
}

#[test]
fn the_inner_garment_is_pressed_to_the_body_where_the_outer_one_covers_it() {
    let body = body();
    let inner = tube(0.13, 0.5, 1.1);
    // A bottom: it ends at 0.7 m and starts at 0.2 m.
    let mut positions = inner.positions.clone();
    press(&body, &inner, &mut positions, &tube(0.14, 0.2, 0.7));
    for (p, q) in inner.positions.iter().zip(&positions) {
        if p.y > 0.57 && p.y <= 0.72 {
            assert!(radius(*q) < 0.106, "{p}: {}", radius(*q));
        } else if p.y >= 0.79 {
            assert_eq!(p, q);
        }
    }
    // Above the outer garment's hem, and as it draped at the hem and below.
    let mut positions = inner.positions.clone();
    press(&body, &inner, &mut positions, &tube(0.14, 0.8, 1.2));
    for (p, q) in inner.positions.iter().zip(&positions) {
        if p.y <= 0.8 {
            assert_eq!(p, q);
        } else if p.y > 0.87 {
            assert!(radius(*q) < 0.106, "{p}: {}", radius(*q));
        }
    }
}

/// v2 ticket 35: covered cloth is left out of the drawing only where the outer cloth is near
/// (`STANDS_OFF`): farther off, one can see in under it. It is covered all the same (its trims
/// are not drawn).
#[test]
fn covered_cloth_far_under_the_outer_one_stays_in_the_drawing() {
    let body = body();
    let inner = tube(0.13, 0.4, 0.7);
    let count = |outer: &ClothSetup| {
        let drawn = cover(&body, &inner, &inner.positions, outer, &outer.positions);
        (
            drawn.hidden.iter().filter(|&&h| h).count(),
            drawn.covered.iter().filter(|&&c| c).count(),
        )
    };
    let (hidden, covered) = count(&tube(0.13 + STANDS_OFF - 0.002, 0.2, 0.9));
    assert!(hidden > 0 && covered > 0, "{hidden} {covered}");
    let (hidden, covered) = count(&tube(0.13 + STANDS_OFF + 0.002, 0.2, 0.9));
    assert_eq!(hidden, 0);
    assert!(covered > 0);
}

/// A tube with its lowest 4 cm again the other way round, a millimetre farther out; `folded`:
/// that part is near the rest in the pattern (folded back), else far from it (other cloth).
fn hemmed(folded: bool) -> ClothSetup {
    let mut inner = tube(0.104, 0.4, 0.7);
    let hem = tube(0.105, 0.4, 0.44);
    let first = inner.positions.len() as u32;
    inner.positions.extend(&hem.positions);
    inner
        .triangles
        .extend(hem.triangles.iter().map(|t| Triangle {
            v: [t.v[0] + first, t.v[2] + first, t.v[1] + first, 0],
            ..*t
        }));
    inner.pieces[0].slots = (0..inner.positions.len() as u32).collect();
    inner.pieces[0].triangles = 0..inner.triangles.len() as u32;
    // Flat in the pattern: round the tube at 0.104 m, mm.
    inner.pattern = inner
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let other = if i >= first as usize && !folded {
                1000.0
            } else {
                0.0
            };
            [p.x.atan2(p.z) * 104.0 + other, p.y * 1000.0]
        })
        .collect();
    inner
}

/// v2 ticket 40: a turned hem is a second layer that faces the body. Pressed to the body it can
/// lie just outside the outer face; the space outside is still outside.
#[test]
fn a_turned_hem_does_not_make_the_space_outside_it_inside() {
    let body = body();
    let inner = hemmed(true);
    let covered = over(&body, &inner, &inner.positions, |_| true);
    let s = covered.sample(at(0.13, 0.42));
    assert!(s.w > 0.02, "{}", s.w);
}

/// Only cloth folded back is turned away from the body: other cloth can face the part of the body
/// that is nearest to it and be the right way round (a sleeve's underside beside the trunk).
#[test]
fn cloth_that_is_not_folded_back_keeps_its_side() {
    let body = body();
    let inner = hemmed(false);
    let covered = over(&body, &inner, &inner.positions, |_| true);
    assert!(covered.sample(at(0.13, 0.42)).w < 0.0);
}
