//! A copy of a piece with new IDs (v2 ticket 12: a duplicated design).

use std::collections::BTreeMap;

use super::Piece;
use crate::id::{IdSource, PointId};

impl Piece {
    /// A copy with a new ID for the piece and for everything in it, and the new point of each old
    /// one (seams and trims name the edges by their points).
    pub(crate) fn copy_with_new_ids(
        &self,
        ids: &mut IdSource,
    ) -> (Piece, BTreeMap<PointId, PointId>) {
        let mut copy = self.clone();
        copy.id = ids.piece();
        let mut map = BTreeMap::new();
        copy.points = self
            .points
            .iter()
            .map(|(&old, &at)| {
                let new = ids.point();
                map.insert(old, new);
                (new, at)
            })
            .collect();
        let point = |old: PointId| map.get(&old).copied().unwrap_or(old);
        copy.outline
            .iter_mut()
            .for_each(|s| s.start = point(s.start));
        copy.fold = copy.fold.map(point);
        for strip in &mut copy.interfaced_edges {
            (strip.from, strip.to) = (point(strip.from), point(strip.to));
        }
        copy.rekey_steps(point);
        copy.allowance.rekey(point);
        for line in &mut copy.internal_lines {
            line.renumber(ids.line(), point);
        }
        for notch in &mut copy.notches {
            notch.renumber(ids.notch(), point);
        }
        for dart in &mut copy.darts {
            dart.renumber(ids.dart(), point);
        }
        for pleat in &mut copy.pleats {
            pleat.renumber(ids.pleat(), point);
        }
        (copy, map)
    }
}
