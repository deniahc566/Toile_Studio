//! The folds of a piece in the cloth (v2 ticket 23): a crease ([`crate::fold`]) on each internal
//! line with a fold angle, and on its image on a folded piece.
//!
//! A flat fold (from 172°) whose line goes straight across its piece starts folded, by geometry:
//! the part beyond the line is turned over before the piece is put on the avatar, and contacts
//! hold the two layers apart. Every other fold starts flat and the crease folds the cloth. (A
//! flat fold that ends inside its piece, or bends, has no layers known from the pattern: with the
//! cloth collision off, its layers can go through each other.)

use glam::{DVec2, DVec3};
use toile_avatar::Avatar;
use toile_engine::geometry::{Path, Point, Segment};
use toile_engine::{Piece, PieceGeometry, PleatLineKind, placed_lifted_positions};

use crate::fold::{self, Crease, FoldLine, Folds, LayerContact};
use crate::setup::ClothPiece;

/// How near two points of the pattern are one, mm (lines, their crossings with the outline).
const NEAR: f64 = 0.5;
/// The most a fold line may stop short of the outline and still go across the piece, mm.
const SHORT: f64 = 2.0;
/// The flattening tolerance of the outline for the crossings, mm.
const FLATTEN: f64 = 0.05;
/// Over this far from the top edge of a pleat its layers come apart in the drawing, mm.
const LIFT_EASE: f64 = 30.0;

/// Adds the folds of `piece`, which is number `index` of the cloth's pieces and was made by
/// [`ClothPiece::placed`] on `avatar`, to `folds`: those of its internal lines with a fold angle,
/// and those of its pressed pleats (v2 ticket 24). A piece whose folds start folded gets its
/// folded start positions.
pub fn add_piece_folds(
    piece: &Piece,
    avatar: &Avatar,
    index: usize,
    cloth: &mut ClothPiece<'_>,
    folds: &mut Folds,
) {
    let Some(placement) = piece.placement() else {
        return;
    };
    if piece.internal_lines().iter().all(|l| l.fold_angle() == 0.0)
        && piece.pleats().iter().all(|p| !p.pressed())
    {
        return;
    }
    let geometry = piece.geometry();
    // A flipped piece shows its other side: its right side is the back of the pattern.
    let turn = if placement.flip { -1.0 } else { 1.0 };
    let mesh = cloth.mesh;
    let mut straight = Vec::new();
    // The lines that turn a part back onto the piece (a turned hem).
    let mut turned = Vec::new();
    // The mesh's constraint lines are the internal lines of the geometry, in order, then the
    // lines of its pleats.
    for (full, vertices) in geometry.internal_lines.iter().zip(&mesh.constraints) {
        let degrees = piece.fold_angle(full.line);
        if degrees == 0.0 {
            continue;
        }
        let angle = (turn * degrees).to_radians();
        folds.creases.push(Crease {
            piece: index,
            line: vertices.clone(),
            angle: angle as f32,
            strength: fold::STRENGTH,
        });
        if angle.abs() > fold::FLAT
            && let Some((a, b)) = ends_of_straight(&full.path)
        {
            straight.push(FoldLine { a, b, angle });
            if piece.internal_line(full.line).is_some_and(|l| l.turned()) {
                turned.push((a, (b - a).normalize()));
            }
        }
    }
    bridge(&mesh.positions, index, &turned, folds);
    // The edge of the pressed pleats and the way down from it.
    let mut pressed: Option<(DVec2, DVec2)> = None;
    let mut next = geometry.internal_lines.len();
    for full in &geometry.pleats {
        let is_pressed = piece.pleat(full.pleat).is_some_and(|p| p.pressed());
        for line in &full.lines {
            let vertices = mesh.constraints.get(next);
            next += 1;
            // The visible fold turns under (wrong sides together), the inner fold back.
            let degrees = match line.kind {
                PleatLineKind::Fold => -fold::PLEAT_ANGLE,
                PleatLineKind::Inner => fold::PLEAT_ANGLE,
                PleatLineKind::Placement => continue,
            };
            let (Some(vertices), Some((a, b))) = (vertices, ends_of_straight(&line.path())) else {
                continue;
            };
            if !is_pressed {
                continue;
            }
            let angle = (turn * degrees).to_radians();
            straight.push(FoldLine { a, b, angle });
            folds.creases.push(Crease {
                piece: index,
                line: vertices.clone(),
                angle: angle as f32,
                strength: fold::PLEAT_STRENGTH,
            });
            pressed = Some((a, (b - a).normalize()));
        }
    }
    if straight.is_empty() {
        return;
    }
    let mut chords = chords(&geometry, &straight);
    if chords.is_empty() {
        return;
    }
    let Some(point) = placement.arrangement_point(avatar) else {
        return;
    };
    let points: Vec<DVec2> = mesh
        .positions
        .iter()
        .map(|p| DVec2::new(p.x, p.y))
        .collect();
    let mut stays = base(&points, &mesh.triangles, &chords);
    if pressed.is_some() {
        // What hangs at the middle of the body stays (v2 ticket 24): the centre front of a
        // piece cut on the fold, the centre back edge of a half. So both halves fold alike and
        // the sides come in, not the middle away.
        stays = middle(&points, &mesh.triangles, &cloth.positions).unwrap_or(stays);
        nearest_first(&mut chords, stays);
    }
    // The hems of the layers of a pressed pleat end a little apart: at the outline a layer
    // counts as there a little past its own edge.
    let reach = if pressed.is_some() {
        fold::EDGE_REACH
    } else {
        0.0
    };
    // Once per vertex: the two halves of a line cut on the fold are one line.
    for (v, &p) in points.iter().enumerate() {
        let beyond = turned
            .iter()
            .find(|&&(a, along)| along.perp_dot(p - a) * along.perp_dot(stays - a) < 0.0);
        if let Some(&(a, along)) = beyond {
            let to = 2.0 * (a + along * along.dot(p - a)) - p;
            folds.lies.push((index, v as u32, to.as_vec2().to_array()));
        }
    }
    let folded = |gap| fold::folded_shape(&points, &mesh.triangles, &chords, stays, gap, reach);
    let mut shape = folded(fold::TURNED_GAP);
    if shape.level.iter().any(|level| level.abs() > 1.0) {
        shape = folded(fold::LAYER_GAP);
    }
    // `folded_shape` has y up.
    let lifted: Vec<(Point, f64)> = shape
        .positions
        .iter()
        .map(|p: &DVec3| (Point::new(p.x, -p.y), p.z))
        .collect();
    cloth.positions = placed_lifted_positions(&mesh.positions, &lifted, placement, point);
    if let Some((a, down)) = pressed {
        // The layers are drawn apart ([`fold::DRAWN_GAP`]), outward from the body: more the more
        // layers lie under a vertex, from nothing at the seam at the top.
        let out: Vec<(Point, f64)> = lifted
            .iter()
            .enumerate()
            .map(|(v, &(p, height))| {
                let below = down.dot(points[v] - a);
                let ease = (below / LIFT_EASE).clamp(0.0, 1.0);
                // A flipped piece has its wrong side out.
                let layers = shape.stack[v][usize::from(turn < 0.0)];
                (p, height + turn * layers * fold::DRAWN_GAP * ease)
            })
            .collect();
        let out = placed_lifted_positions(&mesh.positions, &out, placement, point);
        let lifts = out.iter().zip(&cloth.positions).map(|(o, p)| *o - *p);
        folds.lifts.push((index, lifts.collect()));
    }
    for &contact in &shape.contacts {
        let mut contact = contact;
        // The layers of a turned part are held by soft contacts, as a piece that lies on another
        // one: at the whole stiffness a sleeve with a turned hem stayed caught under the arm, its
        // seam 3 cm open. Those of the other folds of the piece (a pleat) stay as they are.
        let across = turned.iter().any(|&(a, along)| {
            let side = |v: u32| along.perp_dot(points[v as usize] - a);
            let under = contact.triangle.iter().map(|&v| side(v)).sum::<f64>() / 3.0;
            side(contact.vertex) * under < 0.0
        });
        if across {
            contact.strength *= crate::lie::STIFFNESS;
        }
        folds.contacts.push((index, contact));
        if pressed.is_some() {
            // The same from the other side: it pulls the two layers together.
            let other = LayerContact {
                offset: -contact.offset.signum() * fold::PRESSED_HOLD_REACH,
                strength: fold::PRESSED_HOLD,
                ..contact
            };
            folds.contacts.push((index, other));
        }
    }
}

/// Creases the mesh edge between two halves of one turned line that stop just short of each other
/// (a line and its image across the fold of a piece cut on the fold): left an ordinary bending
/// edge, a millimetre long and folded flat, it is far stiffer than the cloth round it, and the
/// finer cloth of a picture flew apart there.
fn bridge(positions: &[Point], index: usize, turned: &[(DVec2, DVec2)], folds: &mut Folds) {
    let near = |u: u32, v: u32| {
        let (p, q) = (positions[u as usize], positions[v as usize]);
        u != v && (p.x - q.x).hypot(p.y - q.y) <= SHORT
    };
    let on = |c: &Crease, (a, along): (DVec2, DVec2)| {
        c.line.iter().all(|&v| {
            let p = positions[v as usize];
            along.perp_dot(DVec2::new(p.x, p.y) - a).abs() <= NEAR
        })
    };
    let lines: Vec<&Crease> = folds.creases.iter().filter(|c| c.piece == index).collect();
    let ends = |c: &Crease| [c.line.first().copied(), c.line.last().copied()];
    let mut bridges = Vec::new();
    for (i, one) in lines.iter().enumerate() {
        for other in &lines[i + 1..] {
            // Halves of the same turned line only.
            let same = turned.iter().any(|&t| on(one, t) && on(other, t));
            if !same || one.angle != other.angle {
                continue;
            }
            for u in ends(one).into_iter().flatten() {
                for v in ends(other).into_iter().flatten().filter(|&v| near(u, v)) {
                    bridges.push(Crease {
                        piece: index,
                        line: vec![u, v],
                        angle: one.angle,
                        strength: one.strength,
                    });
                }
            }
        }
    }
    folds.bridges.extend(bridges);
}

/// The ends of a path that is one straight line.
fn ends_of_straight(path: &Path) -> Option<(DVec2, DVec2)> {
    let vector = |p: Point| DVec2::new(p.x, p.y);
    let a = vector(path.start);
    let b = vector(path.segments.last()?.end());
    let along = (b - a).try_normalize()?;
    path.segments
        .iter()
        .all(|segment| {
            matches!(segment, Segment::Line { .. })
                && along.perp_dot(vector(segment.end()) - a).abs() <= NEAR
        })
        .then_some((a, b))
}

/// The fold lines that go straight across the piece, each from outline to outline: the pieces of
/// one line (a line and its image, or two lines drawn end to end) with one angle are joined, and
/// the joined line must cross the outline at its two ends only.
fn chords(geometry: &PieceGeometry, lines: &[FoldLine]) -> Vec<FoldLine> {
    let mut outline = Vec::new();
    geometry
        .outline
        .flatten(FLATTEN, |p| outline.push(DVec2::new(p.x, p.y)));
    let mut done = vec![false; lines.len()];
    let mut chords = Vec::new();
    for i in 0..lines.len() {
        if done[i] {
            continue;
        }
        let line = lines[i];
        let along = (line.b - line.a).normalize();
        let off = |p: DVec2| along.perp_dot(p - line.a);
        let t = |p: DVec2| along.dot(p - line.a);
        let mut spans = Vec::new();
        for (j, other) in lines.iter().enumerate().skip(i) {
            // Toward the right side is the same side whichever way the line is drawn.
            if off(other.a).abs() <= NEAR
                && off(other.b).abs() <= NEAR
                && (other.angle - line.angle).abs() < 1e-9
            {
                done[j] = true;
                let (s, e) = (t(other.a), t(other.b));
                spans.push((s.min(e), s.max(e)));
            }
        }
        let mut crossings: Vec<f64> = (0..outline.len())
            .filter_map(|k| {
                let (p, q) = (outline[k], outline[(k + 1) % outline.len()]);
                let (p_off, q_off) = (off(p), off(q));
                ((p_off > 0.0) != (q_off > 0.0)).then(|| t(p.lerp(q, p_off / (p_off - q_off))))
            })
            .collect();
        crossings.sort_by(f64::total_cmp);
        crossings.dedup_by(|a, b| (*a - *b).abs() <= NEAR);
        let [from, to] = crossings[..] else {
            continue;
        };
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let reach = spans.iter().fold(from, |reach, &(s, e)| {
            if s <= reach + SHORT {
                reach.max(e)
            } else {
                reach
            }
        });
        if reach >= to - SHORT {
            chords.push(FoldLine {
                a: line.a + along * from,
                b: line.a + along * to,
                angle: line.angle,
            });
        }
    }
    chords
}

/// `folded_shape` takes a line farther from the point that stays after a nearer one.
fn nearest_first(lines: &mut [FoldLine], stays: DVec2) {
    let away = |l: &FoldLine| (l.b - l.a).normalize().perp_dot(stays - l.a).abs();
    lines.sort_by(|a, b| away(a).total_cmp(&away(b)));
}

/// The centre of the triangle that is placed nearest to the mid plane of the body (x = 0).
fn middle(points: &[DVec2], triangles: &[[u32; 3]], placed: &[glam::Vec3]) -> Option<DVec2> {
    let off = |t: &[u32; 3]| t.iter().map(|&v| placed[v as usize].x.abs()).sum::<f32>();
    let t = triangles.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
    Some(t.iter().map(|&v| points[v as usize]).sum::<DVec2>() / 3.0)
}

/// A point of the largest part that the lines cut the piece into: that part stays where it is.
fn base(points: &[DVec2], triangles: &[[u32; 3]], lines: &[FoldLine]) -> DVec2 {
    // Per part (the side of each line): its area, and the centre of its largest triangle.
    let mut parts: Vec<(Vec<bool>, f64, f64, DVec2)> = Vec::new();
    for t in triangles {
        let [a, b, c] = t.map(|v| points[v as usize]);
        let (centre, area) = ((a + b + c) / 3.0, (b - a).perp_dot(c - a).abs());
        let part: Vec<bool> = lines
            .iter()
            .map(|l| (l.b - l.a).perp_dot(centre - l.a) > 0.0)
            .collect();
        match parts.iter_mut().find(|p| p.0 == part) {
            Some(p) => {
                p.1 += area;
                if area > p.2 {
                    (p.2, p.3) = (area, centre);
                }
            }
            None => parts.push((part, area, area, centre)),
        }
    }
    parts
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(DVec2::ZERO, |p| p.3)
}

#[cfg(test)]
mod tests {
    use toile_engine::{Command, Engine, InternalLineId, PieceId};
    use toile_mesher::{Mesh, MeshInput, mesh};

    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A 200 × 300 mm piece placed on the front of the torso, with these straight lines.
    fn engine(lines: &[[Point; 2]]) -> (Engine, PieceId, Vec<InternalLineId>) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let piece = engine.pieces().next().unwrap().id();
        engine
            .apply(Command::PlacePieces {
                pieces: vec![piece],
                point: Some("torso-front".into()),
            })
            .unwrap();
        for line in lines {
            engine
                .apply(Command::AddInternalLine {
                    piece,
                    points: line.to_vec(),
                })
                .unwrap();
        }
        let ids = engine
            .piece(piece)
            .unwrap()
            .internal_lines()
            .iter()
            .map(|l| l.id())
            .collect();
        (engine, piece, ids)
    }

    /// The flat start, the start with the folds, and the folds.
    fn folded(engine: &Engine, piece: PieceId) -> (Mesh, Vec<glam::Vec3>, Vec<glam::Vec3>, Folds) {
        let avatar = Avatar::new(engine.mannequin());
        let piece = engine.piece(piece).unwrap();
        let mesh = mesh(&MeshInput::from_piece(piece)).unwrap();
        let mut cloth = ClothPiece::placed(piece, &mesh, 1, &avatar).unwrap();
        let flat = cloth.positions.clone();
        let mut folds = Folds::default();
        add_piece_folds(piece, &avatar, 0, &mut cloth, &mut folds);
        let after = cloth.positions.clone();
        drop(cloth);
        (mesh, flat, after, folds)
    }

    fn set(engine: &mut Engine, lines: &[InternalLineId], angle: f64) {
        engine
            .apply(Command::SetFoldAngle {
                lines: lines.to_vec(),
                angle,
            })
            .unwrap();
    }

    #[test]
    fn a_line_without_a_fold_angle_changes_nothing() {
        let (engine, piece, _) = engine(&[[p(0.5, 250.0), p(199.5, 250.0)]]);
        let (_, flat, after, folds) = folded(&engine, piece);
        assert_eq!(flat, after);
        assert_eq!(folds, Folds::default());
    }

    #[test]
    fn a_hem_folded_flat_starts_on_the_side_it_turns_to() {
        for angle in [180.0, -180.0] {
            let (mut engine, piece, lines) = engine(&[[p(0.5, 250.0), p(199.5, 250.0)]]);
            set(&mut engine, &lines, angle);
            let (mesh, flat, after, folds) = folded(&engine, piece);
            assert_eq!(folds.creases.len(), 1);
            assert!(!folds.contacts.is_empty());
            let avatar = Avatar::new(engine.mannequin());
            let placement = engine.piece(piece).unwrap().placement().unwrap();
            let axis = placement.arrangement_point(&avatar).unwrap().cylinder;
            let radius = |x: glam::Vec3| {
                let r = x - axis.origin;
                (r - axis.axis * r.dot(axis.axis)).length()
            };
            let mut turned = 0;
            for (v, at) in mesh.positions.iter().enumerate() {
                if at.y <= 250.5 {
                    // The body of the piece does not move.
                    if at.y < 249.5 {
                        assert_eq!(flat[v], after[v]);
                    }
                    continue;
                }
                turned += 1;
                // 300 mm lies at 200 mm: as far down as it was up, over or under the body.
                assert!(after[v].y > flat[v].y);
                let out = radius(after[v]) - radius(flat[v]);
                assert!(
                    (f64::from(out) - angle.signum() * fold::TURNED_GAP * 1e-3).abs() < 2e-4,
                    "{angle}: {out}"
                );
            }
            assert!(turned > 0);
        }
    }

    #[test]
    fn a_partial_or_open_fold_starts_flat() {
        // A line that ends inside the piece, and a line at 90°.
        for (lines, angle) in [
            (vec![[p(50.0, 250.0), p(150.0, 250.0)]], 180.0),
            (vec![[p(0.5, 250.0), p(199.5, 250.0)]], 90.0),
        ] {
            let (mut engine, piece, ids) = engine(&lines);
            set(&mut engine, &ids, angle);
            let (_, flat, after, folds) = folded(&engine, piece);
            assert_eq!(flat, after, "{lines:?} {angle}");
            assert_eq!(folds.creases.len(), ids.len());
            assert!(folds.contacts.is_empty());
        }
    }

    #[test]
    fn a_flipped_piece_folds_toward_its_own_right_side() {
        let (mut engine, piece, lines) = engine(&[[p(0.5, 250.0), p(199.5, 250.0)]]);
        set(&mut engine, &lines, 90.0);
        let crease = folded(&engine, piece).3.creases[0].angle;
        let mut placement = engine.piece(piece).unwrap().placement().unwrap().clone();
        placement.flip = true;
        engine
            .apply(Command::SetPlacement { piece, placement })
            .unwrap();
        assert_eq!(folded(&engine, piece).3.creases[0].angle, -crease);
    }
}
