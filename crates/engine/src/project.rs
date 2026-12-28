use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::{IdSource, PieceId};
use crate::piece::{Piece, clean_name};
use crate::snapshot::{PieceSnapshot, PointSnapshot, ProjectSnapshot, SegmentSnapshot};

/// One garment project: its pieces, seams and fabrics, and its mannequin's measurements.
///
/// `Clone` is cheap: the pieces are shared until a command changes one (`Arc::make_mut`). The
/// undo history keeps such copies.
///
/// The project file (`document.rs`) saves every field with serde: UI state never goes in here.
/// A new field needs `#[serde(default)]` so older files load, and data made from other fields (a
/// cache) needs `#[serde(skip)]`. See the rules in `document.rs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Project {
    pub(crate) name: String,
    /// In the order they were added. The canvas draws them in this order (the last on top).
    pub(crate) pieces: Vec<Arc<Piece>>,
    /// In the order they were made (ticket 10, `seam.rs`).
    #[serde(default)]
    pub(crate) seams: Vec<crate::seam::Seam>,
    /// In the order they were added (ticket 18, `fabric.rs`). A piece refers to one by its ID.
    #[serde(default)]
    pub(crate) fabrics: Vec<crate::fabric::Fabric>,
    /// The mannequin's measurements (ticket 44, `mannequin.rs`). An older file has the default.
    #[serde(default)]
    pub(crate) mannequin: toile_avatar::Measurements,
    /// Whether the cloth collides with itself and its other pieces (ticket 46, `layer.rs`). Off by
    /// default; written only when on.
    #[serde(default, skip_serializing_if = "crate::layer::is_off")]
    pub(crate) cloth_collision: bool,
    /// The designs (v2 ticket 01, `design.rs`), in the order they were made. A version 14 file
    /// has them; an older file opens as one detached design with all its pieces.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) designs: Vec<crate::design::Design>,
    /// The bodies the project keeps (v2 ticket 02, `body.rs`), in the order saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) bodies: Vec<crate::body::SavedBody>,
    /// The uploaded images (v2 ticket 11, `image.rs`), in the order they were added.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) images: Vec<crate::image::Image>,
    /// The prints and the logos (v2 ticket 11, `print.rs`), in the order they were added.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) prints: Vec<crate::print::Print>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) logos: Vec<crate::print::Logo>,
    /// The colorways and the active one of a project without designs (v2 ticket 11,
    /// `colorway.rs`; v2 ticket 12: each design has its own).
    #[serde(flatten)]
    pub(crate) looks: crate::colorway::Colorways,
    /// The size table of a project without designs (v2 ticket 33, `grade.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) grading: Option<crate::grade::Grading>,
    /// The trims (v2 ticket 17, `trim.rs`), in the order they were made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) trims: Vec<crate::trim::Trim>,
    /// The designs worn together (v2 ticket 34, `outfit.rs`), from inside to outside; written
    /// only when set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) outfit: Vec<crate::id::DesignId>,
    /// The design on screen (v2 ticket 12, `collection.rs`): view state, which the file keeps
    /// outside `project`.
    #[serde(skip)]
    pub(crate) shown: Option<crate::id::DesignId>,
    /// The seams that the last command, a join, could not keep (v2 ticket 28).
    #[serde(skip)]
    pub(crate) lost_seams: usize,
    /// The largest distance that smoothing moved the outline in the last command, mm (not
    /// saved).
    #[serde(skip)]
    pub(crate) smoothed: f64,
    /// The pieces whose flip the user has set by hand since the project was opened (laid.rs):
    /// they keep it. Not saved.
    #[serde(skip)]
    pub(crate) hand_flipped: std::collections::BTreeSet<PieceId>,
    /// The pieces that laid.rs flipped since the project was opened. Not saved.
    #[serde(skip)]
    pub(crate) auto_flipped: std::collections::BTreeSet<PieceId>,
}

impl Project {
    /// An empty project named `name` (checked with `clean_name`).
    pub(crate) fn new(name: String) -> Self {
        Self {
            name,
            pieces: Vec::new(),
            seams: Vec::new(),
            fabrics: Vec::new(),
            mannequin: toile_avatar::Measurements::DEFAULT,
            cloth_collision: false,
            designs: Vec::new(),
            bodies: Vec::new(),
            images: Vec::new(),
            prints: Vec::new(),
            logos: Vec::new(),
            looks: Default::default(),
            grading: None,
            trims: Vec::new(),
            outfit: Vec::new(),
            shown: None,
            lost_seams: 0,
            smoothed: 0.0,
            hand_flipped: Default::default(),
            auto_flipped: Default::default(),
        }
    }

    pub(crate) fn piece(&self, id: PieceId) -> Option<&Piece> {
        self.pieces.iter().map(Arc::as_ref).find(|p| p.id() == id)
    }

    pub(crate) fn index_of(&self, id: PieceId) -> Result<usize, CommandError> {
        self.pieces
            .iter()
            .position(|p| p.id() == id)
            .ok_or(CommandError::PieceNotFound(id))
    }

    /// Applies one change to the project. Returns the label of the undo step, or `None` if the
    /// command changed nothing. On an error the project can be partly changed: the engine puts
    /// back its copy.
    pub(crate) fn apply(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        let is_design_command = matches!(
            command,
            Command::AddDesign { .. }
                | Command::SetDesignSize { .. }
                | Command::SetDesignOption { .. }
                | Command::SetDesignDetail { .. }
                | Command::SetDesignLining { .. }
                | Command::SetDetailOption { .. }
                | Command::SetDesignTrim { .. }
                | Command::DuplicateDesign { .. }
                | Command::RenameDesign { .. }
                | Command::MoveDesign { .. }
                | Command::DeleteDesign { .. }
                | Command::SetOutfit { .. }
        );
        // The pieces and seams before the command (cheap: shared pieces), to see whether it
        // edits a design's pieces (`design.rs`).
        let graded = self.pieces.iter().any(|p| p.size_count() > 0);
        let watched = (!is_design_command && self.has_live_designs())
            .then(|| (self.pieces.clone(), self.seams.clone()));
        // A facing laid over the piece it is sewn to is flipped in the same step (laid.rs).
        let laid = self.before_laying(&command);
        let layered = matches!(command, Command::SetPieceLayer { .. });
        let label = match command {
            Command::RenameProject { name } => self.rename(&name),
            Command::AddPiece { points, name } => self.add_piece(&points, &name, ids).map(Some),
            Command::RenamePiece { piece, name } => self.rename_piece(piece, &name),
            Command::DeletePieces { pieces } => self.delete_pieces(&pieces),
            Command::SetMeshEdgeLength { pieces, length } => {
                self.set_mesh_edge_length(&pieces, length)
            }
            // Placement on the avatar (ticket 14): placement.rs.
            placement @ (Command::PlacePieces { .. }
            | Command::SetPlacement { .. }
            | Command::UnplacePieces { .. }) => self.apply_placement(placement),
            // The mannequin's measurements (ticket 44): mannequin.rs.
            mannequin @ Command::SetMannequin { .. } => self.apply_mannequin(mannequin),
            // Saved bodies (v2 ticket 02): body.rs.
            body @ (Command::SaveBody { .. } | Command::DeleteBody { .. }) => self.apply_body(body),
            // The layer of a piece and the cloth collision (ticket 46): layer.rs.
            Command::SetPieceLayer { pieces, layer } => self.apply_layer(&pieces, layer),
            Command::SetClothCollision { on } => Ok(self.apply_cloth_collision(on)),
            // Interfacing (v2 ticket 27): interfacing.rs.
            Command::SetInterfacing { pieces, weight } => self.apply_interfacing(&pieces, weight),
            Command::SetEdgeInterfacing {
                segment,
                width,
                weight,
            } => self.apply_edge_interfacing(segment, width, weight),
            // Designs (v2 ticket 01): design.rs.
            design @ (Command::AddDesign { .. }
            | Command::SetDesignSize { .. }
            | Command::SetDesignOption { .. }
            | Command::SetDesignDetail { .. }
            | Command::SetDesignLining { .. }
            | Command::SetDetailOption { .. }
            | Command::SetDesignTrim { .. }) => self.apply_design(design, ids),
            // The collection (v2 ticket 12): collection.rs.
            collection @ (Command::DuplicateDesign { .. }
            | Command::RenameDesign { .. }
            | Command::MoveDesign { .. }
            | Command::DeleteDesign { .. }) => self.apply_collection(collection, ids),
            Command::SetOutfit { designs } => self.apply_outfit(designs),
            // Trims (v2 ticket 17): trim.rs.
            trim @ (Command::AddTrim { .. }
            | Command::SetTrim { .. }
            | Command::DeleteTrims { .. }) => self.apply_trim(trim, ids),
            // Elastic (v2 ticket 37): elastic.rs.
            elastic @ Command::SetElastic { .. } => self.apply_elastic(elastic),
            // Seam allowance (ticket 07): allowance.rs.
            allowance @ (Command::SetAllowance { .. } | Command::SetSegmentAllowance { .. }) => {
                self.apply_allowance(allowance)
            }
            // Fabrics (ticket 18): fabric.rs.
            fabric @ (Command::AddFabric { .. }
            | Command::SetPieceFabric { .. }
            | Command::EditFabric { .. }
            | Command::DeleteFabric { .. }
            | Command::SetFabricQuilt { .. }
            | Command::AddMeasuredFabric { .. }) => self.apply_fabric(fabric, ids),
            // Images, prints and logos (v2 ticket 11): print.rs.
            decoration @ (Command::AddImage { .. }
            | Command::DeleteImage { .. }
            | Command::AddPrint { .. }
            | Command::EditPrint { .. }
            | Command::SetPiecePrint { .. }
            | Command::DeletePrint { .. }
            | Command::AddLogo { .. }
            | Command::SetLogo { .. }
            | Command::DeleteLogos { .. }) => self.apply_decoration(decoration, ids),
            // Colorways (v2 ticket 11): colorway.rs.
            colorway @ (Command::AddColorway { .. }
            | Command::RenameColorway { .. }
            | Command::SetColorway { .. }
            | Command::DeleteColorway { .. }) => self.apply_colorway(colorway, ids),
            // Sizes (v2 ticket 33): grade.rs.
            grade @ (Command::SetSizes { .. }
            | Command::SetSteps { .. }
            | Command::MoveSizePoints { .. }
            | Command::CopySteps { .. }
            | Command::CopyPieceSteps { .. }
            | Command::ShowSize { .. }
            | Command::GradeByHand) => self.apply_grade(grade),
            Command::NewProject { .. }
            | Command::ShowDesign { .. }
            | Command::Undo
            | Command::Redo
            | Command::BeginGesture
            | Command::CommitGesture
            | Command::CancelGesture => {
                unreachable!("the engine applies {command:?} itself")
            }
            // Cut, join, duplicate, rotate and mirror (v2 ticket 28): reshape.rs.
            reshape @ (Command::CutPiece { .. }
            | Command::CutAlongLine { .. }
            | Command::MoveDart { .. }
            | Command::SlashSpread { .. }
            | Command::PrincessSeam { .. }
            | Command::JoinSeam { .. }
            | Command::DuplicatePieces { .. }
            | Command::RotatePieces { .. }
            | Command::TracePiece { .. }
            | Command::RoundCorner { .. }
            | Command::MirrorPieces { .. }) => self.apply_reshape(reshape, ids),
            // The fold line (ticket 09): fold.rs.
            Command::SetFold { .. } | Command::ClearFold { .. } | Command::Unfold { .. } => {
                self.apply_fold(command, ids)
            }
            // Seams (ticket 10): seam.rs.
            Command::AddSeam { .. }
            | Command::FlipSeam { .. }
            | Command::SetSeamFold { .. }
            | Command::DeleteSeams { .. } => self.apply_seam(command, ids),
            // Darts and pleats (ticket 47): darts.rs.
            darts @ (Command::AddDart { .. }
            | Command::SetDart { .. }
            | Command::AddPleat { .. }
            | Command::SetPleat { .. }
            | Command::DeleteDartsAndPleats { .. }) => self.apply_darts(darts, ids),
            // Internal lines, notches and the grainline (ticket 08): marks.rs.
            marks @ (Command::AddInternalLine { .. }
            | Command::DeleteInternalLines { .. }
            | Command::SetFoldAngle { .. }
            | Command::AddNotch { .. }
            | Command::MoveNotch { .. }
            | Command::DeleteNotches { .. }
            | Command::SetGrainAngle { .. }
            | Command::SetGrainline { .. }) => self.apply_marks(marks, ids),
            // Point and curve edits: edit.rs.
            edit => self.apply_edit(edit, ids),
        }?;
        // A seam whose piece or end point is gone goes in the same step (seam.rs); so do the logos
        // of a deleted piece, and the colorways follow the pieces (print.rs, colorway.rs).
        if label.is_some() {
            self.remove_broken_seams();
            if let Some(laid) = &laid {
                self.flip_laid(laid, layered);
            }
            self.follow_design_edits(
                watched
                    .as_ref()
                    .map(|(pieces, seams)| (pieces.as_slice(), seams.as_slice())),
            );
            self.tidy_decorations();
            self.tidy_trims();
            self.tidy_outfit();
            // The steps of points that are gone (v2 ticket 33).
            for piece in &mut self.pieces {
                if graded && piece.has_stale_steps() {
                    Arc::make_mut(piece).prune_steps();
                }
            }
        }
        Ok(label)
    }

    fn rename(&mut self, name: &str) -> Result<Option<&'static str>, CommandError> {
        let name = clean_name(name)?;
        if self.name == name {
            return Ok(None);
        }
        self.name = name;
        Ok(Some("undo.renameProject"))
    }

    fn add_piece(
        &mut self,
        points: &[Point],
        name: &str,
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let name = self.next_piece_name(&clean_name(name)?);
        let piece = Piece::polygon(ids.piece(), name, points, ids)?;
        let id = piece.id();
        self.pieces.push(Arc::new(piece));
        // With other designs, a piece drawn on a design that follows no template is its piece.
        if self.designs.len() > 1
            && let Some(shown) = self.shown_index()
            && !self.designs[shown].is_live()
        {
            let design = &mut self.designs[shown];
            design.pieces.push(crate::design::DesignPiece {
                piece: id,
                key: None,
            });
        }
        Ok("undo.addPiece")
    }

    /// "{name} n" with the smallest n that no piece has as its name ("Piece 1").
    fn next_piece_name(&self, name: &str) -> String {
        (1..)
            .map(|n| format!("{name} {n}"))
            .find(|candidate| self.pieces.iter().all(|p| p.name() != candidate))
            .expect("a free name")
    }

    fn rename_piece(
        &mut self,
        id: PieceId,
        name: &str,
    ) -> Result<Option<&'static str>, CommandError> {
        let index = self.index_of(id)?;
        let name = clean_name(name)?;
        if self.pieces[index].name() == name {
            return Ok(None);
        }
        // What was traced from it says so by its name (v2 ticket 30): that follows.
        let old = self.pieces[index].name().to_owned();
        let shared = self.pieces.iter().filter(|p| p.name() == old).count() > 1;
        for piece in &mut self.pieces {
            if !shared && piece.traced_from().contains(&old) {
                let names = (piece.traced_from().iter())
                    .map(|n| if *n == old { name.clone() } else { n.clone() })
                    .collect();
                Arc::make_mut(piece).set_traced_from(names);
            }
        }
        Arc::make_mut(&mut self.pieces[index]).set_name(name);
        Ok(Some("undo.renamePiece"))
    }

    fn delete_pieces(&mut self, ids: &[PieceId]) -> Result<Option<&'static str>, CommandError> {
        for &id in ids {
            self.index_of(id)?;
        }
        let before = self.pieces.len();
        self.pieces.retain(|p| !ids.contains(&p.id()));
        Ok(match before - self.pieces.len() {
            0 => None,
            1 => Some("undo.deletePiece"),
            _ => Some("undo.deletePieces"),
        })
    }

    /// What the frontend shows: the pieces, seams, trims and logos of the design on screen
    /// (`collection.rs`), and every design.
    /// `gaps`: the size gaps to give, or none: find them.
    pub(crate) fn snapshot(&self, gaps: Option<&[crate::SizeGap]>) -> ProjectSnapshot {
        let pieces: Vec<PieceSnapshot> = self
            .pieces
            .iter()
            .filter(|piece| self.is_shown(piece.id()))
            .map(|piece| piece_snapshot(piece, &self.fabrics))
            .collect();
        let mut seams = self.seam_snapshots();
        seams.retain(|s| self.is_shown(s.a.piece) && self.is_shown(s.b.piece));
        let mut logos = self.logo_snapshots();
        logos.retain(|l| self.is_shown(l.piece));
        let mut trims = self.trim_snapshots();
        trims.retain(|t| t.pieces.iter().any(|&p| self.is_shown(p)));
        ProjectSnapshot {
            name: self.name.clone(),
            piece_count: pieces.len(),
            pieces,
            seams,
            fabrics: self.fabric_snapshots(),
            mannequin: self.body(),
            cloth_collision: self.cloth_collision,
            designs: self.design_snapshots(),
            outfit: self.outfit.clone(),
            bodies: self.bodies.clone(),
            images: self.image_snapshots(),
            image_bytes: self.image_bytes(),
            prints: self.print_snapshots(),
            logos,
            colorways: self.shown_colorways().snapshots(),
            trims,
            grading: self.grading_snapshot(gaps),
        }
    }
}

fn piece_snapshot(piece: &Arc<Piece>, fabrics: &[crate::fabric::Fabric]) -> PieceSnapshot {
    // The sizes of the whole piece: a folded piece with its mirrored half (ticket 09).
    let path = piece.full_path();
    let bounds = path.bounds();
    PieceSnapshot {
        id: piece.id(),
        name: piece.name().to_owned(),
        point_count: piece.outline().len(),
        width: bounds.width(),
        height: bounds.height(),
        area: path.signed_area().abs(),
        perimeter: path.length(),
        points: piece_points(piece),
        segments: piece_segments(piece),
        internal_lines: crate::marks::line_snapshots(piece),
        notches: crate::marks::notch_snapshots(piece),
        grainline: crate::marks::grainline_snapshot(piece),
        mesh_edge_length: piece.mesh_edge_length(),
        mesh_edge_limit: crate::fabric::piece_fabric(fabrics, piece.fabric())
            .0
            .mesh_edge_limit(),
        placement: piece.placement().cloned(),
        fold: piece.fold(),
        allowance: crate::allowance::allowance_snapshot(piece),
        elastics: crate::elastic::elastic_snapshots(piece),
        fabric: piece.fabric(),
        layer: piece.layer(),
        interfacing: piece.interfacing(),
        interfaced_edges: piece.interfaced_edges().copied().collect(),
        interfacing_not_draped: !piece.interfacing_draped(),
        lining: piece.is_lining(),
        darts: crate::darts::dart_snapshots(piece),
        pleats: crate::darts::pleat_snapshots(piece),
        print: piece.print(),
        traced_from: piece.traced_from().to_vec(),
    }
}

fn piece_points(piece: &Piece) -> Vec<PointSnapshot> {
    piece
        .outline()
        .iter()
        .filter_map(|s| {
            let at = piece.point(s.start)?;
            Some(PointSnapshot {
                id: s.start,
                x: at.x,
                y: at.y,
            })
        })
        .collect()
}

fn piece_segments(piece: &Piece) -> Vec<SegmentSnapshot> {
    use crate::edit::SegmentKind;
    use crate::geometry::Segment;
    piece
        .segments()
        .map(|(start, from, segment)| {
            let (kind, ctrl1, ctrl2) = match segment {
                Segment::Line { .. } => (SegmentKind::Line, None, None),
                Segment::Cubic { ctrl1, ctrl2, .. } => {
                    (SegmentKind::Cubic, Some(ctrl1), Some(ctrl2))
                }
            };
            SegmentSnapshot {
                start,
                end: piece.segment_end(start).unwrap_or(start),
                kind,
                ctrl1,
                ctrl2,
                length: segment.length(from),
            }
        })
        .collect()
}
