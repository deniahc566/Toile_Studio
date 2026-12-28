//! A piece laid over the piece it is sewn to (v2 ticket 47): a facing on a higher layer over a
//! neckline. `AddSeam` pairs two edges as for two pieces that lie side by side, so their right
//! sides go on across the seam. A piece that lies over the other one shows its other side there:
//! placed as drawn, its sewn points cross, and sewing turns it over through the piece under it.
//! So the command that lays it so also flips its placement ([`Placement::flip`]), in the same
//! undo step.
//!
//! Only a command that newly brings a pair into this state does it (`AddSeam`, `SetPieceLayer`,
//! `SetPlacement`, `PlacePieces`): a file, a template and a pair that was so before stay as they
//! are. A flip that the user set by hand (`SetPlacement` with another `flip`) is never changed,
//! nor is a flipped piece turned back, nor a piece that a template made.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::command::Command;
use crate::geometry::Point;
use crate::id::PieceId;
use crate::piece::Piece;
use crate::project::Project;

/// The places along a seam's side that are compared.
const PLACES: u32 = 8;

/// The center of the full piece in the pattern (a folded piece with its mirrored half), mm.
fn center(piece: &Piece) -> Point {
    let bounds = piece.path().bounds();
    let (mut min, mut max) = (bounds.min, bounds.max);
    if let Some(mirror) = piece.mirror() {
        for x in [bounds.min.x, bounds.max.x] {
            for y in [bounds.min.y, bounds.max.y] {
                let p = mirror.point(Point::new(x, y));
                min = Point::new(min.x.min(p.x), min.y.min(p.y));
                max = Point::new(max.x.max(p.x), max.y.max(p.y));
            }
        }
    }
    Point::new(0.5 * (min.x + max.x), 0.5 * (min.y + max.y))
}

/// Where the pattern point `p` of a placed piece is on its placement point's surface, mm: around
/// and up (`toile_avatar::arrange`'s frame, the offset aside). `flip`: as if so.
fn placed(piece: &Piece, p: Point, flip: bool) -> Option<Point> {
    let placement = piece.placement()?;
    let c = center(piece);
    let u = if flip { c.x - p.x } else { p.x - c.x };
    let v = c.y - p.y;
    let (sin, cos) = placement.rotation.to_radians().sin_cos();
    Some(Point::new(
        u * cos - v * sin + placement.shift.x,
        u * sin + v * cos + placement.shift.y,
    ))
}

impl Project {
    /// The pieces that lie over a piece of a lower layer that they are sewn to, with the sewn
    /// points crossed: placed on the same point, the two sides of the seams run against each
    /// other as the pieces lie, and along each other with the upper one flipped.
    fn crossed(&self) -> BTreeSet<PieceId> {
        // Per upper piece: the chords' agreement as it lies and flipped, the squared gaps both
        // ways, over its seams to the pieces under it.
        let mut found: Vec<(PieceId, [f64; 4])> = Vec::new();
        for seam in self.sewn_seams() {
            let pieces = (self.piece(seam.a.piece), self.piece(seam.b.piece));
            let (Some(a), Some(b)) = pieces else {
                continue;
            };
            if a.layer() == b.layer() {
                continue;
            }
            let upper_is_a = a.layer() > b.layer();
            let (upper, lower) = if upper_is_a { (a, b) } else { (b, a) };
            let (Some(over), Some(under)) = (upper.placement(), lower.placement()) else {
                continue;
            };
            if over.point != under.point || over.flip {
                continue;
            }
            let (Some(side_a), Some(side_b)) = (a.edge(&seam.a), b.edge(&seam.b)) else {
                continue;
            };
            let sewn = |k: u32| {
                let t = f64::from(k) / f64::from(PLACES);
                let other = if seam.reversed { t } else { 1.0 - t };
                let p = side_a.at_length(side_a.length * t).0;
                let q = side_b.at_length(side_b.length * other).0;
                if upper_is_a { (p, q) } else { (q, p) }
            };
            let at = |k: u32, flip: bool| {
                let (p, q) = sewn(k);
                Some((
                    placed(upper, p, flip)?,
                    placed(lower, q, lower_flip(lower))?,
                ))
            };
            let mut sums = [0.0; 4];
            for (way, flip) in [false, true].into_iter().enumerate() {
                let (Some((p0, q0)), Some((p1, q1))) = (at(0, flip), at(PLACES, flip)) else {
                    continue;
                };
                sums[way] = (p1.x - p0.x) * (q1.x - q0.x) + (p1.y - p0.y) * (q1.y - q0.y);
                for k in 0..=PLACES {
                    if let Some((p, q)) = at(k, flip) {
                        sums[2 + way] += (p.x - q.x).powi(2) + (p.y - q.y).powi(2);
                    }
                }
            }
            match found.iter_mut().find(|f| f.0 == upper.id()) {
                Some((_, total)) => total.iter_mut().zip(sums).for_each(|(t, s)| *t += s),
                None => found.push((upper.id(), sums)),
            }
        }
        found
            .into_iter()
            .filter(|&(id, [as_is, flipped, gap, flipped_gap])| {
                as_is < 0.0 && flipped > 0.0 && flipped_gap < 0.25 * gap && !self.drafted(id)
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// A template made this piece: it lies as the template says.
    fn drafted(&self, id: PieceId) -> bool {
        self.designs.iter().any(|d| {
            d.recipe.is_some() && d.pieces.iter().any(|p| p.piece == id && p.key.is_some())
        })
    }

    /// What `command` needs from before it to flip the pieces it lays over another one: the
    /// pairs crossed already, and the piece whose flip the user sets now.
    pub(crate) fn before_laying(&mut self, command: &Command) -> Option<BTreeSet<PieceId>> {
        match command {
            Command::SetPlacement { piece, placement } => {
                let flip = self
                    .piece(*piece)
                    .and_then(|p| p.placement())
                    .map(|p| p.flip);
                if flip.unwrap_or(false) != placement.flip {
                    self.hand_flipped.insert(*piece);
                }
                Some(self.crossed())
            }
            Command::AddSeam { .. }
            | Command::SetPieceLayer { .. }
            | Command::PlacePieces { .. } => Some(self.crossed()),
            _ => None,
        }
    }

    /// Flips the pieces that the command just laid over another one with the sewn points crossed.
    pub(crate) fn flip_laid(&mut self, before: &BTreeSet<PieceId>) {
        for id in self.crossed().difference(before) {
            if self.hand_flipped.contains(id) {
                continue;
            }
            let Ok(index) = self.index_of(*id) else {
                continue;
            };
            let Some(mut placement) = self.pieces[index].placement().cloned() else {
                continue;
            };
            placement.flip = true;
            Arc::make_mut(&mut self.pieces[index]).set_placement(Some(placement));
        }
    }
}

/// Whether the lower piece is placed flipped.
fn lower_flip(piece: &Piece) -> bool {
    piece.placement().is_some_and(|p| p.flip)
}

#[cfg(test)]
mod tests {
    use crate::{Command, EdgeSpan, Engine, PieceId, Placement, Point};

    /// A 400 × 400 front and a 200 × 100 band, both on the front point, the band where its top
    /// edge lies on the front's top edge, sewn along the two top edges (`AddSeam`'s own
    /// pairing), on the layer `layer`.
    fn front_and_band(layer: u32) -> (Engine, PieceId, PieceId) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for (x, width, height) in [(0.0, 400.0, 400.0), (700.0, 200.0, 100.0)] {
            engine
                .apply(Command::AddPiece {
                    points: vec![
                        Point::new(x, 0.0),
                        Point::new(x + width, 0.0),
                        Point::new(x + width, height),
                        Point::new(x, height),
                    ],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        let ids: Vec<PieceId> = engine.pieces().map(|p| p.id()).collect();
        let (front, band) = (ids[0], ids[1]);
        engine
            .apply(Command::PlacePieces {
                pieces: ids,
                point: Some("torso-front".into()),
            })
            .unwrap();
        let mut placement = place(&engine, band);
        placement.shift = Point::new(0.0, 150.0);
        set(&mut engine, band, placement);
        let top = |engine: &Engine, id: PieceId| {
            let outline = engine.piece(id).unwrap().outline();
            EdgeSpan::new(id, outline[0].start, outline[1].start)
        };
        let (a, b) = (top(&engine, front), top(&engine, band));
        engine.apply(Command::AddSeam { a, b }).unwrap();
        engine
            .apply(Command::SetPieceLayer {
                pieces: vec![band],
                layer,
            })
            .unwrap();
        (engine, front, band)
    }

    fn place(engine: &Engine, id: PieceId) -> Placement {
        engine.piece(id).unwrap().placement().unwrap().clone()
    }

    fn set(engine: &mut Engine, piece: PieceId, placement: Placement) {
        engine
            .apply(Command::SetPlacement { piece, placement })
            .unwrap();
    }

    fn layer(engine: &mut Engine, piece: PieceId, layer: u32) {
        engine
            .apply(Command::SetPieceLayer {
                pieces: vec![piece],
                layer,
            })
            .unwrap();
    }

    #[test]
    fn a_band_laid_over_with_crossed_points_is_flipped_and_undo_takes_it_back() {
        let (mut engine, front, band) = front_and_band(1);
        assert!(place(&engine, band).flip);
        assert!(!place(&engine, front).flip);
        engine.apply(Command::Undo).unwrap();
        assert!(!place(&engine, band).flip);
        assert_eq!(engine.piece(band).unwrap().layer(), 0);
    }

    #[test]
    fn pieces_side_by_side_are_left_alone() {
        let (mut engine, front, band) = front_and_band(0);
        assert!(!place(&engine, band).flip);
        // On another point, the two do not lie over each other.
        let mut placement = place(&engine, band);
        placement.point = "torso-back".into();
        set(&mut engine, band, placement);
        layer(&mut engine, band, 1);
        assert!(!place(&engine, band).flip);
        assert!(!place(&engine, front).flip);
    }

    #[test]
    fn a_pair_that_meets_already_is_left_alone() {
        let (mut engine, _, band) = front_and_band(0);
        let seam = engine.seams()[0].id;
        engine.apply(Command::FlipSeam { seam }).unwrap();
        layer(&mut engine, band, 1);
        assert!(!place(&engine, band).flip);
    }

    #[test]
    fn a_flip_set_by_hand_stays() {
        let (mut engine, _, band) = front_and_band(1);
        // The user turns it back: it stays so, also when its layer is set again.
        let mut placement = place(&engine, band);
        placement.flip = false;
        set(&mut engine, band, placement);
        assert!(!place(&engine, band).flip);
        layer(&mut engine, band, 0);
        layer(&mut engine, band, 1);
        assert!(!place(&engine, band).flip);
    }

    #[test]
    fn a_loaded_file_is_left_as_it_is() {
        let (mut engine, _, band) = front_and_band(1);
        let mut placement = place(&engine, band);
        placement.flip = false;
        set(&mut engine, band, placement);
        let file = engine.save().unwrap();
        let mut loaded = Engine::new();
        loaded.load(&file).unwrap();
        assert!(!place(&loaded, band).flip);
        // Nor does a later move of the piece: the pair was so before it.
        let mut moved = place(&loaded, band);
        moved.shift = Point::new(0.0, 140.0);
        set(&mut loaded, band, moved);
        assert!(!place(&loaded, band).flip);
    }
}
