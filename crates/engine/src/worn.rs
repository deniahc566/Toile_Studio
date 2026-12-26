//! Pieces worn round the neck (v2 ticket 21): the folded collars. A piece of a collar detail says
//! so in its JSON (`"worn": { "slope": degrees }`), and it starts round the neck
//! of the avatar in place of the flat strip that the torso's wrap cylinder (45 cm in radius) made of
//! it. Its neck edge (what is sewn to pieces of a lower layer) goes round a ring, and the piece goes
//! from the ring at `slope` from straight up: 0 is a stand, up the neck; more than 90 hangs, as the
//! leaf of a shirt collar (165, down over the stand) or a flat collar (165, down over the shoulders).
//!
//! The ring is the neckline on the body: a little over the neck line at the nape, and as much lower
//! toward the front as the neck edges are long. So the garment is sewn where it rests by itself,
//! and its cloth does not bunch by the neck.
//!
//! Every worn piece is held where it starts: the drape sews the garment to it and does not move
//! it. A collar is stiffened with interfacing, and the drape cannot fold cloth into this shape. A
//! stand keeps the start shape. A piece that hangs is only here until the garment is round the neck:
//! then it is laid on the garment by geometry (`toile_sim::CollarLeaf`). So the collar is designed,
//! not simulated: it does not sag or wrinkle.
//!
//! Nothing is saved: what is worn comes from the design's recipe, and the neck edge from the seams.
//! The placement of a worn piece means: `point` which side of the neck it is centred on (the back,
//! or the front for `torso-front`), `shift.x` along the neck edge from there (to the right seen from
//! outside), `shift.y` up from the neck line, `offset` out from the neck.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use glam::{DVec2, DVec3, Vec3};
use toile_avatar::arrange::{ArrangementPoint, Cylinder};
use toile_avatar::{Avatar, Measurement, Shape};

use crate::Engine;
use crate::geometry::Point;
use crate::id::PieceId;
use crate::piece::Piece;
use crate::placement::{Placement, placed_positions};
use crate::template::detail;

/// The flatness of the neck edge's polyline, mm.
const TOLERANCE: f64 = 0.5;

/// How much higher than the neck line the neckline is at the back, m, under a collar stand and
/// under a flat collar, and the most that its front can be lower than its back. Chosen on drapes of
/// the shirt, the T-shirt and the dress: lower, the cloth of the shirt stands up in a ridge beside
/// the neck under a stand; higher, the seam at the center front of a flat collar stays open.
const NAPE: f64 = 0.02;
const FLAT_NAPE: f64 = 0.015;
const DEEPEST: f64 = 0.15;

/// The least distance from the body of a piece that hangs from the neck (a slope over 90°), m,
/// before it is laid on the garment. Such a piece goes down from the neck at its slope, and where
/// the shoulders are in its way it goes on out over them: its length stays. The values are assumed:
/// [`LEAF_CLEAR`] for a leaf that is folded down over its stand, [`FLAT_CLEAR`] for a flat collar.
const LEAF_CLEAR: f64 = 0.015;
const FLAT_CLEAR: f64 = 0.012;

/// The way over which a flat collar rises from its neckline on the body to its clearance, m
/// (assumed).
const RISE: f64 = 0.015;

/// The step of that walk, m.
const STEP: f64 = 0.002;

/// The least distance of the ring from the neck, m (assumed), for a neck edge that is hardly
/// longer than the neck's girth.
const LEAST_GAP: f64 = 0.003;

/// The steps of the ring's table from the side a piece is centred on to the other one.
const STEPS: usize = 60;

/// The rings made last are kept: see [`Ring::shared`].
const RINGS_KEPT: usize = 4;

/// How a piece is worn round the neck ([`Engine::worn`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Worn {
    /// The direction from its neck edge, degrees from straight up.
    pub slope: f64,
    pub layer: u32,
    /// It hangs (a slope over 90°): the leaf of a collar, or a flat collar. Else it stands.
    pub hangs: bool,
    /// The collar it is part of.
    pub collar: CollarKind,
    /// The share of the neckline that the collar does not go round (v2 ticket 25): a camp collar
    /// ends where the lapels begin. 0 for a collar that closes at the front.
    pub open: f64,
}

/// The kind of a collar of worn pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollarKind {
    /// It has a stand: what hangs is folded down over it (a shirt collar).
    Folded,
    /// No stand: the pieces sewn to the garment hang themselves (a flat collar).
    Flat,
    /// A flat collar that ends beside the lapels (v2 ticket 25, a camp collar, `"lies"`): it
    /// lies on the finished garment, shoulders and lapels, as it is drafted.
    Lies,
}

/// The collar that a worn piece is part of: the worn pieces of its design.
struct Collar<'a> {
    /// How the piece itself is worn.
    worn: Worn,
    /// The pieces of the lowest layer: the ones sewn to the garment.
    lowest: Vec<&'a Piece>,
}

/// Where a worn piece starts, but for its [`Ring`].
struct Neck {
    /// The circle as long as the ring, for a drag on the piece.
    point: ArrangementPoint,
    /// The length of the neck edges that close into the ring, m.
    around: f64,
    /// The piece's neck edge in its pattern, from left to right, mm.
    edge: Vec<DVec2>,
    worn: Worn,
}

/// The line that the neck edges of the worn pieces close into: the section of the neck, moved out
/// by the same distance all round so that it is as long as they are. At the angle `t` from the side
/// the pieces are centred on (0 to π, the same to the left and to the right), `radius[i]` is its
/// distance from the vertical axis, `height[i]` its height over the neck line and `length[i]` its
/// length from `t` = 0, m, for `t` = i π / [`STEPS`].
struct Ring {
    radius: Vec<f64>,
    height: Vec<f64>,
    length: Vec<f64>,
    /// The ring's length over the neck edges': 1, or a little more for edges hardly longer than
    /// the neck, which are stretched to close.
    stretch: f64,
}

impl Ring {
    /// The line of `around` metres that a neckline rests on: close to the body, at the nape
    /// `nape` over the neck line and lower toward the front, as low as its length needs.
    fn neckline(avatar: &Avatar, around: f64, front: bool, nape: f64) -> Ring {
        let (mut high, mut low) = (0.0, DEEPEST);
        for _ in 0..20 {
            let drop = (high + low) / 2.0;
            let ring = Ring::on(avatar, front, |forward| nape - drop * forward * forward);
            if ring.length() < around {
                high = drop;
            } else {
                low = drop;
            }
        }
        let drop = (high + low) / 2.0;
        let mut ring = Ring::on(avatar, front, |forward| nape - drop * forward * forward);
        ring.close(around);
        ring
    }

    /// [`Ring::neckline`], made once for the pieces of a collar: it depends on nothing but its
    /// arguments and takes long to make (some 30 000 distances to the body).
    fn shared(avatar: &Avatar, around: f64, front: bool, nape: f64) -> Rc<Ring> {
        type Kept = (Shape, (f64, bool, f64), Rc<Ring>);
        thread_local! {
            static RINGS: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
        }
        let shape = avatar.shape();
        let key = (around, front, nape);
        RINGS.with_borrow_mut(|rings| {
            if let Some((.., ring)) = rings.iter().find(|(of, at, _)| {
                *at == key
                    && of.measurements() == shape.measurements()
                    && of.factors() == shape.factors()
            }) {
                return ring.clone();
            }
            let ring = Rc::new(Ring::neckline(avatar, around, front, nape));
            if rings.len() == RINGS_KEPT {
                rings.remove(0);
            }
            rings.push((shape.clone(), key, ring.clone()));
            ring
        })
    }

    /// The body's surface at the heights `over` the neck line: `over` gets 1 at the front of the
    /// neck, 0 at its back.
    fn on(avatar: &Avatar, front: bool, over: impl Fn(f64) -> f64) -> Ring {
        let shape = avatar.shape();
        let line = shape.line_y(Measurement::Neck);
        let mut height = Vec::with_capacity(STEPS + 1);
        let mut body = Vec::with_capacity(STEPS + 1);
        for i in 0..=STEPS {
            let t = std::f64::consts::PI * i as f64 / STEPS as f64;
            // 1 at the front of the neck, 0 at its back.
            let forward = (1.0 + if front { t.cos() } else { -t.cos() }) / 2.0;
            let y = line + over(forward);
            let axis = DVec3::new(0.0, y, shape.torso_center_z(y));
            let out = DVec3::new(t.sin(), 0.0, if front { t.cos() } else { -t.cos() });
            // The neck's surface, by halving.
            let (mut inside, mut outside) = (0.0, 0.2);
            for _ in 0..24 {
                let middle = (inside + outside) / 2.0;
                if shape.distance(axis + out * middle) < 0.0 {
                    inside = middle;
                } else {
                    outside = middle;
                }
            }
            body.push(outside);
            height.push(y - line);
        }
        Ring {
            radius: body,
            height,
            length: Vec::new(),
            stretch: 1.0,
        }
    }

    /// Moves the ring [`LEAST_GAP`] out and makes its table of lengths.
    fn close(&mut self, around: f64) {
        self.length = self.lengths();
        self.radius.iter_mut().for_each(|r| *r += LEAST_GAP);
        self.stretch = 2.0 * self.length[STEPS] / around;
    }

    /// The length of the whole line [`LEAST_GAP`] outside this one.
    fn length(&self) -> f64 {
        2.0 * self.lengths()[STEPS]
    }

    fn lengths(&self) -> Vec<f64> {
        let step = std::f64::consts::PI / STEPS as f64;
        let mut length = vec![0.0];
        for (r, h) in self.radius.windows(2).zip(self.height.windows(2)) {
            let (a, b) = (r[0] + LEAST_GAP, r[1] + LEAST_GAP);
            let chord = a * a + b * b - 2.0 * a * b * step.cos() + (h[1] - h[0]).powi(2);
            length.push(length[length.len() - 1] + chord.sqrt());
        }
        length
    }

    /// The place at `arc` metres along the line that lies `out` metres outside the ring, from the
    /// side the pieces are centred on: the angle, and the ring's radius and height there.
    fn at(&self, arc: f64, out: f64) -> (f64, f64, f64) {
        let step = std::f64::consts::PI / STEPS as f64;
        let s = arc.abs() * self.stretch;
        let along = |i: usize| self.length[i] + out * step * i as f64;
        let (t, radius, height) = match (1..=STEPS).find(|&i| along(i) >= s) {
            Some(i) => {
                let f = (s - along(i - 1)) / (along(i) - along(i - 1));
                let mix = |v: &[f64]| v[i - 1] + (v[i] - v[i - 1]) * f;
                (
                    step * ((i - 1) as f64 + f),
                    mix(&self.radius),
                    mix(&self.height),
                )
            }
            // Past the far side the two ends of a collar cross.
            None => {
                let (radius, height) = (self.radius[STEPS], self.height[STEPS]);
                let past = (s - along(STEPS)) / (radius + out);
                (std::f64::consts::PI + past, radius, height)
            }
        };
        (t.copysign(arc), radius, height)
    }
}

impl Engine {
    /// How `piece` is worn round the neck, or `None` if it is not.
    pub fn worn(&self, piece: PieceId) -> Option<Worn> {
        Some(self.collar_of(piece)?.worn)
    }

    fn collar_of(&self, piece: PieceId) -> Option<Collar<'_>> {
        let project = self.project.as_ref()?;
        let design = project
            .designs
            .iter()
            .find(|d| d.pieces.iter().any(|p| p.piece == piece))?;
        let recipe = design.recipe.as_ref()?;
        let found_worn = |key: &str| {
            recipe
                .details
                .iter()
                .find_map(|applied| detail(&applied.id)?.worn(key))
        };
        let slope = |key: &str| found_worn(key)?.get("slope")?.as_f64();
        let pieces: Vec<(&Piece, f64)> = design
            .pieces
            .iter()
            .filter_map(|p| Some((self.piece(p.piece)?, slope(p.key.as_deref()?)?)))
            .collect();
        let &(found, of_piece) = pieces.iter().find(|(p, _)| p.id() == piece)?;
        let open = design
            .pieces
            .iter()
            .find(|p| p.piece == piece)
            .and_then(|p| found_worn(p.key.as_deref()?)?.get("open")?.as_f64())
            .filter(|open| (0.0..0.9).contains(open))
            .unwrap_or(0.0);
        let lies = design
            .pieces
            .iter()
            .find(|p| p.piece == piece)
            .and_then(|p| found_worn(p.key.as_deref()?)?.get("lies")?.as_bool())
            .unwrap_or(false);
        let lowest = pieces.iter().map(|(p, _)| p.layer()).min()?;
        let hangs = |slope: f64| slope > 90.0;
        let (lowest, slopes): (Vec<&Piece>, Vec<f64>) = pieces
            .into_iter()
            .filter(|(p, _)| p.layer() == lowest)
            .unzip();
        Some(Collar {
            worn: Worn {
                slope: of_piece,
                layer: found.layer(),
                hangs: hangs(of_piece),
                open,
                collar: if lies {
                    CollarKind::Lies
                } else if slopes.into_iter().all(hangs) {
                    CollarKind::Flat
                } else {
                    CollarKind::Folded
                },
            },
            lowest,
        })
    }

    /// The wrap cylinder that a placed piece lies on: the one of its arrangement point, or for a
    /// worn piece the ring round the neck (a drag on the piece moves it on this cylinder).
    pub fn arrangement_of(&self, piece: PieceId, avatar: &Avatar) -> Option<ArrangementPoint> {
        let placement = self.piece(piece)?.placement()?;
        match self.neck(piece, placement, avatar) {
            Some(neck) => Some(neck.point),
            None => placement.arrangement_point(avatar).copied(),
        }
    }

    /// The 3D start positions of a placed piece's mesh ([`placed_positions`]), or round the neck
    /// for a worn piece. `None` if the piece is not placed or its point is not on the avatar.
    pub fn start_positions(
        &self,
        piece: PieceId,
        positions: &[Point],
        avatar: &Avatar,
    ) -> Option<Vec<Vec3>> {
        let placement = self.piece(piece)?.placement()?;
        match self.neck(piece, placement, avatar) {
            Some(neck) => {
                let flat = neck.worn.collar != CollarKind::Folded;
                let ring = Ring::shared(
                    avatar,
                    neck.around,
                    neck.point.facing.z > 0.0,
                    if flat { FLAT_NAPE } else { NAPE },
                );
                Some(neck.wrap(&ring, positions, placement, avatar))
            }
            None => Some(placed_positions(
                positions,
                placement,
                placement.arrangement_point(avatar)?,
            )),
        }
    }

    fn neck(&self, piece: PieceId, placement: &Placement, avatar: &Avatar) -> Option<Neck> {
        let collar = self.collar_of(piece)?;
        let facing = match placement.point.as_str() {
            "torso-back" => -Vec3::Z,
            "torso-front" => Vec3::Z,
            _ => return None,
        };
        let edge = self.neck_edge(self.piece(piece)?)?;
        // The ring is as long as the neck edges of the worn pieces of the lowest layer together:
        // those are sewn to the garment (a collar in two halves and a back closes as one in one
        // piece does). What is on a higher layer, such as a leaf on its stand, goes round it.
        let around: f64 = collar
            .lowest
            .iter()
            .filter_map(|p| Some(length(&self.neck_edge(p)?)))
            .sum::<f64>()
            / 1000.0;
        let around = around / (1.0 - collar.worn.open);
        let radius = around / std::f64::consts::TAU;
        let shape = avatar.shape();
        let y = shape.line_y(Measurement::Neck);
        let origin = DVec3::new(0.0, y, shape.torso_center_z(y)).as_vec3();
        Some(Neck {
            point: ArrangementPoint {
                key: avatar.point(&placement.point)?.key,
                position: origin + facing * radius as f32,
                normal: facing,
                cylinder: Cylinder {
                    origin,
                    axis: Vec3::Y,
                    radius: radius as f32,
                },
                facing,
            },
            around,
            edge,
            worn: collar.worn,
        })
    }

    /// The edge of `piece` that goes round the neck: what is sewn to pieces of a lower layer, as
    /// one polyline from left to right in its pattern.
    fn neck_edge(&self, piece: &Piece) -> Option<Vec<DVec2>> {
        let layer = piece.layer();
        let mirror = piece.image_mirror();
        let mut parts: Vec<Vec<DVec2>> = Vec::new();
        let mut seen = BTreeSet::new();
        let taken = piece.taken_in();
        for seam in self.sewn_seams() {
            for (span, other) in [(seam.a, seam.b), (seam.b, seam.a)] {
                if span.piece != piece.id()
                    || self.piece(other.piece).is_none_or(|o| {
                        // Sewn to the garment, or to a worn piece under this one.
                        o.layer() >= layer && self.worn(o.id()).is_some()
                    })
                {
                    continue;
                }
                let Some(sewn) = seam.edge(piece, &span, &taken) else {
                    continue;
                };
                for run in &sewn.runs {
                    let line: Vec<DVec2> = run
                        .path()
                        .polyline(TOLERANCE)
                        .into_iter()
                        .map(|p| DVec2::new(p.x, p.y))
                        .collect();
                    // Both halves of a folded piece are one edge round the neck.
                    let image: Option<Vec<DVec2>> = mirror.map(|m| {
                        line.iter()
                            .map(|p| {
                                let q = m.point(Point::new(p.x, p.y));
                                DVec2::new(q.x, q.y)
                            })
                            .collect()
                    });
                    for line in std::iter::once(line).chain(image) {
                        let middle = line.iter().sum::<DVec2>() / line.len() as f64;
                        if line.len() > 1
                            && seen.insert((middle.x.round() as i64, middle.y.round() as i64))
                        {
                            parts.push(line);
                        }
                    }
                }
            }
        }
        chain(parts)
    }
}

/// Where `length` of cloth ends that goes from `from` at `direction` in the plane of the neck's
/// axis and the direction `out` (x: the distance from the axis, y: up from `origin`), and that
/// stays `clear` metres from the body, a distance that it reaches over the first `rise` metres.
fn hang(
    shape: &Shape,
    origin: DVec3,
    out: DVec3,
    from: DVec2,
    (direction, length): (DVec2, f64),
    (rise, clear): (f64, f64),
) -> DVec2 {
    let distance = |p: DVec2| shape.distance(origin + out * p.x + DVec3::Y * p.y);
    let mut at = from;
    let mut left = length;
    while left > 1e-6 {
        let step = left.min(STEP);
        let mut next = at + direction * step;
        let walked = length - left + step;
        let least = if walked < rise {
            LEAST_GAP + (clear - LEAST_GAP) * walked / rise
        } else {
            clear
        };
        if distance(next) < least {
            // Out of the body in this plane, then the step's length toward that place.
            let slope = DVec2::new(
                distance(next + DVec2::X * 1e-4) - distance(next - DVec2::X * 1e-4),
                distance(next + DVec2::Y * 1e-4) - distance(next - DVec2::Y * 1e-4),
            )
            .normalize_or(DVec2::Y);
            for _ in 0..20 {
                let short = least - distance(next);
                if short <= 0.0 {
                    break;
                }
                next += slope * short.max(1e-4);
            }
            next = at + (next - at).normalize_or(DVec2::X) * step;
        }
        at = next;
        left -= step;
    }
    at
}

/// One polyline of `parts`, end to end, starting at the leftmost end.
fn chain(mut parts: Vec<Vec<DVec2>>) -> Option<Vec<DVec2>> {
    let leftmost = |line: &Vec<DVec2>| line[0].x.min(line[line.len() - 1].x);
    let first =
        (0..parts.len()).min_by(|&a, &b| leftmost(&parts[a]).total_cmp(&leftmost(&parts[b])))?;
    let mut out = parts.swap_remove(first);
    if out[0].x > out[out.len() - 1].x {
        out.reverse();
    }
    while !parts.is_empty() {
        let end = out[out.len() - 1];
        let gap = |line: &Vec<DVec2>| {
            line[0]
                .distance_squared(end)
                .min(line[line.len() - 1].distance_squared(end))
        };
        let next = (0..parts.len()).min_by(|&a, &b| gap(&parts[a]).total_cmp(&gap(&parts[b])))?;
        let mut line = parts.swap_remove(next);
        if line[line.len() - 1].distance_squared(end) < line[0].distance_squared(end) {
            line.reverse();
        }
        out.extend(line);
    }
    out.dedup_by(|a, b| a.distance_squared(*b) < 0.01);
    (out.len() > 1).then_some(out)
}

fn length(line: &[DVec2]) -> f64 {
    line.windows(2).map(|w| w[0].distance(w[1])).sum()
}

impl Neck {
    /// Each pattern point as its place along the neck edge and its distance from it: the edge
    /// becomes the ring, the distance goes from it at the slope.
    fn wrap(
        &self,
        ring: &Ring,
        positions: &[Point],
        placement: &Placement,
        avatar: &Avatar,
    ) -> Vec<Vec3> {
        let shape = avatar.shape();
        let hangs = self.worn.hangs;
        let flat = self.worn.collar != CollarKind::Folded;
        let edge = &self.edge;
        let total = length(edge);
        // How much the edge turns per mm: an arc of a flat collar gets longer farther from it.
        let turn: f64 = edge
            .windows(3)
            .map(|w| (w[1] - w[0]).angle_to(w[2] - w[1]))
            .sum();
        let bend = turn / total;
        let origin = self.point.cylinder.origin.as_dvec3();
        let facing = self.point.facing.as_dvec3();
        let across = DVec3::Y.cross(facing);
        let (sin, cos) = self.worn.slope.to_radians().sin_cos();
        let segments = edge.len() - 1;
        let nearest: Vec<(f64, f64, f64)> = positions
            .iter()
            .map(|p| {
                let p = DVec2::new(p.x, p.y);
                // The nearest place on the edge; past its two ends the end segments go on.
                let (mut best, mut along, mut away, mut side) = (f64::MAX, 0.0, 0.0, 0.0);
                let mut before = 0.0;
                for (i, w) in edge.windows(2).enumerate() {
                    let d = w[1] - w[0];
                    let len = d.length();
                    let free = (p - w[0]).dot(d) / (len * len);
                    let low = if i == 0 { f64::MIN } else { 0.0 };
                    let high = if i + 1 == segments { f64::MAX } else { 1.0 };
                    let t = free.clamp(low, high);
                    let off = p - (w[0] + d * t);
                    let near = (p - (w[0] + d * free.clamp(0.0, 1.0))).length_squared();
                    if near < best {
                        (best, along, away, side) =
                            (near, before + t * len, off.length(), d.perp_dot(off));
                    }
                    before += len;
                }
                (along, away, side)
            })
            .collect();
        // The right side of the cloth stays outside: a piece that is drafted above its neck edge
        // (a flat collar, on its neckline) and hangs from it, or one drafted below that goes up,
        // turns half round, so it runs the other way round the neck.
        let above = nearest.iter().map(|n| n.2).sum::<f64>() < 0.0;
        let turned = above == hangs;
        nearest
            .into_iter()
            .map(|(along, away, side)| {
                // Toward the centre of the edge's bend an arc gets shorter.
                let grows = if side * bend > 0.0 {
                    -bend.abs()
                } else {
                    bend.abs()
                };
                let u = if placement.flip != turned {
                    total / 2.0 - along
                } else {
                    along - total / 2.0
                };
                // A flat collar lies down and out from its neck edge: each place stays at the
                // angle of its nearest place on the edge.
                let grows = if flat { 0.0 } else { grows };
                let arc = (u + placement.shift.x) * (1.0 + away * grows) / 1000.0;
                let away = away / 1000.0;
                // The offset moves the piece out without turning it, so pieces of different
                // offsets still meet at the same angles.
                let out_by = if flat { 0.0 } else { away * sin };
                let (angle, radius, low) = ring.at(arc, out_by);
                let radius = radius + away * sin + placement.offset / 1000.0;
                let height = low + placement.shift.y / 1000.0 + away * cos;
                let out = facing * angle.cos() + across * angle.sin();
                let (radius, height) = if hangs {
                    // From the ring at the neck edge, `away` along the walk.
                    let from = DVec2::new(radius - away * sin, low + placement.shift.y / 1000.0);
                    let (rise, clear) = if flat {
                        (RISE, FLAT_CLEAR)
                    } else {
                        (0.0, LEAF_CLEAR)
                    };
                    let way = (DVec2::new(sin, cos), away);
                    hang(shape, origin, out, from, way, (rise, clear)).into()
                } else {
                    (radius, height)
                };
                (origin + DVec3::Y * height + out * radius).as_vec3()
            })
            .collect()
    }
}
