//! The Toile engine: the one API for every frontend.
//!
//! A frontend sends a [`Command`] to [`Engine::apply`] and draws its interface from the
//! [`Snapshot`] that comes back. Every change to the project goes through a command; the engine
//! keeps the undo history ([`Command::Undo`], [`Command::Redo`]).
//!
//! UI state is not in the engine: the view (zoom, pan), the selection, the active tool and the
//! outline that the user draws now ([`draft::Draft`]). The frontend keeps it and gives it to the
//! renderer.
//!
//! This crate is pure Rust: no web, GPU or file system code. `toile-web` is the bridge to
//! JavaScript. The serde shape of `Command` and `Snapshot` is the wire format; the tests at
//! the end of this file pin it.
//!
//! The engine also owns the project file: [`Engine::save`] gives the open project as bytes and
//! [`Engine::load`] opens them again (`document.rs`: format, version, migrations).

/// The text of a built-in file as `build.rs` copied it to `OUT_DIR`.
macro_rules! built_in {
    ($path:literal) => {
        include_str!(concat!(env!("OUT_DIR"), $path))
    };
}

mod allowance;
pub mod body;
mod collection;
mod colorway;
mod command;
mod curve;
mod darts;
mod design;
mod document;
pub mod draft;
mod edit;
mod elastic;
mod error;
pub mod fabric;
mod flat;
mod fold;
pub mod geometry;
mod gesture;
mod history;
mod hit;
mod id;
mod image;
mod interfacing;
mod laid;
mod layer;
pub mod line_draft;
mod lining;
mod mannequin;
mod marks;
pub mod measure;
mod mesh_edge;
pub mod message;
mod offset;
mod outfit;
mod pattern;
mod piece;
mod placement;
mod presets;
mod print;
mod project;
pub mod redo;
mod reshape;
pub mod sample;
mod seam;
mod snapshot;
mod tech_pack;
pub mod template;
mod trace;
mod trim;
mod worn;

pub use allowance::{
    AllowanceSnapshot, CuttingLine, DEFAULT_ALLOWANCE, EXPORT_TOLERANCE, MAX_ALLOWANCE,
    SNAPSHOT_TOLERANCE, SegmentAllowanceSnapshot,
};
pub use colorway::{ColorwayPiece, ColorwaySnapshot};
pub use command::Command;
pub use darts::{DartSnapshot, DartValue, PleatSnapshot, RunImages};
pub use design::{
    Chosen, DesignNames, DesignSize, DesignSnapshot, Drafting, DraftingFormula, DraftingStep,
    Recipe,
};
pub use design::{DesignHandle, DesignPlace};
pub use document::{FILE_FORMAT, FILE_VERSION, LoadError, MAX_FILE_BYTES};
pub use edit::{HandleEnd, SegmentKind};
pub use elastic::{ELASTIC_RANGE, ElasticBand, ElasticSnapshot};
pub use error::{CommandError, MAX_NAME_LENGTH};
pub use fabric::{
    BendingFrom, DEFAULT_PRESET, Fabric, FabricPreset, FabricProperties, FabricSnapshot, PRESETS,
    preset,
};
pub use fabric::{QUILT_SIZE_RANGE, Quilt, QuiltPattern};
pub use flat::{FlatShape, FlatView};
pub use history::MAX_UNDO_STEPS;
pub use hit::{HandleHit, PointHit, SegmentHit};
pub use id::{
    ColorwayId, DartId, DesignId, FabricId, ImageId, InternalLineId, LogoId, NotchId, PieceId,
    PleatId, PointId, PrintId, SeamId, TrimId,
};
pub use image::{
    Image, ImageBytes, ImageError, ImageFormat, ImageInfo, MAX_IMAGE_BYTES, MAX_IMAGE_SIDE,
    MAX_PROJECT_IMAGE_BYTES,
};
pub use interfacing::{Added, MAX_STRIP_WIDTH, MIN_STRIP_WIDTH, Strip, Weight};
pub use layer::MAX_LAYER;
pub use lining::{DEFAULT_SHORTER, LINING_FABRIC, LINING_SUFFIX, Lining, MAX_SHORTER, MIN_SHORTER};
pub use mannequin::check_mannequin;
pub use marks::{NotchHit, OutlineHit, RunHit};
pub use measure::{
    FABRIC_TYPES, FabricMeasurements, FabricType, HangingTest, MeasuredValues, MeasurementError,
    MeasurementField,
};
mod grade;
pub use grade::{GradingSnapshot, MAX_SIZES, OWN_SIZE, SizeEntry, SizeGap};
pub use mesh_edge::{DEFAULT_MESH_EDGE_LENGTH, MAX_MESH_EDGE_LENGTH, MIN_MESH_EDGE_LENGTH};
pub use message::Message;
pub use offset::{AllowanceError, MITER_LIMIT};
pub use pattern::{Pattern, PatternError, PatternFold, PatternPiece, PatternStrip, PatternVariant};
pub use piece::{
    AUTOMATIC_LENGTH, Allowance, Curve, DART_ANGLE, DART_LENGTH, DART_WIDTH, Dart, DartShape,
    DartSize, EDGE_MARGIN, EdgeLine, FullDart, FullLine, FullNotch, FullPleat, FullSegment,
    GrainPlacement, Grainline, InternalLine, MIN_AREA, MIN_GRAIN_LENGTH, MIN_SEGMENT_LENGTH,
    Mirror, NOTCH_DEPTH, Notch, ON_OUTLINE_TOLERANCE, OutlineSegment, PLEAT_DEPTH, PLEAT_LENGTH,
    Piece, PieceGeometry, Pleat, PleatKind, PleatLine, PleatLineKind, PleatShape, PleatSize, Run,
    normalize_angle,
};
pub use piece::{FoldedCut, JOIN_TOLERANCE};
pub use placement::{
    DEFAULT_OFFSET_MM, MAX_OFFSET_MM, MAX_SHIFT_MM, MIN_OFFSET_MM, Placement,
    placed_lifted_positions, placed_positions,
};
pub use print::{
    ImageSnapshot, ImageUsage, LOGO_POSITION_RANGE, LOGO_WIDTH_RANGE, Logo, LogoSnapshot,
    OFFSET_RANGE, Print, PrintSnapshot, PrintValue, REPEAT_RANGE, turn_angle,
};
pub use reshape::{MirrorAxis, Preview};
pub use seam::{
    EdgeSpan, SEAM_COLORS, SEAM_TOLERANCE, Seam, SeamEase, SeamOrigin, SeamSideSnapshot,
    SeamSnapshot, SewnEdge, SewnSeam, SpanGeometry, TakenIn,
};
pub use snapshot::{
    GrainlineSnapshot, InternalLineSnapshot, NotchSnapshot, PieceSnapshot, PointSnapshot,
    ProjectSnapshot, SegmentSnapshot, Snapshot,
};
pub use tech_pack::{
    TechPack, TechPackColorway, TechPackEdge, TechPackError, TechPackFabric, TechPackLogo,
    TechPackLook, TechPackMeasure, TechPackOption, TechPackPiece, TechPackPrint, TechPackSeam,
    TechPackSide, TechPackTrim,
};
pub use toile_avatar::Measurements;
pub use trace::TracePart;
pub use trim::{
    BUTTON_COLOR, BUTTON_COUNT_RANGE, BUTTON_MARGIN_RANGE, BUTTON_OFFSET_RANGE, BUTTON_SIZE_RANGE,
    BUTTON_SPACING_RANGE, ButtonRow, INVISIBLE_ZIP_HALF_WIDTH, STITCH_DASH, STITCH_GAP,
    STITCH_OFFSET_RANGE, STITCH_ROW_GAP, STITCH_WIDTH, Trim, TrimItem, TrimLine, TrimSnapshot,
    TrimSpec, TrimValue, ZIP_HALF_WIDTH, ZIP_LENGTH_RANGE,
};
pub use worn::{CollarKind, Worn};

use geometry::Point;
use history::History;
use id::IdSource;
use project::Project;
use std::sync::Arc;

/// The state of one Toile session: the open project, if there is one, and its undo history.
#[derive(Debug, Default)]
pub struct Engine {
    project: Option<Project>,
    history: History,
    /// Outside the project and the history: an ID is never given twice in a session.
    ids: IdSource,
    revision: u64,
    /// See [`Engine::generation`].
    generation: u64,
    /// The open gesture (a drag): its edits become one undo step. See `gesture.rs`.
    gesture: Option<gesture::Gesture>,
    /// The engine with the pieces in the size on the avatar, if it is not their base size
    /// (v2 ticket 33): [`Engine::sized`].
    sized: Option<Box<Engine>>,
}

impl Engine {
    /// An engine with no open project.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies one command and returns the snapshot after it. If the command is not valid, the
    /// state does not change and the error says why.
    pub fn apply(&mut self, command: Command) -> Result<Snapshot, CommandError> {
        let changed = match command {
            Command::NewProject { name } => {
                self.project = Some(Project::new(piece::clean_name(&name)?));
                self.history.clear();
                self.gesture = None;
                self.generation += 1;
                true
            }
            Command::Undo => {
                let committed = self.commit_gesture();
                committed
                    | match &mut self.project {
                        Some(project) => self.history.undo(project),
                        None => false,
                    }
            }
            Command::Redo => {
                let committed = self.commit_gesture();
                committed
                    | match &mut self.project {
                        Some(project) => self.history.redo(project),
                        None => false,
                    }
            }
            // The design on screen (v2 ticket 12): not an undo step.
            Command::ShowDesign { design } => {
                let committed = self.commit_gesture();
                let project = self.project.as_mut().ok_or(CommandError::NoProject)?;
                project.show(design)? | committed
            }
            Command::BeginGesture => self.begin_gesture()?,
            Command::CommitGesture => self.commit_gesture(),
            Command::CancelGesture => self.cancel_gesture(),
            edit => {
                let project = self.project.as_mut().ok_or(CommandError::NoProject)?;
                let before = project.clone();
                let left = (project.has_live_designs() && !matches!(edit, Command::GradeByHand))
                    .then(|| (edit.clone(), self.ids.clone()));
                project.lost_seams = 0;
                match project.apply(edit, &mut self.ids) {
                    Ok(Some(label)) => {
                        // A design that the edit takes off its template takes its sizes with it.
                        if let Some((edit, ids)) = left
                            && let Err(error) = self.graded_before(&edit, &before, &ids)
                        {
                            self.project = Some(before);
                            return Err(error);
                        }
                        // A design that is gone is not on screen any more.
                        if let Some(project) = &mut self.project {
                            project.shown = project.shown_id();
                        }
                        self.record(label, before);
                        true
                    }
                    Ok(None) => false,
                    Err(error) => {
                        *project = before;
                        return Err(error);
                    }
                }
            }
        };
        if changed {
            self.revision += 1;
            self.resize();
        }
        Ok(self.snapshot())
    }

    /// The current state, as the frontend shows it.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            revision: self.revision,
            project: (self.project.as_ref())
                .map(|p| p.snapshot(self.gesture.as_ref().map(|g| g.gaps.as_slice()))),
            undo: self.history.undo_label().map(str::to_owned),
            redo: self.history.redo_label().map(str::to_owned),
        }
    }

    /// How many seams the last command could not keep, if it was a join: those on the edges
    /// that are gone. Seams that became one are not lost.
    pub fn lost_seams(&self) -> usize {
        self.project.as_ref().map_or(0, |p| p.lost_seams)
    }

    /// The largest distance that smoothing moved the outline in the last slash and spread, mm.
    pub fn smoothed_move(&self) -> f64 {
        self.project.as_ref().map_or(0.0, |p| p.smoothed)
    }

    /// Increases by one for each command that changes the state. A view that caches drawing
    /// data compares it.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The pieces on screen, in drawing order (the last on top): those of the design on screen
    /// (v2 ticket 12, `collection.rs`). The views and the outputs work on these.
    pub fn pieces(&self) -> impl Iterator<Item = &Piece> {
        self.all_pieces().filter(|piece| self.is_shown(piece.id()))
    }

    /// The pieces of every design of the open project, in drawing order.
    pub fn all_pieces(&self) -> impl Iterator<Item = &Piece> {
        self.project
            .iter()
            .flat_map(|project| project.pieces.iter().map(Arc::as_ref))
    }

    pub fn piece(&self, id: PieceId) -> Option<&Piece> {
        self.project.as_ref()?.piece(id)
    }

    /// True if the piece is on screen: it is not a piece of a design that is not shown.
    pub fn is_shown(&self, id: PieceId) -> bool {
        self.project.as_ref().is_none_or(|p| p.is_shown(id))
    }

    /// Changes when another project is open (a new one or a file): what the frontend keeps for
    /// the designs of a project is for one generation.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The designs worn together, from inside to outside (v2 ticket 34, `outfit.rs`).
    pub fn outfit(&self) -> &[DesignId] {
        self.project.as_ref().map_or(&[], |p| &p.outfit)
    }

    /// The design on screen, if the project has designs.
    pub fn shown_design(&self) -> Option<DesignId> {
        self.project.as_ref()?.shown_id()
    }

    /// True if the piece is one of the design, or in no design: its cloth can have it
    /// (v2 ticket 12).
    pub fn is_of_design(&self, piece: PieceId, design: DesignId) -> bool {
        self.project.as_ref().is_some_and(|project| {
            project.piece(piece).is_some()
                && project
                    .designs
                    .iter()
                    .all(|d| d.id == design || d.pieces.iter().all(|p| p.piece != piece))
                && project.designs.iter().any(|d| d.id == design)
        })
    }

    /// The pieces of a design that are on the avatar.
    pub fn placed_pieces_of(&self, design: DesignId) -> Vec<PieceId> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        project
            .designs
            .iter()
            .filter(|d| d.id == design)
            .flat_map(|d| &d.pieces)
            .filter(|p| {
                project
                    .piece(p.piece)
                    .is_some_and(|piece| piece.placement().is_some())
            })
            .map(|p| p.piece)
            .collect()
    }

    /// How many designs the project has.
    pub fn design_count(&self) -> usize {
        self.project.as_ref().map_or(0, |p| p.designs.len())
    }

    /// The fabrics of the open project (ticket 18).
    pub fn fabrics(&self) -> &[Fabric] {
        self.project
            .as_ref()
            .map_or(&[], |project| &project.fabrics)
    }

    /// The uploaded images of the open project (v2 ticket 11), in the order they were added.
    pub fn images(&self) -> &[Image] {
        self.project.as_ref().map_or(&[], |project| &project.images)
    }

    pub fn image(&self, id: ImageId) -> Option<&Image> {
        self.images().iter().find(|image| image.id == id)
    }

    /// The prints of the open project (v2 ticket 11).
    pub fn prints(&self) -> &[Print] {
        self.project.as_ref().map_or(&[], |project| &project.prints)
    }

    /// The logos of the open project (v2 ticket 11).
    pub fn logos(&self) -> &[Logo] {
        self.project.as_ref().map_or(&[], |project| &project.logos)
    }

    /// The mannequin's measurements of the design on screen (ticket 44, v2 ticket 12), or the
    /// default without a project.
    pub fn mannequin(&self) -> Measurements {
        self.project
            .as_ref()
            .map_or(Measurements::DEFAULT, Project::body)
    }

    /// The mannequin's measurements of a design: in an outfit, the outer one's.
    pub fn mannequin_of_design(&self, design: DesignId) -> Measurements {
        self.project.as_ref().map_or(Measurements::DEFAULT, |p| {
            p.body_at(p.design_index(design).ok())
        })
    }

    /// What the design on screen is made of, if it has a recipe: the template and the details,
    /// without their options (v2 ticket 04: a change of an option goes on from the cloth's drape,
    /// another detail is another garment).
    pub fn designs_made_of(&self) -> Vec<(DesignId, String, Vec<String>)> {
        let shown = self.shown_design();
        let designs = self.project.as_ref().map_or(&[][..], |p| &p.designs);
        designs
            .iter()
            .filter(|design| Some(design.id) == shown)
            .filter_map(|design| {
                let recipe = design.recipe.as_ref()?;
                let details = recipe.details.iter().map(|d| d.id.clone()).collect();
                Some((design.id, recipe.template.clone(), details))
            })
            .collect()
    }

    /// Whether the shown design's cloth starts from its placement when the design is made again
    /// at another size (v2 ticket 35, the template's `remakeFromPlacement`).
    pub fn remakes_from_placement(&self) -> bool {
        self.designs_made_of()
            .iter()
            .any(|(_, id, _)| template::template(id).is_some_and(|t| t.remake_from_placement))
    }

    /// Whether the open project's cloth collides with itself (ticket 46); off without a project.
    pub fn cloth_collision(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|project| project.cloth_collision)
    }

    /// The fabric of a piece for the solver and the 3D view: its project fabric's properties and
    /// color, or the default preset and no color (the 3D view's cloth color).
    pub fn piece_fabric(&self, id: PieceId) -> Option<(FabricProperties, Option<&str>)> {
        let piece = self.piece(id)?;
        Some(fabric::piece_fabric(self.fabrics(), piece.fabric()))
    }

    /// The piece under a pointer at `at` (mm). An outline within `tolerance` mm wins (the nearest;
    /// on a tie, the piece on top); else the smallest piece that contains the point. Pieces have
    /// no fill, but a click inside a piece selects it. A folded piece is its full shape.
    pub fn piece_at(&self, at: Point, tolerance: f64) -> Option<PieceId> {
        if !at.is_finite() {
            return None;
        }
        let flatten = (tolerance * 0.25).clamp(1e-3, 0.5);
        let mut nearest: Option<(f64, PieceId)> = None;
        let mut smallest: Option<(f64, PieceId)> = None;
        for piece in self.pieces() {
            let path = piece.full_path();
            let distance = path.distance_to(at, flatten);
            if distance <= tolerance && nearest.is_none_or(|(d, _)| distance <= d) {
                nearest = Some((distance, piece.id()));
            }
            if path.contains(at, flatten) {
                let area = path.signed_area().abs();
                if smallest.is_none_or(|(a, _)| area <= a) {
                    smallest = Some((area, piece.id()));
                }
            }
        }
        nearest.or(smallest).map(|(_, id)| id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// 100 × 50 mm.
    fn rectangle(x: f64, y: f64) -> Vec<Point> {
        vec![
            p(x, y),
            p(x + 100.0, y),
            p(x + 100.0, y + 50.0),
            p(x, y + 50.0),
        ]
    }

    fn add(points: Vec<Point>) -> Command {
        Command::AddPiece {
            points,
            name: "Piece".into(),
        }
    }

    /// An engine with a new project.
    fn engine() -> Engine {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
    }

    fn pieces(snapshot: &Snapshot) -> &[PieceSnapshot] {
        &snapshot.project.as_ref().unwrap().pieces
    }

    fn names(snapshot: &Snapshot) -> Vec<&str> {
        pieces(snapshot).iter().map(|p| p.name.as_str()).collect()
    }

    /// The pieces with their point IDs and positions: what must come back after undo and redo.
    fn model(engine: &Engine) -> Vec<Piece> {
        engine.pieces().cloned().collect()
    }

    #[test]
    fn a_new_engine_has_no_project() {
        let engine = Engine::new();
        assert_eq!(
            engine.snapshot(),
            Snapshot {
                revision: 0,
                project: None,
                undo: None,
                redo: None,
            }
        );
        assert_eq!(engine.pieces().count(), 0);
    }

    #[test]
    fn new_project_gives_an_empty_project() {
        let mut engine = Engine::new();
        let snapshot = engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        assert_eq!(snapshot.revision, 1);
        assert_eq!(engine.revision(), 1);
        let project = snapshot.project.expect("a project after NewProject");
        assert_eq!(project.piece_count, 0);
        assert_eq!(project.name, "Untitled");
        assert_eq!((snapshot.undo, snapshot.redo), (None, None));
    }

    #[test]
    fn apply_returns_the_same_snapshot_as_snapshot() {
        let mut engine = engine();
        let returned = engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        assert_eq!(returned, engine.snapshot());
    }

    #[test]
    fn edits_need_a_project() {
        let mut engine = Engine::new();
        assert_eq!(
            engine.apply(add(rectangle(0.0, 0.0))),
            Err(CommandError::NoProject)
        );
        // Undo and redo without a project do nothing.
        assert_eq!(engine.apply(Command::Undo).unwrap().revision, 0);
        assert_eq!(engine.apply(Command::Redo).unwrap().revision, 0);
    }

    #[test]
    fn add_piece_measures_and_names_the_piece() {
        let mut engine = engine();
        let snapshot = engine
            .apply(add(vec![p(0.0, 0.0), p(30.0, 0.0), p(0.0, 40.0)]))
            .unwrap();
        assert_eq!(snapshot.revision, 2);
        let piece = &pieces(&snapshot)[0];
        assert_eq!(piece.name, "Piece 1");
        assert_eq!(piece.point_count, 3);
        assert_eq!((piece.width, piece.height), (30.0, 40.0));
        assert_eq!(piece.area, 600.0);
        assert_eq!(piece.perimeter, 120.0);
        assert_eq!(snapshot.project.as_ref().unwrap().piece_count, 1);
        assert_eq!(snapshot.undo.as_deref(), Some("undo.addPiece"));

        // The next free name.
        engine.apply(add(rectangle(200.0, 0.0))).unwrap();
        let snapshot = engine.apply(add(rectangle(400.0, 0.0))).unwrap();
        assert_eq!(names(&snapshot), ["Piece 1", "Piece 2", "Piece 3"]);
        let second = pieces(&snapshot)[1].id;
        engine
            .apply(Command::DeletePieces {
                pieces: vec![second],
            })
            .unwrap();
        let snapshot = engine.apply(add(rectangle(600.0, 0.0))).unwrap();
        assert_eq!(names(&snapshot), ["Piece 1", "Piece 3", "Piece 2"]);
    }

    #[test]
    fn add_piece_keeps_the_closing_rules() {
        let mut engine = engine();
        let before = engine.snapshot();
        for (points, error) in [
            (vec![p(0.0, 0.0), p(10.0, 0.0)], CommandError::TooFewPoints),
            (
                vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 0.0), p(0.0, 10.0)],
                CommandError::ZeroLengthSegment,
            ),
            (
                vec![p(0.0, 0.0), p(10.0, 0.0), p(20.0, 0.0)],
                CommandError::NoArea,
            ),
        ] {
            assert_eq!(engine.apply(add(points)), Err(error));
        }
        assert_eq!(
            engine.snapshot(),
            before,
            "a refused command changes nothing"
        );
    }

    #[test]
    fn undo_and_redo_add_piece() {
        let mut engine = engine();
        engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        let added = model(&engine);

        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(undone.revision, 3);
        assert_eq!(pieces(&undone).len(), 0);
        assert_eq!(undone.undo, None);
        assert_eq!(undone.redo.as_deref(), Some("undo.addPiece"));

        let redone = engine.apply(Command::Redo).unwrap();
        assert_eq!(redone.revision, 4);
        assert_eq!(model(&engine), added, "the same piece, with the same IDs");
        assert_eq!(redone.undo.as_deref(), Some("undo.addPiece"));
        assert_eq!(redone.redo, None);
    }

    #[test]
    fn undo_and_redo_rename_piece() {
        let mut engine = engine();
        let snapshot = engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        let id = pieces(&snapshot)[0].id;
        let renamed = engine
            .apply(Command::RenamePiece {
                piece: id,
                name: "  Front bodice ".into(),
            })
            .unwrap();
        assert_eq!(names(&renamed), ["Front bodice"]);
        assert_eq!(renamed.undo.as_deref(), Some("undo.renamePiece"));
        assert_eq!(engine.piece(id).unwrap().name(), "Front bodice");

        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(names(&undone), ["Piece 1"]);
        assert_eq!(pieces(&undone)[0].id, id);
        let redone = engine.apply(Command::Redo).unwrap();
        assert_eq!(names(&redone), ["Front bodice"]);
    }

    #[test]
    fn rename_piece_errors_and_no_change() {
        let mut engine = engine();
        let snapshot = engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        let id = pieces(&snapshot)[0].id;
        assert_eq!(
            engine.apply(Command::RenamePiece {
                piece: id,
                name: "  ".into()
            }),
            Err(CommandError::EmptyName)
        );
        assert_eq!(
            engine.apply(Command::RenamePiece {
                piece: PieceId(999),
                name: "Back".into()
            }),
            Err(CommandError::PieceNotFound(PieceId(999)))
        );
        // The same name: no undo step and no new revision.
        let same = engine
            .apply(Command::RenamePiece {
                piece: id,
                name: "Piece 1 ".into(),
            })
            .unwrap();
        assert_eq!(same, snapshot);
        assert_eq!(engine.history.len(), (1, 0));
    }

    #[test]
    fn undo_and_redo_delete_pieces() {
        let mut engine = engine();
        engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        engine.apply(add(rectangle(200.0, 0.0))).unwrap();
        let snapshot = engine.apply(add(rectangle(400.0, 0.0))).unwrap();
        let ids: Vec<PieceId> = pieces(&snapshot).iter().map(|p| p.id).collect();
        let all = model(&engine);

        let one = engine
            .apply(Command::DeletePieces {
                pieces: vec![ids[1]],
            })
            .unwrap();
        assert_eq!(names(&one), ["Piece 1", "Piece 3"]);
        assert_eq!(one.undo.as_deref(), Some("undo.deletePiece"));
        let two = engine
            .apply(Command::DeletePieces {
                pieces: vec![ids[2], ids[0]],
            })
            .unwrap();
        assert_eq!(pieces(&two).len(), 0);
        assert_eq!(two.undo.as_deref(), Some("undo.deletePieces"));

        engine.apply(Command::Undo).unwrap();
        let back = engine.apply(Command::Undo).unwrap();
        assert_eq!(
            model(&engine),
            all,
            "the pieces come back in their places, with their IDs"
        );
        assert_eq!(back.redo.as_deref(), Some("undo.deletePiece"));
        engine.apply(Command::Redo).unwrap();
        let redone = engine.apply(Command::Redo).unwrap();
        assert_eq!(pieces(&redone).len(), 0);
    }

    #[test]
    fn delete_pieces_errors_and_no_change() {
        let mut engine = engine();
        let snapshot = engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        let id = pieces(&snapshot)[0].id;
        assert_eq!(
            engine.apply(Command::DeletePieces {
                pieces: vec![id, PieceId(77)]
            }),
            Err(CommandError::PieceNotFound(PieceId(77)))
        );
        assert_eq!(engine.snapshot(), snapshot, "no piece is deleted");
        let empty = engine
            .apply(Command::DeletePieces { pieces: vec![] })
            .unwrap();
        assert_eq!(empty, snapshot);
    }

    #[test]
    fn a_new_change_clears_redo_and_ids_are_never_given_again() {
        let mut engine = engine();
        engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        let first = model(&engine);
        engine.apply(Command::Undo).unwrap();
        let snapshot = engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        assert_eq!(snapshot.redo, None);
        let second = model(&engine);
        assert_ne!(first[0].id(), second[0].id(), "undo does not free an ID");
        let first_points: Vec<PointId> = first[0].outline().iter().map(|s| s.start).collect();
        assert!(
            second[0]
                .outline()
                .iter()
                .all(|s| !first_points.contains(&s.start))
        );
        // Redo has nothing to do now.
        let same = engine.apply(Command::Redo).unwrap();
        assert_eq!(same, snapshot);
    }

    #[test]
    fn ids_are_stable_over_many_undo_and_redo_steps() {
        let mut engine = engine();
        let mut states = vec![model(&engine)];
        engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        states.push(model(&engine));
        engine.apply(add(rectangle(200.0, 0.0))).unwrap();
        states.push(model(&engine));
        let id = engine.pieces().next().unwrap().id();
        engine
            .apply(Command::RenamePiece {
                piece: id,
                name: "Front".into(),
            })
            .unwrap();
        states.push(model(&engine));
        engine
            .apply(Command::DeletePieces { pieces: vec![id] })
            .unwrap();
        states.push(model(&engine));

        for expected in states.iter().rev().skip(1) {
            engine.apply(Command::Undo).unwrap();
            assert_eq!(&model(&engine), expected);
        }
        assert_eq!(engine.snapshot().undo, None);
        for expected in states.iter().skip(1) {
            engine.apply(Command::Redo).unwrap();
            assert_eq!(&model(&engine), expected);
        }
    }

    #[test]
    fn new_project_clears_the_history() {
        let mut engine = engine();
        engine.apply(add(rectangle(0.0, 0.0))).unwrap();
        engine.apply(Command::Undo).unwrap();
        let snapshot = engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        assert_eq!((snapshot.undo, snapshot.redo), (None, None));
        assert_eq!(snapshot.project.unwrap().piece_count, 0);
    }

    #[test]
    fn the_history_keeps_the_last_steps() {
        let mut engine = engine();
        for i in 0..MAX_UNDO_STEPS + 5 {
            engine.apply(add(rectangle(i as f64 * 200.0, 0.0))).unwrap();
        }
        let mut undone = 0;
        while engine.snapshot().undo.is_some() {
            engine.apply(Command::Undo).unwrap();
            undone += 1;
        }
        assert_eq!(undone, MAX_UNDO_STEPS);
        assert_eq!(engine.pieces().count(), 5);
    }

    #[test]
    fn piece_at_finds_outlines_then_insides() {
        let mut engine = engine();
        assert_eq!(engine.piece_at(p(10.0, 10.0), 1.0), None);
        // A large piece, and a small one inside it.
        engine
            .apply(add(vec![
                p(0.0, 0.0),
                p(300.0, 0.0),
                p(300.0, 300.0),
                p(0.0, 300.0),
            ]))
            .unwrap();
        let snapshot = engine.apply(add(rectangle(100.0, 100.0))).unwrap();
        let (large, small) = (pieces(&snapshot)[0].id, pieces(&snapshot)[1].id);
        assert_eq!(
            engine.piece_at(p(150.0, 120.0), 1.0),
            Some(small),
            "inside both"
        );
        assert_eq!(engine.piece_at(p(50.0, 50.0), 1.0), Some(large));
        assert_eq!(
            engine.piece_at(p(-0.8, 50.0), 1.0),
            Some(large),
            "near the outline"
        );
        assert_eq!(engine.piece_at(p(-1.2, 50.0), 1.0), None);
        // On the outline of the large piece, but inside the small one: the outline wins.
        assert_eq!(engine.piece_at(p(150.0, 99.5), 1.0), Some(small));
        assert_eq!(engine.piece_at(p(f64::NAN, 0.0), 1.0), None);
    }

    // The wire format. If one of these tests fails, also change the TypeScript types in
    // crates/web/src/lib.rs.

    #[test]
    fn command_wire_format() {
        let cases = [
            (
                Command::NewProject {
                    name: "Untitled".into(),
                },
                json!({ "type": "newProject", "name": "Untitled" }),
            ),
            (
                Command::RenameProject {
                    name: "Shirt".into(),
                },
                json!({ "type": "renameProject", "name": "Shirt" }),
            ),
            (
                Command::AddPiece {
                    points: vec![p(0.0, 0.0), p(10.5, 0.0), p(0.0, 20.0)],
                    name: "Piece".into(),
                },
                json!({ "type": "addPiece", "points": [{ "x": 0.0, "y": 0.0 }, { "x": 10.5, "y": 0.0 }, { "x": 0.0, "y": 20.0 }], "name": "Piece" }),
            ),
            (
                Command::RenamePiece {
                    piece: PieceId(3),
                    name: "Front".into(),
                },
                json!({ "type": "renamePiece", "piece": 3, "name": "Front" }),
            ),
            (
                Command::DeletePieces {
                    pieces: vec![PieceId(3), PieceId(9)],
                },
                json!({ "type": "deletePieces", "pieces": [3, 9] }),
            ),
            (Command::Undo, json!({ "type": "undo" })),
            (Command::Redo, json!({ "type": "redo" })),
            (
                Command::MovePoints {
                    points: vec![PointId(2), PointId(4)],
                    delta: p(1.5, -2.0),
                },
                json!({ "type": "movePoints", "points": [2, 4], "delta": { "x": 1.5, "y": -2.0 } }),
            ),
            (
                Command::SetPointPosition {
                    point: PointId(2),
                    position: p(10.0, 20.0),
                },
                json!({ "type": "setPointPosition", "point": 2, "position": { "x": 10.0, "y": 20.0 } }),
            ),
            (
                Command::ConvertSegment {
                    segment: PointId(2),
                    kind: SegmentKind::Cubic,
                },
                json!({ "type": "convertSegment", "segment": 2, "kind": "cubic" }),
            ),
            (
                Command::ConvertSegment {
                    segment: PointId(2),
                    kind: SegmentKind::Line,
                },
                json!({ "type": "convertSegment", "segment": 2, "kind": "line" }),
            ),
            (
                Command::MoveHandle {
                    segment: PointId(2),
                    handle: HandleEnd::End,
                    position: p(5.0, 6.0),
                },
                json!({ "type": "moveHandle", "segment": 2, "handle": "end", "position": { "x": 5.0, "y": 6.0 } }),
            ),
            (
                Command::InsertPoint {
                    segment: PointId(2),
                    t: 0.5,
                },
                json!({ "type": "insertPoint", "segment": 2, "t": 0.5 }),
            ),
            (
                Command::DeletePoints {
                    points: vec![PointId(3)],
                },
                json!({ "type": "deletePoints", "points": [3] }),
            ),
            (
                Command::SetSegmentLength {
                    segment: PointId(2),
                    length: 120.0,
                },
                json!({ "type": "setSegmentLength", "segment": 2, "length": 120.0 }),
            ),
            (
                Command::SetMeshEdgeLength {
                    pieces: vec![PieceId(3)],
                    length: 12.5,
                },
                json!({ "type": "setMeshEdgeLength", "pieces": [3], "length": 12.5 }),
            ),
            (
                Command::SetPieceLayer {
                    pieces: vec![PieceId(3), PieceId(4)],
                    layer: 1,
                },
                json!({ "type": "setPieceLayer", "pieces": [3, 4], "layer": 1 }),
            ),
            (
                Command::SetClothCollision { on: false },
                json!({ "type": "setClothCollision", "on": false }),
            ),
            (
                Command::SetMannequin {
                    mannequin: Measurements {
                        height: 168.0,
                        bust: 92.0,
                        waist: 74.5,
                        hip: 100.0,
                        ..Measurements::DEFAULT
                    },
                },
                json!({ "type": "setMannequin", "mannequin": { "kind": "female", "height": 168.0, "bust": 92.0, "waist": 74.5, "hip": 100.0, "neck": 39.4, "shoulder": 35.6, "backLength": 44.5, "armLength": 59.1, "underBust": 75.9, "upperArm": 26.1, "thigh": 50.8, "crotchHeight": 70.6 } }),
            ),
            (Command::BeginGesture, json!({ "type": "beginGesture" })),
            (Command::CommitGesture, json!({ "type": "commitGesture" })),
            (Command::CancelGesture, json!({ "type": "cancelGesture" })),
            (
                Command::AddInternalLine {
                    piece: PieceId(1),
                    points: vec![p(1.0, 2.0), p(3.0, 4.0)],
                },
                json!({ "type": "addInternalLine", "piece": 1, "points": [{ "x": 1.0, "y": 2.0 }, { "x": 3.0, "y": 4.0 }] }),
            ),
            (
                Command::SetFoldAngle {
                    lines: vec![InternalLineId(7)],
                    angle: -90.0,
                },
                json!({ "type": "setFoldAngle", "lines": [7], "angle": -90.0 }),
            ),
            (
                Command::DeleteInternalLines {
                    lines: vec![InternalLineId(7)],
                },
                json!({ "type": "deleteInternalLines", "lines": [7] }),
            ),
            (
                Command::AddNotch {
                    segment: PointId(2),
                    fraction: 0.25,
                },
                json!({ "type": "addNotch", "segment": 2, "fraction": 0.25 }),
            ),
            (
                Command::MoveNotch {
                    notch: NotchId(8),
                    segment: PointId(3),
                    fraction: 0.5,
                },
                json!({ "type": "moveNotch", "notch": 8, "segment": 3, "fraction": 0.5 }),
            ),
            (
                Command::DeleteNotches {
                    notches: vec![NotchId(8)],
                },
                json!({ "type": "deleteNotches", "notches": [8] }),
            ),
            (
                Command::SetGrainAngle {
                    piece: PieceId(1),
                    angle: 45.0,
                },
                json!({ "type": "setGrainAngle", "piece": 1, "angle": 45.0 }),
            ),
            (
                Command::SetGrainline {
                    piece: PieceId(1),
                    angle: -45.0,
                    placement: Some(GrainPlacement {
                        center: p(10.0, 20.0),
                        length: 50.0,
                    }),
                },
                json!({ "type": "setGrainline", "piece": 1, "angle": -45.0, "placement": { "center": { "x": 10.0, "y": 20.0 }, "length": 50.0 } }),
            ),
            (
                Command::SetGrainline {
                    piece: PieceId(1),
                    angle: 0.0,
                    placement: None,
                },
                json!({ "type": "setGrainline", "piece": 1, "angle": 0.0, "placement": null }),
            ),
            // Placement on the avatar (ticket 14).
            (
                Command::PlacePieces {
                    pieces: vec![PieceId(1), PieceId(5)],
                    point: Some("torso-front".into()),
                },
                json!({ "type": "placePieces", "pieces": [1, 5], "point": "torso-front" }),
            ),
            (
                Command::PlacePieces {
                    pieces: vec![PieceId(1)],
                    point: None,
                },
                json!({ "type": "placePieces", "pieces": [1], "point": null }),
            ),
            (
                Command::SetPlacement {
                    piece: PieceId(1),
                    placement: Placement {
                        point: "arm-left".into(),
                        offset: 45.0,
                        shift: p(10.0, -20.0),
                        rotation: 90.0,
                        flip: true,
                    },
                },
                json!({ "type": "setPlacement", "piece": 1, "placement": { "point": "arm-left", "offset": 45.0, "shift": { "x": 10.0, "y": -20.0 }, "rotation": 90.0, "flip": true } }),
            ),
            (
                Command::UnplacePieces {
                    pieces: vec![PieceId(1)],
                },
                json!({ "type": "unplacePieces", "pieces": [1] }),
            ),
            // Seam allowance (ticket 07).
            (
                Command::SetAllowance {
                    pieces: vec![PieceId(1), PieceId(5)],
                    width: 12.5,
                },
                json!({ "type": "setAllowance", "pieces": [1, 5], "width": 12.5 }),
            ),
            (
                Command::SetSegmentAllowance {
                    segments: vec![PointId(2)],
                    width: Some(0.0),
                },
                json!({ "type": "setSegmentAllowance", "segments": [2], "width": 0.0 }),
            ),
            (
                Command::SetSegmentAllowance {
                    segments: vec![PointId(2), PointId(3)],
                    width: None,
                },
                json!({ "type": "setSegmentAllowance", "segments": [2, 3], "width": null }),
            ),
            (
                Command::AddFabric {
                    preset: "denim".into(),
                    name: "Denim".into(),
                    pieces: vec![PieceId(1)],
                },
                json!({ "type": "addFabric", "preset": "denim", "name": "Denim", "pieces": [1] }),
            ),
            (
                Command::SetPieceFabric {
                    pieces: vec![PieceId(1)],
                    fabric: Some(FabricId(9)),
                },
                json!({ "type": "setPieceFabric", "pieces": [1], "fabric": 9 }),
            ),
            (
                Command::EditFabric {
                    fabric: FabricId(9),
                    name: "Denim".into(),
                    color: "#34425e".into(),
                    properties: FabricProperties {
                        stretch_warp: 2900.0,
                        stretch_weft: 1700.0,
                        shear: 60.0,
                        bend_warp: 60.0,
                        bend_weft: 40.0,
                        density: 400.0,
                        thickness: 0.9,
                        friction: 0.3,
                        stretch_limit: 0.0,
                    },
                },
                json!({ "type": "editFabric", "fabric": 9, "name": "Denim", "color": "#34425e", "properties": { "stretchWarp": 2900.0, "stretchWeft": 1700.0, "shear": 60.0, "bendWarp": 60.0, "bendWeft": 40.0, "density": 400.0, "thickness": 0.9, "friction": 0.3 } }),
            ),
            (
                Command::DeleteFabric {
                    fabric: FabricId(9),
                },
                json!({ "type": "deleteFabric", "fabric": 9 }),
            ),
            (
                Command::AddMeasuredFabric {
                    name: "Linen".into(),
                    measurements: FabricMeasurements {
                        date: "2026-12-16".into(),
                        fabric_type: "medium-woven".into(),
                        square: 1.85,
                        overhang_warp: 50.0,
                        overhang_weft: 44.0,
                        stretch_warp: HangingTest {
                            mass: 500.0,
                            length: 102.5,
                        },
                        stretch_weft: HangingTest {
                            mass: 500.0,
                            length: 104.0,
                        },
                        bias: HangingTest {
                            mass: 25.0,
                            length: 102.0,
                        },
                    },
                    thickness: 0.3,
                    friction: 0.35,
                    pieces: vec![PieceId(1)],
                },
                json!({ "type": "addMeasuredFabric", "name": "Linen", "measurements": { "date": "2026-12-16", "fabricType": "medium-woven", "square": 1.85, "overhangWarp": 50.0, "overhangWeft": 44.0, "stretchWarp": { "mass": 500.0, "length": 102.5 }, "stretchWeft": { "mass": 500.0, "length": 104.0 }, "bias": { "mass": 25.0, "length": 102.0 } }, "thickness": 0.3, "friction": 0.35, "pieces": [1] }),
            ),
            // Darts and pleats (ticket 47).
            (
                Command::AddDart {
                    segment: PointId(4),
                    position: 100.0,
                    width: 20.0,
                    length: 80.0,
                    angle: 0.0,
                },
                json!({ "type": "addDart", "segment": 4, "position": 100.0, "width": 20.0, "length": 80.0, "angle": 0.0 }),
            ),
            (
                Command::SetDart {
                    dart: DartId(9),
                    position: 120.0,
                    width: 24.0,
                    length: 90.0,
                    angle: -10.0,
                },
                json!({ "type": "setDart", "dart": 9, "position": 120.0, "width": 24.0, "length": 90.0, "angle": -10.0 }),
            ),
            (
                Command::AddPleat {
                    segment: PointId(4),
                    position: 100.0,
                    kind: PleatKind::Knife,
                    depth: 20.0,
                    length: 120.0,
                    reverse: false,
                },
                json!({ "type": "addPleat", "segment": 4, "position": 100.0, "kind": "knife", "depth": 20.0, "length": 120.0, "reverse": false }),
            ),
            (
                Command::SetPleat {
                    pleat: PleatId(10),
                    position: 90.0,
                    kind: PleatKind::Box,
                    depth: 15.0,
                    length: 100.0,
                    reverse: true,
                },
                json!({ "type": "setPleat", "pleat": 10, "position": 90.0, "kind": "box", "depth": 15.0, "length": 100.0, "reverse": true }),
            ),
            (
                Command::DeleteDartsAndPleats {
                    darts: vec![DartId(9)],
                    pleats: vec![PleatId(10)],
                },
                json!({ "type": "deleteDartsAndPleats", "darts": [9], "pleats": [10] }),
            ),
        ];
        for (command, wire) in cases {
            assert_eq!(serde_json::to_value(&command).unwrap(), wire);
            assert_eq!(serde_json::from_value::<Command>(wire).unwrap(), command);
        }
        assert!(serde_json::from_value::<Command>(json!({ "type": "makeCoffee" })).is_err());
        assert!(serde_json::from_value::<Command>(json!({ "type": "addPiece" })).is_err());
        // The point of placePieces, and all but the point of a placement, can be left out.
        assert_eq!(
            serde_json::from_value::<Command>(json!({ "type": "placePieces", "pieces": [2] }))
                .unwrap(),
            Command::PlacePieces {
                pieces: vec![PieceId(2)],
                point: None
            }
        );
        assert_eq!(
            serde_json::from_value::<Command>(
                json!({ "type": "setPlacement", "piece": 2, "placement": { "point": "hips-back" } })
            )
            .unwrap(),
            Command::SetPlacement {
                piece: PieceId(2),
                placement: Placement::at("hips-back")
            }
        );
        // The placement of setGrainline can be left out.
        assert_eq!(
            serde_json::from_value::<Command>(
                json!({ "type": "setGrainline", "piece": 1, "angle": 0.0 })
            )
            .unwrap(),
            Command::SetGrainline {
                piece: PieceId(1),
                angle: 0.0,
                placement: None
            }
        );
    }

    #[test]
    fn snapshot_wire_format() {
        let mut engine = Engine::new();
        assert_eq!(
            serde_json::to_value(engine.snapshot()).unwrap(),
            json!({ "revision": 0, "project": null, "undo": null, "redo": null })
        );
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        assert_eq!(
            serde_json::to_value(engine.snapshot()).unwrap(),
            json!({ "revision": 1, "project": { "name": "Untitled", "pieceCount": 0, "pieces": [], "seams": [], "fabrics": [], "mannequin": { "kind": "female", "height": 175.0, "bust": 88.0, "waist": 70.0, "hip": 96.0, "neck": 39.4, "shoulder": 35.6, "backLength": 44.5, "armLength": 59.1, "underBust": 75.9, "upperArm": 26.1, "thigh": 50.8, "crotchHeight": 70.6 }, "clothCollision": false, "designs": [], "outfit": [], "bodies": [], "images": [], "imageBytes": 0, "prints": [], "logos": [], "colorways": [], "trims": [] }, "undo": null, "redo": null })
        );
        engine
            .apply(add(vec![p(0.0, 0.0), p(30.0, 0.0), p(0.0, 40.0)]))
            .unwrap();
        assert_eq!(
            serde_json::to_value(engine.snapshot()).unwrap(),
            json!({
                "revision": 2,
                "project": {
                    "name": "Untitled",
                    "pieceCount": 1,
                    "pieces": [{
                        "id": 1, "name": "Piece 1", "pointCount": 3,
                        "width": 30.0, "height": 40.0, "area": 600.0, "perimeter": 120.0,
                        "points": [
                            { "id": 2, "x": 0.0, "y": 0.0 },
                            { "id": 3, "x": 30.0, "y": 0.0 },
                            { "id": 4, "x": 0.0, "y": 40.0 }
                        ],
                        "segments": [
                            { "start": 2, "end": 3, "kind": "line", "ctrl1": null, "ctrl2": null, "length": 30.0 },
                            { "start": 3, "end": 4, "kind": "line", "ctrl1": null, "ctrl2": null, "length": 50.0 },
                            { "start": 4, "end": 2, "kind": "line", "ctrl1": null, "ctrl2": null, "length": 40.0 }
                        ],
                        "internalLines": [],
                        "notches": [],
                        "grainline": { "angle": 0.0, "center": { "x": 15.0, "y": 20.0 }, "length": 24.0, "automatic": true },
                        "meshEdgeLength": 20.0,
                        "meshEdgeLimit": 34.0,
                        "placement": null,
                        "fold": null,
                        "allowance": { "width": 10.0, "segments": [], "error": null },
                        "fabric": null,
                        "darts": [],
                        "pleats": [],
                        "layer": 0,
                        "print": null
                    }],
                    "seams": [],
                    "fabrics": [],
                    "mannequin": { "kind": "female", "height": 175.0, "bust": 88.0, "waist": 70.0, "hip": 96.0, "neck": 39.4, "shoulder": 35.6, "backLength": 44.5, "armLength": 59.1, "underBust": 75.9, "upperArm": 26.1, "thigh": 50.8, "crotchHeight": 70.6 },
                    "clothCollision": false,
                    "designs": [],
                    "outfit": [],
                    "bodies": [],
                    "images": [],
                    "imageBytes": 0,
                    "prints": [],
                    "logos": [],
                    "colorways": [],
                    "trims": []
                },
                "undo": "undo.addPiece",
                "redo": null
            })
        );
        // A curve has its handles in mm.
        engine
            .apply(Command::ConvertSegment {
                segment: PointId(2),
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        let wire = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(
            wire["project"]["pieces"][0]["segments"][0],
            json!({ "start": 2, "end": 3, "kind": "cubic", "ctrl1": { "x": 10.0, "y": 0.0 }, "ctrl2": { "x": 20.0, "y": 0.0 }, "length": 30.0 })
        );
        // Internal lines and notches (ticket 08).
        engine
            .apply(Command::AddInternalLine {
                piece: PieceId(1),
                points: vec![p(5.0, 5.0), p(5.0, 25.0)],
            })
            .unwrap();
        engine
            .apply(Command::AddNotch {
                segment: PointId(4),
                fraction: 0.25,
            })
            .unwrap();
        let wire = serde_json::to_value(engine.snapshot()).unwrap();
        let piece = &wire["project"]["pieces"][0];
        assert_eq!(
            piece["internalLines"],
            json!([{
                "id": 5,
                "points": [{ "id": 6, "x": 5.0, "y": 5.0 }, { "id": 7, "x": 5.0, "y": 25.0 }],
                "segments": [{ "start": 6, "end": 7, "kind": "line", "ctrl1": null, "ctrl2": null, "length": 20.0 }],
                "length": 20.0,
                "foldAngle": 0.0
            }])
        );
        assert_eq!(
            piece["notches"],
            json!([{ "id": 8, "segment": 4, "fraction": 0.25, "distance": 10.0, "x": 0.0, "y": 30.0 }])
        );
        // A seam allowance of its own on one segment (ticket 07).
        engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![PointId(3)],
                width: Some(15.0),
            })
            .unwrap();
        let wire = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(
            wire["project"]["pieces"][0]["allowance"],
            json!({ "width": 10.0, "segments": [{ "segment": 3, "width": 15.0 }], "error": null })
        );
        // A placement on the avatar (ticket 14).
        engine
            .apply(Command::PlacePieces {
                pieces: vec![PieceId(1)],
                point: Some("torso-back".into()),
            })
            .unwrap();
        let wire = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(
            wire["project"]["pieces"][0]["placement"],
            json!({ "point": "torso-back", "offset": 30.0, "shift": { "x": 0.0, "y": 0.0 }, "rotation": 0.0, "flip": false })
        );
    }

    #[test]
    fn command_errors_have_a_message_for_the_user() {
        // A key of the app's catalogs and its values (ticket 39); `to_string` is for logs.
        assert_eq!(
            serde_json::to_value(CommandError::PieceNotFound(PieceId(4)).message()).unwrap(),
            json!({ "key": "error.pieceNotFound", "values": { "piece": 4.0 } })
        );
        assert_eq!(
            CommandError::PieceNotFound(PieceId(4)).to_string(),
            "error.pieceNotFound { piece: 4 }"
        );
        assert_eq!(CommandError::TooFewPoints.to_string(), "error.tooFewPoints");
        // Every error has a listed key.
        let measurement = measure::MeasurementError {
            field: MeasurementField::Square,
            problem: measure::Problem::Missing,
        };
        let errors = [
            CommandError::NoProject,
            CommandError::TooFewPoints,
            CommandError::PointNotValid,
            CommandError::ZeroLengthSegment,
            CommandError::NoArea,
            CommandError::PieceNotFound(PieceId(1)),
            CommandError::EmptyName,
            CommandError::NameTooLong,
            CommandError::PointNotFound(PointId(1)),
            CommandError::SegmentNotFound(PointId(1)),
            CommandError::NotACurve,
            CommandError::PositionNotValid,
            CommandError::LengthNotValid,
            CommandError::TooFewPointsLeft,
            CommandError::SeamNotFound(SeamId(1)),
            CommandError::SpanNotValid,
            CommandError::SidesOverlap,
            CommandError::AlreadySewn(1),
            CommandError::NoMirroredHalf,
            CommandError::InternalLineNotFound(InternalLineId(1)),
            CommandError::TooFewLinePoints,
            CommandError::OutsidePiece,
            CommandError::NotchNotFound(NotchId(1)),
            CommandError::AngleNotValid,
            CommandError::GrainlineNotValid,
            CommandError::MeshEdgeLengthNotValid,
            CommandError::PlacementPointNotFound("elbow".into()),
            CommandError::PlacementOffsetNotValid,
            CommandError::PlacementNotValid,
            CommandError::FoldNotValid,
            CommandError::NotchOnFold,
            CommandError::SeamOnFold,
            CommandError::AcrossFold,
            CommandError::AllowanceNotValid,
            CommandError::AllowanceOnFold,
            CommandError::FabricNotFound(FabricId(1)),
            CommandError::PresetNotFound("tweed".into()),
            CommandError::ColorNotValid,
            CommandError::QuiltNotValid,
            CommandError::FabricValueNotValid(fabric::FabricValue::Shear),
            CommandError::MeasurementNotValid(measurement),
            CommandError::MannequinNotValid(toile_avatar::OutOfRange {
                kind: toile_avatar::BodyKind::Female,
                measurement: toile_avatar::Measurement::Hip,
                range: [82.0, 128.0],
            }),
            CommandError::DartNotFound(DartId(1)),
            CommandError::PleatNotFound(PleatId(1)),
            CommandError::NotStraight,
            CommandError::NotOnSegment,
            CommandError::DartOutside,
            CommandError::OnFoldSegment,
            CommandError::OnDartOrPleat,
            CommandError::DartValueNotValid(DartValue::Angle),
            CommandError::SeamOnDart,
            CommandError::LayerNotValid,
            CommandError::InterfacingWidthNotValid,
            CommandError::LiningNotOffered,
            CommandError::LiningNotValid,
            CommandError::DesignNotFound(DesignId(1)),
            CommandError::Outfit,
            CommandError::BodyNotFound("Lan".into()),
            CommandError::TemplateNotFound("coat".into()),
            CommandError::SizeNotFound("vn-women XXL".into()),
            CommandError::DesignDetached,
            CommandError::DesignOptionNotValid("collar".into()),
            CommandError::DesignDetailNotValid("neckline-v".into()),
            CommandError::TemplateFailed("values.ease: …".into()),
            CommandError::ImageNotValid(ImageError::NotValid),
            CommandError::ImageNotValid(ImageError::TooLarge(1)),
            CommandError::ImageNotValid(ImageError::TooManyPixels(1, 1)),
            CommandError::ImageNotValid(ImageError::ProjectFull(1)),
            CommandError::ImageNotFound(ImageId(1)),
            CommandError::PrintNotFound(PrintId(1)),
            CommandError::LogoNotFound(LogoId(1)),
            CommandError::ColorwayNotFound(ColorwayId(1)),
            CommandError::PrintValueNotValid(PrintValue::Repeat),
            CommandError::TrimNotFound(TrimId(1)),
            CommandError::DesignTrimNotValid("pockets".into()),
            CommandError::TrimValueNotValid(TrimValue::Size),
            CommandError::CutNotAcross,
            CommandError::CutLeavesPiece,
            CommandError::CutCrossesItself,
            CommandError::CutDartOrPleat,
            CommandError::CutSewnDart,
            CommandError::CutFoldLine,
            CommandError::CutFold,
            CommandError::JoinSamePiece,
            CommandError::JoinFold,
            CommandError::JoinDoesNotFit(4.0),
            CommandError::JoinOverlap,
            CommandError::JoinDart,
            CommandError::PatternOverlaps,
            CommandError::LineInTheWay,
            CommandError::SewnLine,
            CommandError::DartPlace,
            CommandError::DartShare,
            CommandError::SlashLines,
            CommandError::SlashNumbers,
            CommandError::SlashFold,
            CommandError::PrincessNoDart,
            CommandError::PrincessDarts,
            CommandError::PrincessPlace,
            CommandError::Trace("error.traceChoose"),
            CommandError::Trace("error.traceNumbers"),
            CommandError::Trace("error.traceTight"),
            CommandError::Trace("error.traceNotSewn"),
            CommandError::Trace("error.traceOverlaps"),
            CommandError::Trace("error.traceEmpty"),
            CommandError::Trace("error.traceCrosses"),
            CommandError::Trace("error.traceAcrossFold"),
            CommandError::Trace("error.traceTwoShapes"),
            CommandError::Trace("error.traceNothingToSew"),
            CommandError::Trace("error.traceNotFollowing"),
            CommandError::Trace("error.traceRing"),
            CommandError::Trace("error.traceTooWide"),
            CommandError::Trace("error.roundCorner"),
            CommandError::Trace("error.roundTooLarge"),
            CommandError::TraceDoesNotLie(7.0),
            CommandError::TraceLineShort { line: 1, gap: 12.0 },
            CommandError::Grade("error.gradeTemplate"),
            CommandError::Grade("error.gradeNoSizes"),
            CommandError::Grade("error.gradeSizes"),
            CommandError::Grade("error.gradeName"),
            CommandError::Grade("error.gradeLoose"),
            CommandError::ElasticNotValid,
            CommandError::ElasticOnFold,
            CommandError::FabricValueNotValid(fabric::FabricValue::StretchLimit),
        ];
        // Each error key once, and the measurement error with its own keys.
        assert_eq!(errors.len(), error::KEYS.len() + 1);
        let keys = message::keys();
        for error in errors {
            let message = error.message();
            assert!(keys.contains(&message.key), "{error:?}");
            for value in message.values.values() {
                if let message::Value::Key { key } = value {
                    assert!(keys.contains(key), "{error:?}: {key}");
                }
            }
        }
    }
}
