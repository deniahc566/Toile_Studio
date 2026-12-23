//! Stable IDs of the things in a project. An ID never changes and is never used again in an
//! engine session, also after undo and redo, so seams, notches, the selection and saved files
//! can refer to pieces and points by ID.

use serde::{Deserialize, Serialize};

/// The ID of a piece. Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PieceId(pub u64);

/// The ID of a point of a piece. Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PointId(pub u64);

/// The ID of a seam (ticket 10). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SeamId(pub u64);

/// The ID of an internal line of a piece (ticket 08). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InternalLineId(pub u64);

/// The ID of a notch on a piece outline (ticket 08). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NotchId(pub u64);

/// The ID of a fabric of the project (ticket 18). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FabricId(pub u64);

/// The ID of a dart of a piece (ticket 47). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DartId(pub u64);

/// The ID of a pleat of a piece (ticket 47). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PleatId(pub u64);

/// The ID of a design of the project (v2 ticket 01). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DesignId(pub u64);

/// The ID of an uploaded image of the project (v2 ticket 11). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ImageId(pub u64);

/// The ID of a print of the project (v2 ticket 11). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PrintId(pub u64);

/// The ID of a logo on a piece (v2 ticket 11). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LogoId(pub u64);

/// The ID of a colorway of the project (v2 ticket 11). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ColorwayId(pub u64);

/// The ID of a trim of the project (v2 ticket 17). Wire format: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TrimId(pub u64);

/// Gives new IDs: one counter for all kinds, so an ID is unique in the session. The engine keeps
/// it outside the project and the undo history, so undo does not make an ID free again.
#[derive(Debug, Clone)]
pub(crate) struct IdSource {
    next: u64,
}

impl Default for IdSource {
    fn default() -> Self {
        Self { next: 1 }
    }
}

impl IdSource {
    fn take(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        id
    }

    pub(crate) fn piece(&mut self) -> PieceId {
        PieceId(self.take())
    }

    pub(crate) fn point(&mut self) -> PointId {
        PointId(self.take())
    }

    pub(crate) fn seam(&mut self) -> SeamId {
        SeamId(self.take())
    }

    pub(crate) fn line(&mut self) -> InternalLineId {
        InternalLineId(self.take())
    }

    pub(crate) fn notch(&mut self) -> NotchId {
        NotchId(self.take())
    }

    pub(crate) fn fabric(&mut self) -> FabricId {
        FabricId(self.take())
    }

    pub(crate) fn dart(&mut self) -> DartId {
        DartId(self.take())
    }

    pub(crate) fn pleat(&mut self) -> PleatId {
        PleatId(self.take())
    }

    pub(crate) fn design(&mut self) -> DesignId {
        DesignId(self.take())
    }

    pub(crate) fn image(&mut self) -> ImageId {
        ImageId(self.take())
    }

    pub(crate) fn print(&mut self) -> PrintId {
        PrintId(self.take())
    }

    pub(crate) fn logo(&mut self) -> LogoId {
        LogoId(self.take())
    }

    pub(crate) fn colorway(&mut self) -> ColorwayId {
        ColorwayId(self.take())
    }

    pub(crate) fn trim(&mut self) -> TrimId {
        TrimId(self.take())
    }

    /// The ID that the next `piece()`, `point()`, `seam()`, `line()`, `notch()`, `fabric()`,
    /// `dart()`, `pleat()` or `design()` gives. A project file keeps it.
    pub(crate) fn next(&self) -> u64 {
        self.next
    }

    /// A source that gives `next` first: the counter of a project file that the engine opens.
    pub(crate) fn starting_at(next: u64) -> Self {
        Self { next: next.max(1) }
    }
}
