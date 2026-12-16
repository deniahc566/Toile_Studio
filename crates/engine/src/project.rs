use crate::snapshot::ProjectSnapshot;

pub(crate) const DEFAULT_NAME: &str = "Untitled";

/// One garment project: its pieces, and later its seams, fabrics and avatar.
#[derive(Debug, Clone)]
pub(crate) struct Project {
    pub(crate) name: String,
    pub(crate) pieces: Vec<Piece>,
}

/// One pattern piece. Ticket 03 gives it an outline.
#[derive(Debug, Clone, Default)]
pub(crate) struct Piece {}

impl Project {
    pub(crate) fn new() -> Self {
        Self {
            name: DEFAULT_NAME.to_owned(),
            pieces: Vec::new(),
        }
    }

    pub(crate) fn snapshot(&self) -> ProjectSnapshot {
        ProjectSnapshot {
            name: self.name.clone(),
            piece_count: self.pieces.len(),
        }
    }
}
