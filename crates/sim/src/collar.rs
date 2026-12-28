//! The hanging part of a collar, laid on the draped garment by geometry (v2 ticket 21): the leaf
//! of a shirt collar, or the whole of a flat collar.
//!
//! The drape holds a collar where it starts ([`ClothSetup::with_held`]) and sews the garment to
//! its stand or to its neck edge, so nothing hangs on the hanging part: its vertices away from the
//! neck edge can go anywhere with no effect on the drape. [`CollarLeaf::lay`] puts them on the
//! garment as it lies now. It reads only the garment (and the stand and the body), so the same
//! garment gives the same collar on the GPU and on the CPU.
//!
//! **How.** The neck edge is the line that the leaf hangs from. Round the neck's vertical axis,
//! from the center back to the center front, the leaf has [`COLUMNS`] columns. A column lies in the
//! vertical plane through the axis: it starts on the neck edge and goes on in steps, turned down
//! as far as the cloth under it (with a gap) and its own stiffness let it, as a stiff strip that
//! rests on what is below it: it bridges the folds of the garment. The turn of each step is then
//! smoothed from column to column, only toward the higher side, so that a narrow fold of the
//! garment shows as no dent. A vertex of the pattern, at a distance along the neck edge and a
//! distance across from it, goes to the point of the columns at that length of the leaf's own
//! level line from the center back and that length of the column: the leaf keeps its lengths along
//! the neck, so a shirt collar opens in a V at the front.
//!
//! Where a column bridges a hollow of the garment, the leaf is then drawn down toward it. Last, its
//! free edge is evened where the pattern's edge is straight, so that no vertex sticks out on a ridge
//! of the cloth, such as the shoulder seam's.
//!
//! Both sides of the neck are laid at once, on the garment of both sides mirrored onto one: the
//! collar is the same on the left and the right.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use glam::{Vec2, Vec3};
use toile_engine::{CollarKind, PieceId, Worn};

use crate::body::Body;
use crate::collide::nearest_on_triangle;
use crate::energy::spring_gap;
use crate::setup::{ClothSetup, PieceSlots, Spring, close_seams};

/// The columns from the center back to the center front, and one more.
const COLUMNS: usize = 61;

/// A tailored collar: how far apart its sections stand along its sewn edge, and the step of the
/// way out to its outer edge, m.
const ROW: f32 = 0.005;
const STEP_OUT: f32 = 0.005;
/// How far over the cloth its outer part lies, and near its sewn edge, m.
const OVER: f32 = 0.003;
const SEAT: f32 = 0.002;
/// Half the length of the sewn edge that a section is square to, m.
const SQUARE: f32 = 0.025;
/// How often the way of each section is evened with those beside it.
const SMOOTH_WAYS: usize = 60;
/// How stiff the curves along the collar are (see [`smooth_curve`]): the sewn edge and the top
/// of the stand, and the outer edge.
const BEND_EDGE: f64 = 30.0;
const BEND_OUTER: f64 = 150.0;
/// The share of half the sewn edge (from the center back) where the stand is whole, and where it
/// has gone to nothing: it goes down round the side of the neck into the gorge.
const STAND_TO: f32 = 0.3;
const STAND_END: f32 = 0.72;
/// The least a face of the cloth agrees with the body's direction under it (the cosine) for a
/// tailored collar to lie by the face's own.
const FOLD: f32 = 0.5;

/// How far off the neck the top of the stand is, m.
const HUG: f32 = 0.006;
/// How far out the collar rolls over at the top of its stand, and how much a flat part of it
/// stands off the cloth midway, m.
const ROLL: f32 = 0.009;
const LOOSE: f32 = 0.002;
/// The steps of a section of the fall, and of a whole section, and how often its corner is
/// rounded.
const SECTION: usize = 24;
const ACROSS: usize = 40;
const ROUNDS: usize = 6;

/// The step of a column, m.
const STEP: f32 = 0.003;

/// The distance that the leaf keeps over the cloth under it, m: more than the garment's facets
/// stick out between the leaf's own vertices (its mesh edges are about 1 to 2 cm), so that no
/// cloth comes through it.
const GAP: f32 = 0.0025;

/// The way from the neck edge over which the leaf rises to its gap, m.
const RISE: f32 = 0.012;

/// The half width of a column: the cloth this near to its plane is under it, m.
const SLAB: f32 = 0.0035;

/// The columns on each side that the smoothing takes.
const SMOOTH: usize = 1;

/// The spacing of the points taken on the garment's triangles, m.
const SAMPLE: f32 = 0.004;

/// The farthest that a column looks for cloth from where it is, m.
const REACH: f32 = 0.08;

/// How much farther from the middle the front edge of a folded collar is for each metre down from
/// its fold, and the angle that it takes from its column there about (used for the length of the
/// columns only), radians.
const SPREAD: f32 = 0.45;
const SPREAD_ANGLE: f32 = 0.6;

/// The farthest that the leaf stays over the cloth where the columns bridge a hollow, m, and the
/// times that it is drawn down there.
const HOVER: f32 = 0.007;
const DRAWS: usize = 3;

/// The width of the seam at the neck edge (a seam allowance), m: no lift there.
const SEAM: f32 = 0.01;

/// The most that the lift of a vertex of a straight part of the free edge (where the cloth comes
/// through the leaf) is over the lift of the one beside it, m.
const TAPER: f32 = 0.002;

/// The passes that even the free edge, and how far a vertex goes in each (under 0.5, or the passes
/// would grow a bump instead).
const EVENINGS: usize = 6;
const EVEN: f32 = 0.35;

/// The most that one side then goes farther down than the other, m: where the garment is lower on
/// one side, the collar stays nearly alike on both.
const OWN_SIDE: f32 = 0.008;

/// The most that the garment's seam to the collar may be open for the leaf to be laid on the
/// garment, m: before that the garment is not yet round the neck.
const SEWN: f32 = 0.008;

/// How the leaf of a collar falls.
#[derive(Debug, Clone, Copy)]
struct Fall {
    /// The direction at the neck edge, radians below the level.
    start: f32,
    /// The most that it turns down in one step: over its fold (`fold` metres from the edge), and
    /// after it.
    fold: f32,
    turn: [f32; 2],
    /// The direction where nothing is under it, radians below the level.
    free: f32,
}

/// A shirt collar: it goes over the top of the stand with a small radius and then hangs straight
/// down, or a little toward the neck.
const FOLDED: Fall = Fall {
    start: -0.35,
    fold: 0.009,
    turn: [0.75, 0.22],
    free: 1.65,
};

/// A flat collar: it leaves the neckline along the body and follows what is under it.
const FLAT: Fall = Fall {
    start: 0.0,
    fold: 0.012,
    turn: [0.60, 0.35],
    free: 1.75,
};

/// One vertex of the leaf, away from its neck edge.
#[derive(Debug, Clone, Copy)]
struct Vertex {
    /// Its place along the neck edge from the center back, m: positive on the left side of the
    /// avatar (+x).
    along: f32,
    /// Its distance across from the neck edge, m.
    across: f32,
}

/// A place of the free edge where the pattern's edge is about straight: the laid edge is evened
/// there, so that one vertex does not stick out on a ridge of the cloth.
#[derive(Debug, Clone)]
struct Straight {
    /// The leaf's vertices at this place: one, or two where two pieces are sewn.
    at: Vec<u32>,
    /// The slots of the edge before and after it, and how far along from the first to the second
    /// it is in the pattern.
    ends: [u32; 2],
    part: f32,
}

/// Slots along a line, each with its length along it from a middle, m.
type Line = Vec<(f32, u32)>;

/// The hanging part of the collar of a cloth.
#[derive(Debug, Clone)]
pub struct CollarLeaf {
    slots: Vec<u32>,
    vertices: Vec<Vertex>,
    /// The neck edge at each column: the distance from the axis and the height.
    neck: Vec<Vec2>,
    /// The length of the neck edge from the center back to each column.
    along: Vec<f32>,
    /// The angle of the neck edge's end at the front, and its length from the center back.
    end: (f32, f32),
    /// The length of each column.
    lengths: Vec<f32>,
    /// The neighbours of each vertex in the leaf's mesh: the index of a vertex, or `None` for one
    /// of the neck edge.
    beside: Vec<Vec<Option<u32>>>,
    straight: Vec<Straight>,
    /// The triangles of the hanging pieces (slots).
    faces: Vec<[u32; 3]>,
    /// The axis: its z (x is 0).
    axis: f32,
    /// The triangles under the leaf: the garment's and the stand's.
    under: Vec<[u32; 3]>,
    /// The seam springs between the garment and the collar.
    seam: Vec<Spring>,
    /// The body under each column, as points in its plane: the garment may leave it bare.
    body: Vec<Vec<Vec2>>,
    /// The seam springs between hanging pieces (a flat collar's shoulder seams).
    joins: Vec<Spring>,
    /// The leaf's vertex of each of the cloth's slots, or `u32::MAX`.
    index: Vec<u32>,
    kind: CollarKind,
    /// A tailored collar: its sewn edge from one end to the other, each slot with its length
    /// along the line from the center back, m.
    line: Line,
    /// A tailored collar: the height of its stand at the center back, m.
    stand: f32,
    /// A tailored collar: the body that its stand is close to.
    skin: Option<Arc<Body>>,
}

impl CollarLeaf {
    /// The leaf of the collar in `setup`, or `None` without one. `worn`: `Engine::worn`.
    pub fn new(setup: &ClothSetup, worn: impl Fn(PieceId) -> Option<Worn>) -> Option<CollarLeaf> {
        // Asked once for each piece.
        let worn: Vec<Option<Worn>> = setup.pieces.iter().map(|p| worn(p.piece)).collect();
        let first = worn.iter().flatten().find(|w| w.hangs)?;
        let (kind, stood) = (first.collar, first.stand as f32);
        let worn: Vec<Option<bool>> = worn.iter().map(|w| w.map(|w| w.hangs)).collect();
        let hangs: Vec<_> = setup
            .pieces
            .iter()
            .zip(&worn)
            .filter_map(|(piece, &worn)| (worn == Some(true)).then_some(piece))
            .collect();
        let mut of = vec![None; setup.vertex_count()];
        for (index, piece) in setup.pieces.iter().enumerate() {
            for &slot in &piece.slots {
                of[slot as usize] = Some(index);
            }
        }
        let collar = |slot: u32| of[slot as usize].and_then(|i| worn[i]);
        let layers = setup.slot_layers();
        let layer = |slot: u32| layers[slot as usize];

        // The neck edge of each hanging piece: what is sewn to the cloth under it.
        let mut sewn = vec![false; setup.vertex_count()];
        let mut seam = Vec::new();
        let mut joins = Vec::new();
        for spring in &setup.springs {
            let corners = spring.slots();
            for &a in corners {
                if collar(a) == Some(true)
                    && corners
                        .iter()
                        .any(|&b| collar(b) != Some(true) && layer(b) < layer(a))
                {
                    sewn[a as usize] = true;
                }
            }
            if corners.iter().any(|&s| collar(s).is_some())
                && corners.iter().any(|&s| collar(s).is_none())
            {
                seam.push(*spring);
            }
            if corners.iter().all(|&s| collar(s) == Some(true)) {
                joins.push(*spring);
            }
        }
        let on_neck: Vec<Vec3> = setup
            .positions
            .iter()
            .zip(&sewn)
            .filter_map(|(&p, &sewn)| sewn.then_some(p))
            .collect();
        // Sewn to nothing under it (the garment is not on the avatar): there is no neck edge.
        if on_neck.is_empty() {
            return None;
        }
        let axis = {
            let z = on_neck.iter().map(|p| p.z);
            let (low, high) = z.fold((f32::MAX, f32::MIN), |(l, h), z| (l.min(z), h.max(z)));
            (low + high) / 2.0
        };

        // The neck edge round the neck, from the center back (angle 0) to the center front (π).
        let place = |p: Vec3| (angle(p, axis), Vec2::new(radius(p, axis), p.y));
        let points: Vec<(f32, Vec2)> = on_neck.iter().map(|&p| place(p)).collect();
        let neck: Vec<Vec2> = {
            let mut points = points;
            points.sort_by(|a, b| a.0.total_cmp(&b.0));
            // Past the ends of the edge the column holds the end.
            (0..COLUMNS)
                .map(|k| {
                    let at = column_angle(k);
                    let after = points.partition_point(|p| p.0 < at);
                    let (a, p) = points[after.saturating_sub(1)];
                    let (b, q) = points[after.min(points.len() - 1)];
                    let f = if b > a {
                        ((at - a) / (b - a)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    p.lerp(q, f)
                })
                .collect()
        };
        let mut along = vec![0.0f32];
        for k in 1..COLUMNS {
            let step = point(neck[k], column_angle(k), axis).distance(point(
                neck[k - 1],
                column_angle(k - 1),
                axis,
            ));
            along.push(along[k - 1] + step);
        }
        let along_at = |a: f32| at_angle(&along, a);
        let last = on_neck.iter().map(|&p| angle(p, axis)).fold(0.0, f32::max);
        let end = (last, along_at(last));

        // Each vertex as its place along the neck edge and its distance from it, in its pattern.
        let mut slots = Vec::new();
        let mut vertices = Vec::new();
        let pattern = |s: u32| Vec2::from_array(setup.pattern[s as usize]) * 1e-3;
        for piece in &hangs {
            let lines = boundary_lines(setup, piece.triangles.clone(), &sewn);
            if lines.is_empty() {
                continue;
            }
            for &slot in &piece.slots {
                if sewn[slot as usize] {
                    continue;
                }
                let p = pattern(slot);
                // The nearest place on the neck edge; past its ends the end segments go on.
                let mut best = (f32::MAX, 0.0, 0.0, Vec3::ZERO);
                for line in &lines {
                    for (i, w) in line.windows(2).enumerate() {
                        let (a, b) = (pattern(w[0]), pattern(w[1]));
                        let d = b - a;
                        let length = d.length().max(1e-6);
                        let free = (p - a).dot(d) / (length * length);
                        let near = p.distance(a + d * free.clamp(0.0, 1.0));
                        if near >= best.0 {
                            continue;
                        }
                        let low = if i == 0 { f32::MIN } else { 0.0 };
                        let high = if i + 2 == line.len() { f32::MAX } else { 1.0 };
                        let t = free.clamp(low, high);
                        let off = p.distance(a + d * t);
                        let past = (t - t.clamp(0.0, 1.0)).abs() * length;
                        let (from, to) = (
                            setup.positions[w[0] as usize],
                            setup.positions[w[1] as usize],
                        );
                        best = (near, off, past, from.lerp(to, t.clamp(0.0, 1.0)));
                    }
                }
                let (_, across, past, foot) = best;
                let along = along_at(angle(foot, axis)) + past;
                slots.push(slot);
                vertices.push(Vertex {
                    along: if foot.x < 0.0 { -along } else { along },
                    across,
                });
            }
        }
        if vertices.is_empty() {
            return None;
        }

        // A tailored collar is measured from the middle of its sewn edge.
        let mut line = Vec::new();
        let mut stand = 0.0;
        if kind == CollarKind::Tailored {
            let on_neck = neck_line(setup, &hangs, &sewn)?;
            for (slot, v) in slots.iter().zip(&mut vertices) {
                (v.along, v.across) = from_line(setup, &on_neck, *slot);
            }
            // Past the sewn edge the collar goes on along the gorge, the top of each lapel.
            let longest = vertices.iter().map(|v| v.along.abs()).fold(0.0, f32::max);
            let past = longest - on_neck[on_neck.len() - 1].0;
            line = with_garment_edges(setup, on_neck, past, &sewn, |s| collar(s).is_none());
            stand = stood;
        }

        // Each column is as long as the leaf is where it lies on it.
        let folded = kind == CollarKind::Folded;
        let deepest = vertices.iter().map(|v| v.across).fold(1e-6, f32::max);
        let widest = widest(&vertices, end.1, (deepest / STEP) as usize + 3);
        let mut lengths = vec![0.0f32; COLUMNS];
        for v in &vertices {
            let at = if folded {
                let part = v.along.abs() / widest[(v.across / STEP) as usize];
                angle_at(&along, part * end.1) * (1.0 - SPREAD_ANGLE / end.0 * v.across / deepest)
            } else {
                angle_at(&along, v.along.abs().min(end.1))
            };
            for (k, length) in lengths.iter_mut().enumerate() {
                if (column_angle(k) - at).abs() < 0.35 {
                    *length = length.max(v.across);
                }
            }
        }
        // A column that no vertex is near is as long as the ones beside it.
        for k in (1..COLUMNS).chain((0..COLUMNS - 1).rev()) {
            if lengths[k] == 0.0 {
                let beside = lengths[k.saturating_sub(1)].max(lengths[(k + 1).min(COLUMNS - 1)]);
                lengths[k] = beside;
            }
        }

        // The neighbours of each vertex in the mesh; `None` once for the neck edge.
        let mut index = vec![u32::MAX; setup.vertex_count()];
        for (i, &slot) in slots.iter().enumerate() {
            index[slot as usize] = i as u32;
        }
        let mut beside = vec![Vec::new(); vertices.len()];
        for t in &setup.triangles {
            for i in 0..3 {
                for (a, b) in [(i, (i + 1) % 3), ((i + 1) % 3, i)] {
                    let a = index[t.v[a] as usize];
                    if a != u32::MAX {
                        let b = Some(index[t.v[b] as usize]).filter(|&b| b != u32::MAX);
                        let near: &mut Vec<Option<u32>> = &mut beside[a as usize];
                        if !near.contains(&b) {
                            near.push(b);
                        }
                    }
                }
            }
        }

        let straight = straight_places(setup, &hangs, &sewn, &index);

        let faces = setup
            .triangles
            .iter()
            .filter(|t| collar(t.v[0]) == Some(true))
            .map(|t| [t.v[0], t.v[1], t.v[2]])
            .collect();
        let under = setup
            .triangles
            .iter()
            .filter(|t| collar(t.v[0]) != Some(true))
            .map(|t| [t.v[0], t.v[1], t.v[2]])
            .collect();
        let body = match &setup.body {
            Some(body) => body_below(body, &neck, &lengths, axis),
            None => Vec::new(),
        };
        Some(CollarLeaf {
            slots,
            vertices,
            neck,
            along,
            end,
            lengths,
            beside,
            straight,
            faces,
            axis,
            under,
            seam,
            body,
            joins,
            index,
            kind,
            line,
            stand,
            skin: setup.body.clone(),
        })
    }

    /// The slots that [`CollarLeaf::lay`] places.
    pub fn slots(&self) -> &[u32] {
        &self.slots
    }

    /// True once the garment is sewn to the collar in `x` (the positions of the cloth's slots): it
    /// is round the neck, and the leaf can be laid on it. False for positions of another cloth.
    pub fn is_sewn(&self, x: &[Vec3]) -> bool {
        x.len() == self.index.len()
            && self.seam.iter().all(|spring| {
                let gap = spring_gap(spring, [0, 1, 2].map(|k| x[spring.v[k] as usize]));
                gap.length() < SEWN
            })
    }

    /// The place of the slot `slot`: in `laid` for a vertex of the leaf, else in `x`.
    fn at(&self, x: &[Vec3], laid: &[Vec3], slot: u32) -> Vec3 {
        match self.index[slot as usize] {
            u32::MAX => x[slot as usize],
            i => laid[i as usize],
        }
    }

    /// Where the leaf's vertices go on the cloth at `x` (one position for each of the cloth's
    /// slots), in the order of [`CollarLeaf::slots`].
    pub fn lay(&self, x: &[Vec3]) -> Vec<Vec3> {
        if self.kind == CollarKind::Tailored {
            return self.tailored(x);
        }
        let longest = self.lengths.iter().copied().fold(0.0, f32::max);
        let deepest = self.vertices.iter().map(|v| v.across).fold(0.0, f32::max);
        let steps = (deepest / STEP) as usize + 2;
        let below = self.cloth_below(x, longest);
        let turns: Vec<Vec<f32>> = (0..COLUMNS)
            .map(|k| self.column(self.neck[k], &below[k], self.lengths[k], steps))
            .collect();
        let turns = smooth(&turns);
        // The points of the columns: `columns[k][j]`, `j` steps down the column `k`.
        let columns: Vec<Vec<Vec3>> = (0..COLUMNS)
            .map(|k| {
                let mut at = self.neck[k];
                std::iter::once(at)
                    .chain(turns[k].iter().map(|&turn| {
                        at += direction(turn) * STEP;
                        at
                    }))
                    .map(|p| point(p, column_angle(k), self.axis))
                    .collect()
            })
            .collect();
        // The point of level `j` at the angle `a`.
        let at_column = |j: usize, a: f32| {
            let at = (a / PI * (COLUMNS - 1) as f32).clamp(0.0, (COLUMNS - 1) as f32);
            let k = (at as usize).min(COLUMNS - 2);
            columns[k][j].lerp(columns[k + 1][j], at - k as f32)
        };
        let folded = self.kind == CollarKind::Folded;
        // A folded collar: the leaf's farthest place from the center back at each level, and the
        // lengths of its level lines.
        let widest = widest(&self.vertices, self.end.1, steps + 1);
        let lines: Vec<Vec<f32>> = (0..=steps)
            .map(|j| {
                let mut length = 0.0;
                (0..COLUMNS)
                    .map(|k| {
                        if k > 0 {
                            length += columns[k][j].distance(columns[k - 1][j]);
                        }
                        length
                    })
                    .collect()
            })
            .collect();
        // Where the front edge ends at each level: as far from the middle as the V of the collar
        // is wide there.
        let middle = self.neck[COLUMNS - 1].x * self.end.0.sin();
        let ends: Vec<f32> = (0..=steps)
            .map(|j| {
                let want = (middle + SPREAD * j as f32 * STEP).abs();
                let mut a = self.end.0;
                while a > PI / 2.0 && at_column(j, a).x < want {
                    a -= 0.01;
                }
                a
            })
            .collect();
        let place = |j: usize, along: f32| {
            if !folded {
                return at_column(j, angle_at(&self.along, along.min(self.end.1)));
            }
            // Evenly along the level line, from the center back to the front edge.
            let line = &lines[j];
            let at = ends[j] / PI * (COLUMNS - 1) as f32;
            let k = (at as usize).min(COLUMNS - 2);
            let whole = line[k] + (line[k + 1] - line[k]) * (at - k as f32);
            let along = (along / widest[j]).min(1.0) * whole;
            let k = line.partition_point(|&l| l < along).clamp(1, COLUMNS - 1);
            let f = ((along - line[k - 1]) / (line[k] - line[k - 1]).max(1e-9)).clamp(0.0, 1.0);
            columns[k - 1][j].lerp(columns[k][j], f)
        };
        let laid = self
            .vertices
            .iter()
            .map(|v| {
                let at = (v.across / STEP).min((steps - 1) as f32);
                let j = at as usize;
                let along = v.along.abs();
                let mut p = place(j, along).lerp(place(j + 1, along), at - j as f32);
                p.x = p.x.abs();
                p
            })
            .collect();
        // Down toward the cloth, first as one collar for both sides, then each side a little
        // toward its own.
        let mirror = Vec3::new(-1.0, 1.0, 1.0);
        let cloth: Vec<[Vec3; 3]> = self
            .under
            .iter()
            .map(|t| t.map(|s| x[s as usize]))
            .collect();
        let both: Vec<[Vec3; 3]> = cloth
            .iter()
            .flat_map(|at| [*at, at.map(|p| p * mirror)])
            .collect();
        let mut laid = self.draw_down(&both, laid);
        for (p, v) in laid.iter_mut().zip(&self.vertices) {
            p.x = p.x.copysign(v.along);
        }
        let laid = self
            .draw_down(&cloth, laid.clone())
            .into_iter()
            .zip(laid)
            .map(|(own, alike)| alike + (own - alike).clamp_length_max(OWN_SIDE))
            .collect();
        let laid = self.even_edge(x, &cloth, laid);
        let laid = self.lift(x, &cloth, laid);
        self.close(x, laid)
    }

    /// [`CollarLeaf::lay`] for a tailored collar. It is not laid vertex by vertex on the cloth:
    /// it is a smooth surface, given by sections along its sewn edge, and each vertex takes the
    /// point of that surface at its own length along the edge and its own distance from it in the
    /// pattern. A section goes from the sewn edge up the neck (the stand, close to it), rolls
    /// over and comes down (the fall) to its outer edge on the cloth. Every curve along the
    /// collar is smoothed, so no fold of the garment shows in it. The sewn edge and the stand are
    /// the same on both sides; the fall lies on the cloth of its own side, as a drape is not the
    /// same on both, and the two meet smoothly at the center back.
    fn tailored(&self, x: &[Vec3]) -> Vec<Vec3> {
        let mirror = Vec3::new(-1.0, 1.0, 1.0);
        let cloth: Vec<[Vec3; 3]> = self
            .under
            .iter()
            .map(|t| t.map(|s| x[s as usize]))
            .collect();
        let edge: Vec<(f32, Vec3)> = self.line.iter().map(|&(s, i)| (s, x[i as usize])).collect();
        let at_length = |s: f32| {
            let k = edge.partition_point(|p| p.0 < s).clamp(1, edge.len() - 1);
            let ((a, p), (b, q)) = (edge[k - 1], edge[k]);
            p.lerp(q, (s - a) / (b - a).max(1e-6))
        };
        let half = self.line.last().map_or(0.0, |p| p.0);
        let widest = self
            .vertices
            .iter()
            .map(|v| v.along.abs())
            .fold(0.0, f32::max)
            + ROW;
        let depth = self.vertices.iter().map(|v| v.across).fold(1e-3, f32::max);
        // The stations from a little past the center back (on the other side) to the widest.
        let first = -((SQUARE / ROW) as i32);
        let rows = (widest / ROW).ceil() as usize + 1 + (-first) as usize;
        let station = |k: usize| (first + k as i32) as f32 * ROW;
        // The sewn edge, both sides onto one, smooth.
        let mut neck: Vec<Vec3> = (0..rows)
            .map(|k| {
                let s = station(k);
                (at_length(s) + at_length(-s) * mirror) / 2.0
            })
            .collect();
        smooth_curve(&mut neck, BEND_EDGE);
        // Out from a line down the middle of the neck.
        let out = |p: Vec3| (p - Vec3::new(0.0, p.y - 0.06, self.axis)).normalize_or(Vec3::Y);
        let radial = |p: Vec3| Vec3::new(p.x, 0.0, p.z - self.axis).normalize_or(Vec3::NEG_Z);
        let smoothstep = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let stands: Vec<f32> = (0..rows)
            .map(|k| {
                let part = station(k).abs() / half.max(1e-6);
                self.stand * (1.0 - smoothstep((part - STAND_TO) / (STAND_END - STAND_TO)))
            })
            .collect();
        // The top of the stand: up from the edge and in toward the neck, a little off it.
        let mut top: Vec<Vec3> = (0..rows)
            .map(|k| {
                let whole = stands[k] / self.stand.max(1e-6);
                let up = neck[k] + Vec3::Y * stands[k];
                let Some(body) = &self.skin else {
                    return up;
                };
                let inward = -radial(up);
                let reach = Vec3::new(up.x, 0.0, up.z - self.axis).length();
                let mut close = up;
                let mut gone = 0.0;
                while gone < reach - 0.02 && body.obstacle(close).w > HUG {
                    close += inward * 0.001;
                    gone += 0.001;
                }
                body.push_out(up.lerp(close, (1.6 * whole).min(1.0)), HUG)
            })
            .collect();
        smooth_curve(&mut top, BEND_EDGE);
        // The sections over the cloth of one side of the garment, seen as the left one.
        let over = |own: &[[Vec3; 3]]| {
            let near = NearCloth::within(own, &neck, depth + 0.03);
            let surface = |p: Vec3| {
                near.surface(p, 0.04).map(|(q, n)| {
                    let n = if n.dot(out(q)) < 0.0 { -n } else { n };
                    // A face that turns far from the body under it takes the body's direction.
                    let body = self.skin.as_ref().map(|b| b.obstacle(q).truncate());
                    match body {
                        Some(body) if body != Vec3::ZERO && n.dot(body) < FOLD => (q, body),
                        _ => (q, n),
                    }
                })
            };
            // How far `p` must go along the cloth's normal to be `gap` over it.
            let short = |p: Vec3, gap: f32| {
                surface(p).map_or(Vec3::ZERO, |(q, n)| {
                    n * (gap - (p - q).dot(n)).clamp(0.0, 0.02)
                })
            };
            // The body's direction at `p`. The fall goes over the cloth, but steers by the
            // body, which is smooth: a vertex of the cloth that stands proud, or a fold, would
            // turn the fall of one side away, or stop it.
            let upward = |p: Vec3| {
                self.skin
                    .as_ref()
                    .map(|body| body.obstacle(p).truncate())
                    .filter(|n| *n != Vec3::ZERO)
                    .unwrap_or_else(|| out(p))
            };
            // The way of the fall: square to the edge, over the body, evened.
            let on_line = |k: f32| {
                let k = k.clamp(0.0, (rows - 1) as f32 - 1e-3);
                neck[k as usize].lerp(neck[k as usize + 1], k - k.floor())
            };
            let mut ways: Vec<Vec3> = (0..rows)
                .map(|k| {
                    let along = (on_line(k as f32 + SQUARE / ROW)
                        - on_line(k as f32 - SQUARE / ROW))
                    .normalize_or(Vec3::X);
                    upward(neck[k]).cross(along).normalize_or(Vec3::NEG_Y)
                })
                .collect();
            for _ in 0..SMOOTH_WAYS {
                let was = ways.clone();
                for k in 1..rows - 1 {
                    ways[k] = (was[k - 1] + was[k] * 2.0 + was[k + 1]).normalize_or(was[k]);
                }
            }
            // The outer edge: the fall's length out from the sewn edge, over the cloth.
            let mut outer: Vec<Vec3> = (0..rows)
                .map(|k| {
                    let length = (depth - stands[k]).max(STEP_OUT);
                    let steps = (length / STEP_OUT).ceil() as usize;
                    let step = length / steps as f32;
                    let mut dir = ways[k];
                    let mut at = neck[k];
                    for _ in 0..steps {
                        let mut to = at + dir * step;
                        if let Some((q, _)) = surface(to) {
                            let n = upward(to);
                            to += n * (q + n * OVER - to).dot(n);
                            let level = (dir - n * dir.dot(n)).normalize_or(dir);
                            dir = dir.lerp(level, 0.4).normalize_or(dir);
                        }
                        at = to;
                    }
                    at
                })
                .collect();
            smooth_curve(&mut outer, BEND_OUTER);
            for _ in 0..2 {
                let mut lift: Vec<Vec3> = outer.iter().map(|&p| short(p, OVER)).collect();
                smooth_curve(&mut lift, BEND_EDGE);
                for (p, up) in outer.iter_mut().zip(lift) {
                    *p += up;
                }
            }
            // The sections of the fall.
            let fall: Vec<Vec<Vec3>> = (0..rows)
                .map(|k| {
                    let whole = stands[k] / self.stand.max(1e-6);
                    let (from, to) = (top[k], outer[k]);
                    let third = |t: f32| {
                        let p = from.lerp(to, t);
                        p + surface(p).map_or_else(|| out(p), |(_, n)| n) * LOOSE
                    };
                    let roll = from + radial(from) * ROLL + Vec3::Y * ROLL * 0.5;
                    let down = to + radial(to) * ROLL * 0.5 + Vec3::Y * stands[k] * 0.55;
                    let p1 = third(1.0 / 3.0).lerp(roll, whole);
                    let p2 = third(2.0 / 3.0).lerp(down, whole);
                    (0..=SECTION)
                        .map(|j| {
                            let t = j as f32 / SECTION as f32;
                            let u = 1.0 - t;
                            from * (u * u * u)
                                + p1 * (3.0 * u * u * t)
                                + p2 * (3.0 * u * t * t)
                                + to * (t * t * t)
                        })
                        .collect()
                })
                .collect();
            // Where the cloth stands out through the fall, the fall goes round it, gently.
            let mut lifts: Vec<Vec<Vec3>> = (0..=SECTION)
                .map(|j| {
                    let gap = SEAT + (OVER - SEAT) * smoothstep(j as f32 / 6.0);
                    let need: Vec<Vec3> = (0..rows).map(|k| short(fall[k][j], gap)).collect();
                    // The most of its neighbours, so that smoothing leaves nothing under.
                    let mut most: Vec<Vec3> = (0..rows)
                        .map(|k| {
                            need[k.saturating_sub(2)..(k + 3).min(rows)].iter().fold(
                                Vec3::ZERO,
                                |a, &b| {
                                    if b.length_squared() > a.length_squared() {
                                        b
                                    } else {
                                        a
                                    }
                                },
                            )
                        })
                        .collect();
                    smooth_curve(&mut most, BEND_EDGE);
                    most
                })
                .collect();
            for _ in 0..3 {
                let was = lifts.clone();
                for j in 1..SECTION {
                    for k in 0..rows {
                        lifts[j][k] = (was[j - 1][k] + was[j][k] * 2.0 + was[j + 1][k]) / 4.0;
                    }
                }
            }
            // Each whole section from the sewn edge to the outer one, by distance in the pattern:
            // up the neck (in along the shoulder to the neck, then up), then the fall. Its corner at
            // the top is rounded, or the triangles would cross it in a saw edge.
            let sections: Vec<Vec<Vec3>> = fall
                .iter()
                .enumerate()
                .map(|(k, section)| {
                    let fallen: Vec<Vec3> = section
                        .iter()
                        .enumerate()
                        .map(|(j, &p)| p + lifts[j][k])
                        .collect();
                    let mut lengths = vec![0.0];
                    for w in fallen.windows(2) {
                        lengths.push(lengths[lengths.len() - 1] + w[0].distance(w[1]));
                    }
                    let h = stands[k];
                    let (from, to) = (neck[k], top[k]);
                    let turn = Vec3::new(to.x, from.y + 0.2 * (to.y - from.y), to.z);
                    let mut whole: Vec<Vec3> = (0..=ACROSS)
                        .map(|i| {
                            let across = depth * i as f32 / ACROSS as f32;
                            if across < h {
                                let t = across / h;
                                let p = from * ((1.0 - t) * (1.0 - t))
                                    + turn * (2.0 * t * (1.0 - t))
                                    + to * (t * t);
                                return match &self.skin {
                                    Some(body) => body.push_out(p, SEAT),
                                    None => p,
                                };
                            }
                            let part = ((across - h) / (depth - h).max(1e-6)).min(1.0);
                            let want = part * lengths[SECTION];
                            let j = lengths.partition_point(|&l| l < want).clamp(1, SECTION);
                            let f =
                                (want - lengths[j - 1]) / (lengths[j] - lengths[j - 1]).max(1e-9);
                            fallen[j - 1].lerp(fallen[j], f.clamp(0.0, 1.0))
                        })
                        .collect();
                    for _ in 0..ROUNDS {
                        let was = whole.clone();
                        for i in 1..ACROSS {
                            whole[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0;
                        }
                    }
                    whole
                })
                .collect();
            sections
        };
        let other: Vec<[Vec3; 3]> = cloth.iter().map(|at| at.map(|p| p * mirror)).collect();
        let sides = [over(&cloth), over(&other)];
        let point = |sections: &[Vec<Vec3>], k: usize, across: f32| {
            let i = (across / depth * ACROSS as f32).clamp(0.0, ACROSS as f32 - 1e-3);
            sections[k][i as usize].lerp(sections[k][i as usize + 1], i - i.floor())
        };
        self.vertices
            .iter()
            .map(|v| {
                let k = (v.along.abs() / ROW - first as f32).clamp(0.0, (rows - 1) as f32 - 1e-3);
                let k0 = k as usize;
                let [own, other] = sides.each_ref().map(|sections| {
                    point(sections, k0, v.across)
                        .lerp(point(sections, k0 + 1, v.across), k - k0 as f32)
                });
                // The two sides meet smoothly at the center back.
                let mut p = other.lerp(own, smoothstep(v.along / (2.0 * SQUARE) + 0.5));
                p.x = p.x.abs().copysign(v.along);
                // Never inside the body, wherever the cloth under it is.
                match &self.skin {
                    Some(body) => body.push_out(p, SEAT),
                    None => p,
                }
            })
            .collect()
    }

    /// Closes the seams between the hanging pieces: the columns lay each piece's vertices by
    /// themselves, so the two sides of a seam end a few millimetres apart, and the garment would
    /// show through the slit.
    fn close(&self, x: &[Vec3], mut laid: Vec<Vec3>) -> Vec<Vec3> {
        let mut all = x.to_vec();
        for (&slot, &p) in self.slots.iter().zip(&laid) {
            all[slot as usize] = p;
        }
        // A vertex of the neck edge stays.
        close_seams(&self.joins, &mut all, |spring, k| {
            self.index[spring.v[k] as usize] != u32::MAX
        });
        for (&slot, p) in self.slots.iter().zip(&mut laid) {
            *p = all[slot as usize];
        }
        laid
    }

    /// Lifts the leaf where `cloth` comes through it between its vertices.
    fn lift(&self, x: &[Vec3], cloth: &[[Vec3; 3]], mut laid: Vec<Vec3>) -> Vec<Vec3> {
        let near = NearCloth::around(cloth, &laid);
        for _ in 0..2 {
            let mut lifts = vec![Vec3::ZERO; laid.len()];
            for face in &self.faces {
                let [a, b, c] = face.map(|s| self.at(x, &laid, s));
                let middle = (a + b + c) / 3.0;
                let mut out = (b - a).cross(c - a).normalize_or_zero();
                if out.dot(middle - Vec3::new(0.0, middle.y - 0.05, self.axis)) < 0.0 {
                    out = -out;
                }
                // How far each corner is from the neck edge, in the pattern.
                let [i, j, k] = face.map(|s| {
                    let v = self.index[s as usize] as usize;
                    self.vertices.get(v).map_or(0.0, |v| v.across)
                });
                for (p, from_neck) in [
                    (middle, (i + j + k) / 3.0),
                    ((a + b) / 2.0, (i + j) / 2.0),
                    ((b + c) / 2.0, (j + k) / 2.0),
                    ((c + a) / 2.0, (k + i) / 2.0),
                ] {
                    // In the seam allowance the two cloths are one seam, and the neck edge does
                    // not move: a lift there only makes a spike beside it.
                    if from_neck < SEAM {
                        continue;
                    }
                    let Some(far) = near.over(p, out, 0.009) else {
                        continue;
                    };
                    for &s in face {
                        let i = self.index[s as usize] as usize;
                        if let Some(lift) = lifts.get_mut(i)
                            && lift.length() < far + 0.001
                        {
                            *lift = out * (far + 0.001);
                        }
                    }
                }
            }
            if self.kind != CollarKind::Folded {
                self.taper(&mut lifts);
            }
            for (p, lift) in laid.iter_mut().zip(lifts) {
                *p += lift;
            }
        }
        laid
    }

    /// For a flat collar (a folded one stands farther from the cloth with it, past its limit).
    /// Where a vertex of a straight part of the free edge is lifted, the ones beside it along the
    /// edge go up with it, to within [`TAPER`] of its lift: one vertex lifted by itself sticks
    /// out of the edge as a spike. A lift only grows, so what was clear of the cloth stays clear.
    fn taper(&self, lifts: &mut [Vec3]) {
        let was = lifts.to_vec();
        for straight in &self.straight {
            for &i in &straight.at {
                let lift = was[i as usize];
                for end in straight.ends {
                    let beside = self.index[end as usize] as usize;
                    let least = lift.length() - TAPER;
                    if let Some(other) = lifts.get_mut(beside)
                        && other.length() < least
                    {
                        *other = lift.normalize_or_zero() * least;
                    }
                }
            }
        }
    }

    /// Evens the free edge of `laid` where the pattern's edge is about straight, and takes the mesh
    /// beside it half the way along, without going nearer than [`GAP`] to `cloth`. What is evened
    /// is how much a vertex bends out of the line of its two neighbours unlike they do: a vertex
    /// that sticks out goes back, and a smooth curve stays where it is. `x`: the cloth's positions
    /// (for the ends of the edge that the drape holds).
    fn even_edge(&self, x: &[Vec3], cloth: &[[Vec3; 3]], mut laid: Vec<Vec3>) -> Vec<Vec3> {
        let near = NearCloth::around(cloth, &laid);
        // Where `to` must be for a vertex at `from` to stay on its side of the cloth, not nearer to
        // it than the gap, and not farther from it than it was (or than it may hover).
        let clear = |from: Vec3, mut to: Vec3| {
            let Some((far_from, was)) = near.nearest(from, 0.04) else {
                return to;
            };
            let out = (from - was).normalize_or_zero();
            let most = far_from.max(HOVER);
            for _ in 0..2 {
                let Some((far, q)) = near.nearest(to, 0.04) else {
                    break;
                };
                if (to - q).dot(out) < 0.0 {
                    to = q + out * GAP;
                } else if far < GAP || far > most {
                    to = q + (to - q).normalize_or(out) * far.clamp(GAP, most);
                }
            }
            to
        };
        // For each straight place: where it is, and how far it is out of its neighbours' line.
        let mut of_slot = vec![None; x.len()];
        for (s, straight) in self.straight.iter().enumerate() {
            for &i in &straight.at {
                of_slot[self.slots[i as usize] as usize] = Some(s);
            }
        }
        for _ in 0..EVENINGS {
            let at = |slot: u32| self.at(x, &laid, slot);
            let out: Vec<(Vec3, Vec3)> = self
                .straight
                .iter()
                .map(|straight| {
                    let p = straight.at.iter().map(|&i| laid[i as usize]).sum::<Vec3>()
                        / straight.at.len() as f32;
                    let line = at(straight.ends[0]).lerp(at(straight.ends[1]), straight.part);
                    (p, p - line)
                })
                .collect();
            let mut moves = vec![None; laid.len()];
            for (straight, &(p, bend)) in self.straight.iter().zip(&out) {
                // An end that is no straight place (a corner, the neck edge) has no bend.
                let [a, b] = straight
                    .ends
                    .map(|slot| of_slot[slot as usize].map(|s| out[s].1));
                let Some(beside) = a.or(b) else {
                    continue;
                };
                let usual = (a.unwrap_or(beside) + b.unwrap_or(beside)) / 2.0;
                let to = clear(p, p - (bend - usual) * EVEN);
                for &i in &straight.at {
                    moves[i as usize] = Some(to - laid[i as usize]);
                }
            }
            let by: Vec<Vec3> = (0..laid.len())
                .map(|i| {
                    if let Some(by) = moves[i] {
                        return by;
                    }
                    let edge: Vec<Vec3> = self.beside[i]
                        .iter()
                        .filter_map(|n| moves[(*n)? as usize])
                        .collect();
                    edge.iter().sum::<Vec3>() / (2 * edge.len().max(1)) as f32
                })
                .collect();
            for ((p, by), moved) in laid.iter_mut().zip(by).zip(moves) {
                if by != Vec3::ZERO {
                    *p = if moved.is_some() {
                        *p + by
                    } else {
                        clear(*p, *p + by)
                    };
                }
            }
        }
        laid
    }

    /// Draws the places of `laid` that are more than [`HOVER`] over `cloth` toward it, each pull
    /// evened with those of the places beside it.
    fn draw_down(&self, cloth: &[[Vec3; 3]], mut laid: Vec<Vec3>) -> Vec<Vec3> {
        let near = NearCloth::around(cloth, &laid);
        // Each vertex's last place and what is nearest to it: most do not move.
        let mut last: Vec<Option<Looked>> = vec![None; laid.len()];
        for _ in 0..DRAWS {
            let pulls: Vec<Vec3> = laid
                .iter()
                .zip(&mut last)
                .map(|(&p, last)| {
                    let found = match *last {
                        Some((at, found)) if at == p => found,
                        _ => near.nearest(p, 0.04),
                    };
                    *last = Some((p, found));
                    // Far from all cloth (over 4 cm) there is nothing to lie on.
                    match found {
                        Some((far, q)) if far > HOVER => (q - p) * ((far - HOVER) / far),
                        _ => Vec3::ZERO,
                    }
                })
                .collect();
            for (i, p) in laid.iter_mut().enumerate() {
                // A place that is near the cloth stays: it must not be drawn into it.
                if pulls[i] == Vec3::ZERO {
                    continue;
                }
                let near = &self.beside[i];
                let sum: Vec3 = near
                    .iter()
                    .map(|n| n.map_or(Vec3::ZERO, |n| pulls[n as usize]))
                    .sum();
                *p += (pulls[i] + sum / near.len().max(1) as f32) / 2.0;
            }
        }
        laid
    }

    /// The cloth and the body under each column, as points in its plane (the distance from the
    /// axis and the height). The two sides of the neck are one.
    fn cloth_below(&self, x: &[Vec3], longest: f32) -> Vec<Vec<Vec2>> {
        let mut below = vec![Vec::new(); COLUMNS];
        let top = self.neck.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let bottom = self.neck.iter().map(|p| p.y).fold(f32::MAX, f32::min) - longest - 0.02;
        let wide = self.neck.iter().map(|p| p.x).fold(0.0, f32::max) + longest + 0.02;
        let step = PI / (COLUMNS - 1) as f32;
        let mut add = |p: Vec3| {
            let r = radius(p, self.axis);
            if p.y < bottom || p.y > top + 0.03 || r > wide {
                return;
            }
            let a = angle(p, self.axis);
            let reach = (SLAB / r.max(0.02)).min(0.25);
            let first = ((a - reach) / step).ceil().max(0.0) as usize;
            let last = (((a + reach) / step).floor().max(0.0) as usize).min(COLUMNS - 1);
            for column in below.iter_mut().take(last + 1).skip(first) {
                column.push(Vec2::new(r, p.y));
            }
        };
        for t in &self.under {
            let [a, b, c] = t.map(|s| x[s as usize]);
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            if high.y < bottom
                || low.y > top + 0.03
                || radius((low + high) / 2.0, self.axis) > wide + 0.05
            {
                continue;
            }
            let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
            let n = (longest / SAMPLE).ceil().clamp(1.0, 24.0) as usize;
            for i in 0..=n {
                for j in 0..=n - i {
                    let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                    add(a + (b - a) * u + (c - a) * v);
                }
            }
        }
        for (column, bare) in below.iter_mut().zip(&self.body) {
            column.extend_from_slice(bare);
        }
        below
    }

    /// The direction of each step of the column that starts at `from`, radians below the level.
    fn column(&self, from: Vec2, below: &[Vec2], length: f32, steps: usize) -> Vec<f32> {
        let fall = match self.kind {
            CollarKind::Folded => FOLDED,
            CollarKind::Flat | CollarKind::Tailored => FLAT,
        };
        // The cloth that can stop the column, each place with the gap kept from it: not at the
        // neck edge, not above the fold, and not farther than the column is long.
        let below: Vec<(Vec2, f32)> = below
            .iter()
            .filter_map(|&q| {
                let from_neck = q.distance(from);
                (from_neck >= 0.004 && from_neck <= length + GAP + 1e-4 && q.y <= from.y + GAP)
                    .then(|| (q, GAP * (from_neck / RISE).min(1.0)))
            })
            .collect();
        let mut at = from;
        let mut turn = fall.start;
        (0..steps)
            .map(|j| {
                let left = length - j as f32 * STEP;
                // Past its end the column goes on straight.
                if left < 0.0 {
                    return turn;
                }
                let reach = (left + GAP).min(REACH);
                let limit = fall.turn[usize::from(j as f32 * STEP >= fall.fold)];
                let mut most = (turn + limit).min(fall.free);
                for &(q, gap) in &below {
                    let v = q - at;
                    let far = v.length_squared();
                    if far > reach * reach || far < 1e-8 {
                        continue;
                    }
                    let toward = (-v.y).atan2(v.x);
                    // Behind the column.
                    if !(-0.8..=2.5).contains(&toward) {
                        continue;
                    }
                    let far = far.sqrt();
                    let over = if far > gap {
                        (gap / far).asin()
                    } else {
                        FRAC_PI_2
                    };
                    most = most.min(toward - over);
                }
                turn = most.max(-1.4);
                at += direction(turn) * STEP;
                turn
            })
            .collect()
    }
}

/// The body under each column of a collar whose neck edge is `neck` and whose columns are
/// `lengths` long, as points in the column's plane: below the fold only (the neck above it is not
/// under the leaf).
fn body_below(body: &Body, neck: &[Vec2], lengths: &[f32], axis: f32) -> Vec<Vec<Vec2>> {
    let longest = lengths.iter().copied().fold(0.0, f32::max);
    let wide = neck.iter().map(|p| p.x).fold(0.0, f32::max) + longest + 0.02;
    (0..COLUMNS)
        .map(|k| {
            let angle = column_angle(k);
            let clear = |p: Vec2| body.obstacle(point(p, angle, axis)).w > 0.001;
            let top = neck[k].y - 0.008;
            let mut points = Vec::new();
            // Where a line from the clear air at `from` first meets the body, going `step` by
            // `step`.
            let mut meet = |from: Vec2, step: Vec2| {
                if !clear(from) {
                    return;
                }
                let mut outside = from;
                for _ in 0..24 {
                    let mut inside = outside + step;
                    if clear(inside) {
                        outside = inside;
                        continue;
                    }
                    for _ in 0..5 {
                        let middle = (inside + outside) / 2.0;
                        if clear(middle) {
                            outside = middle;
                        } else {
                            inside = middle;
                        }
                    }
                    points.push(outside);
                    return;
                }
            };
            // Its chest and back from the side, its shoulders from above.
            let mut y = top;
            while y > neck[k].y - longest - 0.01 {
                meet(Vec2::new(wide, y), Vec2::new(-0.006, 0.0));
                y -= 0.005;
            }
            let mut r = 0.03;
            while r < wide {
                meet(Vec2::new(r, top), Vec2::new(0.0, -0.006));
                r += 0.005;
            }
            points
        })
        .collect()
}

/// A vertex's last place and what was nearest to it there.
type Looked = (Vec3, Option<(f32, Vec3)>);

/// A triangle of the cloth with the middle and the radius of a sphere round it.
type NearTriangle = ([Vec3; 3], Vec3, f32);

/// Triangles that lie together: a sphere round them and their end in the list.
type Cluster = (Vec3, f32, usize);

/// The most triangles of a cluster.
const CLUSTER: usize = 12;

/// The triangles of the cloth near some places, each with a sphere round it (to pass the far ones
/// fast).
struct NearCloth(Vec<NearTriangle>, Vec<Cluster>, Vec<u32>);

impl NearCloth {
    /// The triangles of `cloth` within 4 cm of the box of `places`.
    fn around(cloth: &[[Vec3; 3]], places: &[Vec3]) -> NearCloth {
        let (low, high) = places.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(l, h), &p| (l.min(p), h.max(p)),
        );
        let (low, high) = (low - Vec3::splat(0.04), high + Vec3::splat(0.04));
        let triangles = cloth
            .iter()
            .filter(|[a, b, c]| {
                a.max(*b).max(*c).cmpge(low).all() && a.min(*b).min(*c).cmple(high).all()
            })
            .map(|&[a, b, c]| {
                let middle = (a + b + c) / 3.0;
                let radius = middle
                    .distance(a)
                    .max(middle.distance(b))
                    .max(middle.distance(c));
                ([a, b, c], middle, radius)
            })
            .collect();
        NearCloth(triangles, Vec::new(), Vec::new())
    }

    /// How far over `p` the cloth is that lies over it along `out`, up to `most`.
    fn over(&self, p: Vec3, out: Vec3, most: f32) -> Option<f32> {
        let mut over: Option<f32> = None;
        for &([a, b, c], middle, radius) in &self.0 {
            let reach = most + radius;
            if p.distance_squared(middle) >= reach * reach {
                continue;
            }
            let (ab, ac) = (b - a, c - a);
            let q = out.cross(ac);
            let det = ab.dot(q);
            if det.abs() < 1e-12 {
                continue;
            }
            let from = p - a;
            let u = from.dot(q) / det;
            let r = from.cross(ab);
            let v = out.dot(r) / det;
            let t = ac.dot(r) / det;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < most {
                over = Some(over.map_or(t, |o| o.max(t)));
            }
        }
        over
    }

    /// The triangles of `cloth` within `by` of the box of `places`.
    fn within(cloth: &[[Vec3; 3]], places: &[Vec3], by: f32) -> NearCloth {
        let low = places.iter().fold(Vec3::MAX, |a, &b| a.min(b)) - Vec3::splat(by);
        let high = places.iter().fold(Vec3::MIN, |a, &b| a.max(b)) + Vec3::splat(by);
        let triangles: Vec<NearTriangle> = cloth
            .iter()
            .filter(|[a, b, c]| {
                a.min(*b).min(*c).cmple(high).all() && a.max(*b).max(*c).cmpge(low).all()
            })
            .map(|&[a, b, c]| {
                let middle = (a + b + c) / 3.0;
                let radius = [a, b, c].map(|p| p.distance(middle));
                ([a, b, c], middle, radius.into_iter().fold(0.0, f32::max))
            })
            .collect();
        let mut sorted: Vec<(NearTriangle, u32)> = triangles.into_iter().zip(0..).collect();
        let mut clusters = Vec::new();
        cluster(&mut sorted, 0, &mut clusters);
        let (triangles, places) = sorted.into_iter().unzip();
        NearCloth(triangles, clusters, places)
    }

    /// The nearest point of the cloth to `p` that is nearer than `within`, and the normal of its
    /// triangle there. Only of cloth made with [`NearCloth::within`].
    fn surface(&self, p: Vec3, within: f32) -> Option<(Vec3, Vec3)> {
        let mut near = (within, None);
        // The first of the garment's list wins a tie, as without clusters.
        let mut first = u32::MAX;
        let mut start = 0;
        for &(centre, round, end) in &self.1 {
            let reach = near.0 + round;
            let range = start..end;
            start = end;
            if p.distance_squared(centre) >= reach * reach {
                continue;
            }
            for (&([a, b, c], middle, radius), &place) in
                self.0[range.clone()].iter().zip(&self.2[range])
            {
                let reach = near.0 + radius;
                if p.distance_squared(middle) >= reach * reach {
                    continue;
                }
                let (_, wb, wc) = nearest_on_triangle(p, a, b, c);
                let q = a + (b - a) * wb + (c - a) * wc;
                let far = p.distance(q);
                if far < near.0 || (far == near.0 && place < first) {
                    near = (far, Some((q, (b - a).cross(c - a).normalize_or(Vec3::Y))));
                    first = place;
                }
            }
        }
        near.1
    }

    /// The nearest point of the cloth to `p` that is nearer than `within`, and its distance.
    fn nearest(&self, p: Vec3, within: f32) -> Option<(f32, Vec3)> {
        let mut near = (within, None);
        for &([a, b, c], middle, radius) in &self.0 {
            let reach = near.0 + radius;
            if p.distance_squared(middle) >= reach * reach {
                continue;
            }
            let (_, wb, wc) = nearest_on_triangle(p, a, b, c);
            let q = a + (b - a) * wb + (c - a) * wc;
            let far = p.distance(q);
            if far < near.0 {
                near = (far, Some(q));
            }
        }
        near.1.map(|q| (near.0, q))
    }
}

/// Sorts `triangles` (they begin at `from` of the whole list) into clusters of at most
/// [`CLUSTER`] that lie together, halving them across their widest side.
fn cluster(triangles: &mut [(NearTriangle, u32)], from: usize, clusters: &mut Vec<Cluster>) {
    let (low, high) = triangles.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), (t, _)| (low.min(t.1), high.max(t.1)),
    );
    if triangles.len() <= CLUSTER {
        let centre = (low + high) / 2.0;
        let round = triangles
            .iter()
            .map(|(t, _)| centre.distance(t.1) + t.2)
            .fold(0.0, f32::max);
        clusters.push((centre, round, from + triangles.len()));
        return;
    }
    let size = high - low;
    let axis = if size.x >= size.y && size.x >= size.z {
        0
    } else if size.y >= size.z {
        1
    } else {
        2
    };
    let half = triangles.len() / 2;
    triangles.select_nth_unstable_by(half, |a, b| a.0.1[axis].total_cmp(&b.0.1[axis]));
    let (first, second) = triangles.split_at_mut(half);
    cluster(first, from, clusters);
    cluster(second, from + half, clusters);
}

/// The places of the free edge of the hanging pieces where the pattern's edge is about straight.
/// Vertices sewn from one hanging piece to another are one place, so the edge goes on over such a
/// seam. `sewn`: the slots of the neck edge; `index`: the leaf's vertex of each slot.
fn straight_places(
    setup: &ClothSetup,
    hangs: &[&PieceSlots],
    sewn: &[bool],
    index: &[u32],
) -> Vec<Straight> {
    let count = setup.vertex_count();
    let mut hanging = vec![false; count];
    for piece in hangs {
        for &slot in &piece.slots {
            hanging[slot as usize] = true;
        }
    }
    // The slot that stands for each slot's place.
    let mut place: Vec<u32> = (0..count as u32).collect();
    let root = |place: &[u32], mut s: u32| {
        while place[s as usize] != s {
            s = place[s as usize];
        }
        s
    };
    for spring in &setup.springs {
        let corners = spring.slots();
        if corners.iter().all(|&s| hanging[s as usize]) {
            for &other in &corners[1..] {
                let (a, b) = (root(&place, corners[0]), root(&place, other));
                place[a.max(b) as usize] = a.min(b);
            }
        }
    }
    let place: Vec<u32> = (0..count as u32).map(|s| root(&place, s)).collect();
    // The sides of the mesh with their length in the pattern, and the angle of the mesh at each
    // place in the pattern.
    let mut sides = Vec::new();
    let mut angle = vec![0.0f32; count];
    let pattern = |s: u32| Vec2::from_array(setup.pattern[s as usize]);
    for piece in hangs {
        for t in piece.triangles.clone() {
            let v = setup.triangles[t as usize].v;
            for i in 0..3 {
                let (a, b, c) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
                let (from, to) = (place[a as usize], place[b as usize]);
                sides.push((from, to, pattern(a).distance(pattern(b))));
                angle[from as usize] += (pattern(b) - pattern(a))
                    .angle_to(pattern(c) - pattern(a))
                    .abs();
            }
        }
    }
    // The sides of one triangle only are the edge.
    let mut edge = vec![Vec::new(); count];
    for &(a, b, length) in &sides {
        let twins = sides
            .iter()
            .filter(|&&(c, d, _)| (c, d) == (a, b) || (c, d) == (b, a))
            .count();
        if twins == 1 {
            edge[a as usize].push((b, length));
            edge[b as usize].push((a, length));
        }
    }
    let mut at = vec![Vec::new(); count];
    let mut neck = vec![false; count];
    for slot in 0..count {
        if sewn[slot] {
            neck[place[slot] as usize] = true;
        } else if index[slot] != u32::MAX {
            at[place[slot] as usize].push(index[slot]);
        }
    }
    (0..count)
        .filter(|&s| !neck[s] && !at[s].is_empty() && (angle[s] - PI).abs() < 0.26)
        .filter_map(|s| match edge[s][..] {
            [(a, to_a), (b, to_b)] => Some(Straight {
                at: at[s].clone(),
                ends: [a, b],
                part: to_a / (to_a + to_b),
            }),
            _ => None,
        })
        .collect()
}

/// The leaf's farthest place from the center back at each of `levels` levels, a step apart, and at
/// least `least`.
fn widest(vertices: &[Vertex], least: f32, levels: usize) -> Vec<f32> {
    let mut widest = vec![least; levels];
    for v in vertices {
        let j = (v.across / STEP) as usize;
        for level in widest.iter_mut().take(j + 3).skip(j.saturating_sub(1)) {
            *level = level.max(v.along.abs());
        }
    }
    widest
}

/// The turns of the columns smoothed from column to column: at each place the highest (least
/// turned down) of the columns near it, then their mean. No column goes down farther than it could
/// alone.
fn smooth(turns: &[Vec<f32>]) -> Vec<Vec<f32>> {
    // Past the two ends the columns are those of the other side, mirrored.
    let mirror = |k: isize| {
        let last = turns.len() as isize - 1;
        (last - (last - k.abs()).abs()) as usize
    };
    let each = |of: &[Vec<f32>], f: fn(&[f32]) -> f32| -> Vec<Vec<f32>> {
        (0..of.len() as isize)
            .map(|k| {
                (0..of[0].len())
                    .map(|j| {
                        let near: Vec<f32> = (k - SMOOTH as isize..=k + SMOOTH as isize)
                            .map(|i| of[mirror(i)][j])
                            .collect();
                        f(&near)
                    })
                    .collect()
            })
            .collect()
    };
    let highest = each(turns, |near| near.iter().copied().fold(f32::MAX, f32::min));
    each(&highest, |near| {
        near.iter().sum::<f32>() / near.len() as f32
    })
}

/// The sides of the triangles `range` that are in one triangle only and join two slots of `of`, as
/// lines of slots end to end.
fn boundary_lines(setup: &ClothSetup, range: std::ops::Range<u32>, of: &[bool]) -> Vec<Vec<u32>> {
    let triangles = &setup.triangles[range.start as usize..range.end as usize];
    let sides = || {
        triangles
            .iter()
            .flat_map(|t| (0..3).map(move |i| (t.v[i], t.v[(i + 1) % 3])))
    };
    // The next slots of each slot along such sides: a side is in one triangle only if no other
    // one runs it the other way.
    let mut next = vec![Vec::new(); of.len()];
    for (a, b) in sides() {
        if of[a as usize] && of[b as usize] && !sides().any(|side| side == (b, a)) {
            next[a as usize].push(b);
            next[b as usize].push(a);
        }
    }
    let mut lines = Vec::new();
    let mut seen = vec![false; of.len()];
    // The ends of the lines first, then what is left (a closed line).
    let ends = (0..of.len()).filter(|&s| next[s].len() == 1);
    for start in ends.chain((0..of.len()).filter(|&s| !next[s].is_empty())) {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        let mut line = vec![start as u32];
        let mut at = start;
        while let Some(&to) = next[at].iter().find(|&&to| !seen[to as usize]) {
            seen[to as usize] = true;
            line.push(to);
            at = to as usize;
        }
        if line.len() > 1 {
            lines.push(line);
        }
    }
    lines
}

/// Smooths the points of a curve that are evenly spaced along it: the curve that is nearest to
/// them for its bending, `stiffness` times the sum of its second differences squared. Its ends
/// are free.
fn smooth_curve(points: &mut [Vec3], stiffness: f64) {
    let n = points.len();
    if n < 3 {
        return;
    }
    // Five diagonals: `a[i][k + 2 - i]` is row i, column k.
    let mut a = vec![[0.0f64; 5]; n];
    for row in &mut a {
        row[2] = 1.0;
    }
    for i in 1..n - 1 {
        let d = [(i - 1, 1.0), (i, -2.0), (i + 1, 1.0)];
        for (j, u) in d {
            for (k, v) in d {
                a[j][k + 2 - j] += stiffness * u * v;
            }
        }
    }
    let mut b: Vec<glam::DVec3> = points.iter().map(|p| p.as_dvec3()).collect();
    // Symmetric and positive definite: no pivoting.
    for i in 0..n {
        let end = (i + 3).min(n);
        for j in i + 1..end {
            let f = a[j][i + 2 - j] / a[i][2];
            for k in i..end {
                a[j][k + 2 - j] -= f * a[i][k + 2 - i];
            }
            let above = b[i];
            b[j] -= above * f;
        }
    }
    for i in (0..n).rev() {
        let end = (i + 3).min(n);
        let below: glam::DVec3 = (i + 1..end).map(|k| b[k] * a[i][k + 2 - i]).sum();
        b[i] = (b[i] - below) / a[i][2];
    }
    for (p, q) in points.iter_mut().zip(b) {
        *p = q.as_vec3();
    }
}

/// The sewn edge of a tailored collar, from one side of the avatar to the other: its slots with
/// their lengths from its middle in the pattern, m.
fn neck_line(setup: &ClothSetup, hangs: &[&PieceSlots], sewn: &[bool]) -> Option<Line> {
    let mut slots = hangs
        .iter()
        .flat_map(|piece| boundary_lines(setup, piece.triangles.clone(), sewn))
        .max_by_key(Vec::len)?;
    if setup.positions[slots[0] as usize].x > setup.positions[*slots.last()? as usize].x {
        slots.reverse();
    }
    let mut length = 0.0;
    let mut line = vec![(0.0, slots[0])];
    for w in slots.windows(2) {
        length += pattern_of(setup, w[0]).distance(pattern_of(setup, w[1]));
        line.push((length, w[1]));
    }
    line.iter_mut().for_each(|p| p.0 -= length / 2.0);
    Some(line)
}

/// `line` (a sewn neck edge) with the edge of the garment past each of its ends, `past` m of
/// it: the gorge along the top of a lapel. `garment`: true for a slot of the garment.
fn with_garment_edges(
    setup: &ClothSetup,
    line: Line,
    past: f32,
    sewn: &[bool],
    garment: impl Fn(u32) -> bool,
) -> Vec<(f32, u32)> {
    // The garment's slots that are sewn to the collar, and the one at each end.
    let mut to_collar = vec![false; setup.vertex_count()];
    let ends = [line[0].1, line[line.len() - 1].1];
    let mut beside = [None; 2];
    for spring in &setup.springs {
        let corners = spring.slots();
        for (end, &slot) in ends.iter().enumerate() {
            if corners.contains(&slot) {
                beside[end] = beside[end].or(corners.iter().copied().find(|&s| garment(s)));
            }
        }
        if corners.iter().any(|&s| sewn[s as usize]) {
            for &s in corners.iter().filter(|&&s| garment(s)) {
                to_collar[s as usize] = true;
            }
        }
    }
    let edge = |end: usize| -> Vec<(f32, u32)> {
        let Some(from) = beside[end] else {
            return Vec::new();
        };
        let Some(piece) = setup.pieces.iter().find(|p| p.slots.contains(&from)) else {
            return Vec::new();
        };
        let mut all = vec![false; setup.vertex_count()];
        piece.slots.iter().for_each(|&s| all[s as usize] = true);
        let outline = boundary_lines(setup, piece.triangles.clone(), &all);
        let Some((outline, at)) = outline.into_iter().find_map(|line| {
            let at = line.iter().position(|&s| s == from)?;
            Some((line, at))
        }) else {
            return Vec::new();
        };
        let n = outline.len();
        // The way round the outline that leaves the sewn part: the one with fewer of its slots
        // in the next few.
        let way = |step: usize| (1..n).map(move |i| (at + i * step) % n);
        let sewn_ahead = |step: usize| {
            way(step)
                .take(6)
                .filter(|&i| to_collar[outline[i] as usize])
                .count()
        };
        let step = if sewn_ahead(1) <= sewn_ahead(n - 1) {
            1
        } else {
            n - 1
        };
        let mut length = 0.0;
        let mut last = from;
        let mut out = Vec::new();
        for i in way(step) {
            let slot = outline[i];
            if to_collar[slot as usize] {
                continue;
            }
            length += pattern_of(setup, last).distance(pattern_of(setup, slot));
            last = slot;
            out.push((length, slot));
            if length >= past {
                break;
            }
        }
        out
    };
    let (start, finish) = (line[0].0, line[line.len() - 1].0);
    let mut whole: Vec<(f32, u32)> = edge(0).iter().rev().map(|&(s, i)| (start - s, i)).collect();
    whole.extend_from_slice(&line);
    whole.extend(edge(1).iter().map(|&(s, i)| (finish + s, i)));
    whole
}

/// The place of a slot in its piece's pattern, m.
fn pattern_of(setup: &ClothSetup, slot: u32) -> Vec2 {
    Vec2::from_array(setup.pattern[slot as usize]) * 1e-3
}

/// Where a vertex of the leaf is from the sewn edge `line` in the pattern: its length along it
/// from the middle and its distance from it. Past its ends the end segments go on.
fn from_line(setup: &ClothSetup, line: &[(f32, u32)], slot: u32) -> (f32, f32) {
    let p = pattern_of(setup, slot);
    let mut best = (f32::MAX, 0.0, 0.0);
    for (i, w) in line.windows(2).enumerate() {
        let (a, b) = (pattern_of(setup, w[0].1), pattern_of(setup, w[1].1));
        let d = b - a;
        let free = (p - a).dot(d) / d.length_squared().max(1e-12);
        let near = p.distance(a + d * free.clamp(0.0, 1.0));
        if near < best.0 {
            let low = if i == 0 { f32::MIN } else { 0.0 };
            let high = if i + 2 == line.len() { f32::MAX } else { 1.0 };
            let t = free.clamp(low, high);
            best = (near, w[0].0 + (w[1].0 - w[0].0) * t, p.distance(a + d * t));
        }
    }
    (best.1, best.2)
}

/// The length of the neck edge from the center back to the angle `a`.
fn at_angle(along: &[f32], a: f32) -> f32 {
    let at = (a / PI * (COLUMNS - 1) as f32).clamp(0.0, (COLUMNS - 1) as f32);
    let k = (at as usize).min(COLUMNS - 2);
    along[k] + (along[k + 1] - along[k]) * (at - k as f32)
}

/// The angle where the neck edge is `length` long from the center back.
fn angle_at(along: &[f32], length: f32) -> f32 {
    let k = along.partition_point(|&l| l < length).clamp(1, COLUMNS - 1);
    let f = ((length - along[k - 1]) / (along[k] - along[k - 1]).max(1e-9)).clamp(0.0, 1.0);
    column_angle(k - 1) + (column_angle(k) - column_angle(k - 1)) * f
}

/// The angle of `p` round the axis at `z = axis`, from the back (0) to the front (π), the same on
/// both sides.
fn angle(p: Vec3, axis: f32) -> f32 {
    p.x.abs().atan2(axis - p.z)
}

/// The distance of `p` from the axis.
fn radius(p: Vec3, axis: f32) -> f32 {
    p.x.hypot(p.z - axis)
}

fn column_angle(k: usize) -> f32 {
    PI * k as f32 / (COLUMNS - 1) as f32
}

/// The place `p` (the distance from the axis, the height) at the angle of a column, on the left
/// side (+x).
fn point(p: Vec2, angle: f32, axis: f32) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    Vec3::new(p.x * sin, p.y, axis - p.x * cos)
}

/// The step of a column that is turned `turn` radians below the level.
fn direction(turn: f32) -> Vec2 {
    let (sin, cos) = turn.sin_cos();
    Vec2::new(cos, -sin)
}

#[cfg(test)]
mod smooth_tests {
    use super::*;

    #[test]
    fn a_smooth_curve_keeps_a_straight_line_and_takes_out_a_zigzag() {
        let line = |k: usize| Vec3::new(k as f32 * 0.01, 0.2, 0.0);
        let mut straight: Vec<Vec3> = (0..40).map(line).collect();
        smooth_curve(&mut straight, 100.0);
        for (k, p) in straight.iter().enumerate() {
            assert!(p.distance(line(k)) < 1e-6, "{k}: {p}");
        }
        let jag = |k: usize| Vec3::Y * if k.is_multiple_of(2) { 0.003 } else { -0.003 };
        let mut zigzag: Vec<Vec3> = (0..40).map(|k| line(k) + jag(k)).collect();
        smooth_curve(&mut zigzag, 30.0);
        for (k, p) in zigzag.iter().enumerate() {
            // Its ends are free: they keep a little of it.
            let most = if (5..35).contains(&k) { 2e-4 } else { 1e-3 };
            assert!(p.distance(line(k)) < most, "{k}: {p}");
        }
    }
}
