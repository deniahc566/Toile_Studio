//! A piece laid over the piece it is sewn to (v2 ticket 47): a facing on a higher layer over a
//! neckline. `AddSeam` pairs two edges as for two pieces that lie side by side, so their right
//! sides go on across the seam. A piece that lies over the other one shows its other side there:
//! placed as drawn, its sewn points cross, and sewing turns it over through the piece under it.
//! So the command that lays it so also flips its placement ([`Placement::flip`]), in the same
//! undo step.
//!
//! Only a command that newly brings a pair into this state does it (`AddSeam`, `SetPieceLayer`,
//! `SetPlacement`, `PlacePieces`): a file, a template and a pair whose sewn points were crossed
//! before stay as they are. How near the two are does not count: the piece can be put on its layer
//! first and moved into place after. A flip that the user set by hand (`SetPlacement` with another
//! `flip`) is never changed, nor a piece that a template made. A flip made here is taken back by
//! the command that takes the piece's layer to no higher than the pieces it is sewn to; after a
//! reload it is not known to be one, and stays.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::command::Command;
use crate::geometry::Point;
use crate::id::PieceId;
use crate::piece::Piece;
use crate::project::Project;

/// Where the pattern point `p` of a placed piece is on its placement point's surface, mm: around
/// and up (`toile_avatar::arrange`'s frame, the offset aside). `flip`: as if so.
fn placed(piece: &Piece, p: Point, flip: bool) -> Option<Point> {
    let placement = piece.placement()?;
    let c = piece.center();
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
        // Per upper piece: the chords' agreement as it lies and flipped, over its seams to
        // the pieces under it.
        let mut found: Vec<(PieceId, [f64; 2])> = Vec::new();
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
            // The sewn points at the start (0) and the end (1) of the seam.
            let sewn = |t: f64| {
                let other = if seam.reversed { t } else { 1.0 - t };
                let p = side_a.at_length(side_a.length * t).0;
                let q = side_b.at_length(side_b.length * other).0;
                if upper_is_a { (p, q) } else { (q, p) }
            };
            let at = |t: f64, flip: bool| {
                let (p, q) = sewn(t);
                Some((placed(upper, p, flip)?, placed(lower, q, under.flip)?))
            };
            let mut sums = [0.0; 2];
            for (way, flip) in [false, true].into_iter().enumerate() {
                let (Some((p0, q0)), Some((p1, q1))) = (at(0.0, flip), at(1.0, flip)) else {
                    continue;
                };
                sums[way] = (p1.x - p0.x) * (q1.x - q0.x) + (p1.y - p0.y) * (q1.y - q0.y);
            }
            match found.iter_mut().find(|f| f.0 == upper.id()) {
                Some((_, total)) => total.iter_mut().zip(sums).for_each(|(t, s)| *t += s),
                None => found.push((upper.id(), sums)),
            }
        }
        found
            .into_iter()
            .filter(|&(id, [as_is, flipped])| as_is < 0.0 && flipped > 0.0 && !self.drafted(id))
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
    /// pairs crossed already. Notes a flip that the user sets now.
    pub(crate) fn before_laying(&mut self, command: &Command) -> Option<BTreeSet<PieceId>> {
        match command {
            Command::SetPlacement { piece, placement } => {
                let flip = self
                    .piece(*piece)
                    .and_then(|p| p.placement())
                    .map(|p| p.flip);
                if flip.unwrap_or(false) != placement.flip {
                    self.hand_flipped.insert(*piece);
                    self.auto_flipped.remove(piece);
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
    /// An automatic flip of a piece that no longer lies over one is taken back if the command set
    /// a layer (`layered`), and else kept as the piece's own (its seam is gone, say).
    pub(crate) fn flip_laid(&mut self, before: &BTreeSet<PieceId>, layered: bool) {
        let gone: Vec<PieceId> = (self.auto_flipped.iter())
            .copied()
            .filter(|&id| !self.is_over(id))
            .collect();
        for id in gone {
            self.auto_flipped.remove(&id);
            if layered {
                self.set_flip(id, false);
            }
        }
        for &id in self.crossed().difference(before) {
            if !self.hand_flipped.contains(&id) && self.set_flip(id, true) {
                self.auto_flipped.insert(id);
            }
        }
    }

    /// True if the piece is sewn to a piece of a lower layer.
    fn is_over(&self, id: PieceId) -> bool {
        let layer = |id| self.piece(id).map(Piece::layer);
        self.sewn_seams().iter().any(|seam| {
            let (a, b) = (seam.a.piece, seam.b.piece);
            (a == id && layer(a) > layer(b)) || (b == id && layer(b) > layer(a))
        })
    }

    /// Sets the flip of a placed piece; false if it has no placement.
    fn set_flip(&mut self, id: PieceId, flip: bool) -> bool {
        let Ok(index) = self.index_of(id) else {
            return false;
        };
        let Some(mut placement) = self.pieces[index].placement().cloned() else {
            return false;
        };
        placement.flip = flip;
        Arc::make_mut(&mut self.pieces[index]).set_placement(Some(placement));
        true
    }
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

    #[test]
    fn a_crossed_pair_from_a_file_is_not_flipped_when_moved_away_and_back() {
        let (mut engine, _, band) = front_and_band(1);
        let mut placement = place(&engine, band);
        placement.flip = false;
        set(&mut engine, band, placement);
        let file = engine.save().unwrap();
        let mut loaded = Engine::new();
        loaded.load(&file).unwrap();
        for y in [-100.0, 150.0] {
            let mut placement = place(&loaded, band);
            placement.shift = Point::new(0.0, y);
            set(&mut loaded, band, placement);
            assert!(!place(&loaded, band).flip, "at {y}");
        }
    }

    #[test]
    fn an_automatic_flip_is_taken_back_with_the_layer() {
        let (mut engine, front, band) = front_and_band(1);
        layer(&mut engine, band, 0);
        assert!(!place(&engine, band).flip);
        engine.apply(Command::Undo).unwrap();
        assert!(place(&engine, band).flip);
        // Also when the other piece comes up to its layer.
        layer(&mut engine, front, 1);
        assert!(!place(&engine, band).flip);
        layer(&mut engine, front, 0);
        assert!(place(&engine, band).flip);
        // After a reload, whether the flip was automatic is not known: it stays.
        let file = engine.save().unwrap();
        let mut loaded = Engine::new();
        loaded.load(&file).unwrap();
        layer(&mut loaded, band, 0);
        assert!(place(&loaded, band).flip);
    }

    #[test]
    fn a_band_put_on_its_layer_before_it_is_moved_into_place_is_flipped() {
        let (mut engine, _, band) = front_and_band(0);
        let mut placement = place(&engine, band);
        placement.shift = Point::new(0.0, -100.0);
        set(&mut engine, band, placement);
        layer(&mut engine, band, 1);
        let mut placement = place(&engine, band);
        placement.shift = Point::new(0.0, 150.0);
        set(&mut engine, band, placement);
        assert!(place(&engine, band).flip);
    }

    #[test]
    fn an_automatic_flip_stays_when_the_seam_is_gone() {
        let (mut engine, front, band) = front_and_band(1);
        let seam = engine.seams()[0].id;
        engine
            .apply(Command::DeleteSeams { seams: vec![seam] })
            .unwrap();
        let mut placement = place(&engine, front);
        placement.shift = Point::new(1.0, 0.0);
        set(&mut engine, front, placement);
        assert!(place(&engine, band).flip);
    }
}
