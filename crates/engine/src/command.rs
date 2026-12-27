use serde::{Deserialize, Serialize};

use crate::edit::{HandleEnd, SegmentKind};
use crate::fabric::FabricProperties;
use crate::geometry::Point;
use crate::grade::SizeEntry;
use crate::id::{
    ColorwayId, DartId, DesignId, FabricId, ImageId, InternalLineId, LogoId, NotchId, PieceId,
    PleatId, PointId, PrintId, SeamId, TrimId,
};
use crate::image::ImageBytes;
use crate::measure::FabricMeasurements;
use crate::piece::{GrainPlacement, PleatKind};
use crate::placement::Placement;
use crate::print::ImageUsage;
use crate::seam::EdgeSpan;
use crate::trim::TrimSpec;

/// A request from the frontend to change the engine state.
///
/// Wire format (JSON or a JS object): `{ "type": "<camelCase variant>", ...fields }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Command {
    /// Close the open project, if there is one, and open an empty project named `name` (the
    /// app's default name in the language of the user, ticket 39: "Untitled"). This also clears
    /// the undo history.
    NewProject { name: String },
    /// Give the open project a new name. Spaces at the two ends are removed; the name cannot be
    /// empty. (To open a project file, see `Engine::load`: it is not a command.)
    RenameProject { name: String },
    /// Add a piece with a straight closed outline through `points` (mm), in this order. Do not
    /// repeat the first point at the end. `name` is the default name without a number, in the
    /// language of the user (ticket 39: "Piece", "Chi tiết"): the engine names the piece with
    /// the smallest number that no piece has ("Piece 1", "Piece 2" …).
    AddPiece { points: Vec<Point>, name: String },
    /// Give a piece a new name. Spaces at the two ends are removed; the name cannot be empty.
    RenamePiece { piece: PieceId, name: String },
    /// Delete pieces (one undo step for all of them).
    DeletePieces { pieces: Vec<PieceId> },

    // Point and curve edits (ticket 05). A point ID is unique in the project, so a command names
    // a point without its piece. A segment is named by its start point. See `edit.rs`.
    /// Move points by `delta` (mm). The points can be in different pieces.
    MovePoints { points: Vec<PointId>, delta: Point },
    /// Put one point at `position` (mm).
    SetPointPosition { point: PointId, position: Point },
    /// Make a segment a straight line, or a cubic Bézier curve with its handles at 1/3 and 2/3 of
    /// the chord.
    ConvertSegment { segment: PointId, kind: SegmentKind },
    /// Put one handle (control point) of a curve at `position` (mm).
    MoveHandle {
        segment: PointId,
        handle: HandleEnd,
        position: Point,
    },
    /// Add a point on a segment at the parameter `t` (0 < t < 1). The two new segments follow the
    /// old one exactly (a curve is cut with de Casteljau's construction).
    InsertPoint { segment: PointId, t: f64 },
    /// Delete points. The segments on the two sides of a point become one. Each piece keeps 3 or
    /// more points.
    DeletePoints { points: Vec<PointId> },
    /// Give a segment a new length (mm): the segment is scaled about its start point, so its end
    /// point moves along the chord and a curve keeps its shape.
    SetSegmentLength { segment: PointId, length: f64 },

    // Seams (ticket 10). See `seam.rs`.
    /// Sew two edges: a new seam with the next free tag ("S1", "S2" …). The engine chooses the
    /// direction of side B (see `Seam::reversed`); `FlipSeam` changes it. A side can be on the
    /// mirrored half of a folded piece (`EdgeSpan::mirrored`, ticket 36).
    AddSeam { a: EdgeSpan, b: EdgeSpan },
    /// Change the direction of side B of a seam: the other end of B goes to the start of A.
    FlipSeam { seam: SeamId },
    /// v2 ticket 25: the fold angle of a seam, degrees from -180 to 180 (positive: toward the
    /// right side; -180 turns a facing to the inside). One undo step.
    SetSeamFold { seam: SeamId, angle: f64 },
    /// Delete seams (one undo step for all of them).
    DeleteSeams { seams: Vec<SeamId> },

    // Internal lines, notches and the grainline (ticket 08). See `marks.rs`. The points and
    // segments of an internal line take the point and curve edits above.
    /// Add an internal line to a piece through `points` (mm), in this order: 2 or more points,
    /// inside the outline or on it. Its segments are straight lines.
    AddInternalLine { piece: PieceId, points: Vec<Point> },
    /// Delete internal lines and their points (one undo step for all of them).
    DeleteInternalLines { lines: Vec<InternalLineId> },
    /// v2 ticket 23: the fold angle of internal lines, degrees from -180 to 180 (positive: toward
    /// the right side of the cloth; 0: flat). One undo step for all of them.
    SetFoldAngle {
        lines: Vec<InternalLineId>,
        angle: f64,
    },
    /// Add a notch on an outline segment at `fraction` (0 to 1) of its arc length.
    AddNotch { segment: PointId, fraction: f64 },
    /// Put a notch at `fraction` of the arc length of an outline segment of its piece.
    MoveNotch {
        notch: NotchId,
        segment: PointId,
        fraction: f64,
    },
    /// Delete notches (one undo step for all of them).
    DeleteNotches { notches: Vec<NotchId> },
    /// Set the angle of a piece's grainline in degrees: 0 is along the pattern's y axis, a
    /// positive angle turns clockwise on the screen (see `piece/grain.rs`). Keeps where it is drawn.
    SetGrainAngle { piece: PieceId, angle: f64 },
    /// Set a piece's grainline: its angle and where the canvas draws it (`None`: at the center
    /// of the piece). The Grainline tool sends it.
    SetGrainline {
        piece: PieceId,
        angle: f64,
        placement: Option<GrainPlacement>,
    },

    // The fold line of a symmetric piece (ticket 09). See `fold.rs`.
    /// Make a straight outline segment the fold line of its piece: the piece is its outline and
    /// the mirror image of it across the segment's line. A piece has one fold line: this replaces
    /// the one before.
    SetFold { segment: PointId },
    /// The piece has no fold line again: only the drawn half stays.
    ClearFold { piece: PieceId },
    /// Make a folded piece a normal piece with the full outline: the mirrored half gets new
    /// points, and copies of the internal lines and notches with new IDs.
    Unfold { piece: PieceId },

    // Darts and pleats (ticket 47). See `darts.rs`, `piece/darts.rs`, `piece/pleats.rs`.
    /// Add a dart on a straight outline segment: its middle at `position` mm from the segment's
    /// start point, `width` mm between its legs on the edge, its apex `length` mm into the piece,
    /// turned `angle` degrees from square to the edge (positive toward the segment's end).
    AddDart {
        segment: PointId,
        position: f64,
        width: f64,
        length: f64,
        angle: f64,
    },
    /// Give a dart new numbers (as `AddDart`; `position` from the start of its edge). A drag of a
    /// dart along its edge sends it in a gesture.
    SetDart {
        dart: DartId,
        position: f64,
        width: f64,
        length: f64,
        angle: f64,
    },

    /// Add a pleat on a straight outline segment: its middle at `position` mm from the segment's
    /// start point, `depth` mm between its fold lines, the fold lines `length` mm into the piece.
    /// `reverse`: a knife pleat folds toward the segment's start; a box pleat is inverted.
    AddPleat {
        segment: PointId,
        position: f64,
        kind: PleatKind,
        depth: f64,
        length: f64,
        #[serde(default)]
        reverse: bool,
    },
    /// Give a pleat new numbers (as `AddPleat`; `position` from the start of its edge).
    SetPleat {
        pleat: PleatId,
        position: f64,
        kind: PleatKind,
        depth: f64,
        length: f64,
        #[serde(default)]
        reverse: bool,
    },
    /// Delete darts and pleats: each dart closes, each edge is one segment again (one undo step for
    /// all of them).
    DeleteDartsAndPleats {
        #[serde(default)]
        darts: Vec<DartId>,
        #[serde(default)]
        pleats: Vec<PleatId>,
    },

    /// Give pieces a mesh edge length (mm, from 5 to 100): the target edge length of their
    /// triangle mesh (ticket 11, `mesh_edge.rs`). One undo step for all the pieces.
    SetMeshEdgeLength { pieces: Vec<PieceId>, length: f64 },

    // Placement on the avatar (ticket 14). See `placement.rs`.
    /// Put pieces on an arrangement point of the avatar (`point: None`: each on the point that
    /// its name suggests). A placed piece keeps its offset, rotation and flip; its shift is reset.
    PlacePieces {
        pieces: Vec<PieceId>,
        #[serde(default)]
        point: Option<String>,
    },
    /// Give one piece a placement (its point, offset, shift, rotation and flip). A 3D drag sends
    /// it in a gesture.
    SetPlacement {
        piece: PieceId,
        placement: Placement,
    },
    /// Take pieces off the avatar ("Remove from avatar").
    UnplacePieces { pieces: Vec<PieceId> },

    /// Give the project's mannequin these measurements (ticket 44, `mannequin.rs`; cm, each in
    /// its range). The avatar, its placement points and the cloth follow.
    SetMannequin {
        mannequin: toile_avatar::Measurements,
    },
    /// Keep a named body in the project ("Save as my body", v2 ticket 02, `body.rs`); a body of
    /// the same name is replaced. One undo step.
    SaveBody {
        name: String,
        measurements: toile_avatar::Measurements,
    },
    /// Delete a body the project keeps. One undo step.
    DeleteBody { name: String },
    /// Put pieces on a layer (ticket 46, `layer.rs`; 0 to 9): where pieces of the cloth overlap,
    /// a piece of a higher layer stays outside one of a lower layer. One undo step for all the
    /// pieces.
    SetPieceLayer { pieces: Vec<PieceId>, layer: u32 },
    /// Turn the project's cloth collision on or off (ticket 46, `layer.rs`): on, the cloth
    /// collides with itself and with its other pieces; off, only with the avatar.
    SetClothCollision { on: bool },
    /// v2 ticket 27 (`interfacing.rs`): the interfacing of whole pieces, or none. One undo step.
    SetInterfacing {
        pieces: Vec<PieceId>,
        #[serde(default)]
        weight: Option<crate::interfacing::Weight>,
    },
    /// v2 ticket 27: an interfaced strip `width` mm wide along an outline segment (by its start
    /// point), or (`weight: None`) no strip there.
    SetEdgeInterfacing {
        segment: PointId,
        #[serde(default)]
        width: f64,
        #[serde(default)]
        weight: Option<crate::interfacing::Weight>,
    },

    // Seam allowance (ticket 07). See `allowance.rs`.
    /// The seam allowance of pieces, mm (0 to 100; 0: none). One undo step for all the pieces.
    SetAllowance { pieces: Vec<PieceId>, width: f64 },
    /// Give outline segments (by their start points) a seam allowance of their own, mm, or
    /// (`width: None`) the width of their piece again. One undo step.
    SetSegmentAllowance {
        segments: Vec<PointId>,
        #[serde(default)]
        width: Option<f64>,
    },
    /// v2 ticket 37: an elastic on outline segments (by their start points) and internal lines,
    /// cut to `ratio` (0.6 to 1) of each edge's length; `ratio: None` (or 1) takes it off. One
    /// undo step. See `elastic.rs`.
    SetElastic {
        #[serde(default)]
        segments: Vec<PointId>,
        #[serde(default)]
        lines: Vec<InternalLineId>,
        #[serde(default)]
        ratio: Option<f64>,
    },
    // Fabrics (ticket 18). See `fabric.rs`.
    /// Add a fabric to the project: a copy of the library preset `preset` (its key), named
    /// `name` (the preset's name in the language of the user, ticket 39; "name 2" if a fabric has
    /// it). Put it on `pieces` (none: only add it).
    AddFabric {
        preset: String,
        name: String,
        #[serde(default)]
        pieces: Vec<PieceId>,
    },
    /// Put a fabric of the project on pieces (`fabric: None`: the default fabric).
    SetPieceFabric {
        pieces: Vec<PieceId>,
        #[serde(default)]
        fabric: Option<FabricId>,
    },
    /// Give a fabric of the project a name, a color (`#rrggbb`) and physical properties.
    EditFabric {
        fabric: FabricId,
        name: String,
        color: String,
        properties: FabricProperties,
    },
    /// Choose the stitched pattern of a quilted fabric (v2 ticket 36).
    SetFabricQuilt {
        fabric: FabricId,
        quilt: crate::fabric::Quilt,
    },
    /// Delete a fabric of the project. Its pieces get the default fabric.
    DeleteFabric { fabric: FabricId },
    /// Add a fabric that the user measured (ticket 26, `measure.rs`): its values come from the
    /// measurements, its thickness and friction are given, its color is the fabric type's. The
    /// fabric keeps the measurements. Put it on `pieces` (none: only add it).
    AddMeasuredFabric {
        name: String,
        measurements: FabricMeasurements,
        thickness: f64,
        friction: f64,
        #[serde(default)]
        pieces: Vec<PieceId>,
    },

    // Designs (v2 ticket 01). See `design.rs`.
    /// Add a design from a built-in template (its id, `template::templates`): its pieces and
    /// seams, placed on the avatar, with the template's library fabric (a new fabric of the
    /// project named `names.fabric`, or the project's fabric of that preset), drafted for `size`
    /// with `options` (the others take their defaults). The mannequin gets the size's
    /// measurements. One undo step.
    AddDesign {
        template: String,
        size: crate::design::DesignSize,
        #[serde(default)]
        options: std::collections::BTreeMap<String, crate::template::OptionValue>,
        names: crate::design::DesignNames,
    },
    /// Draft a design for another size: its pieces and seams are made again, and the mannequin
    /// gets the size's measurements. One undo step.
    SetDesignSize {
        design: crate::id::DesignId,
        size: crate::design::DesignSize,
        /// The names of the pieces that the size can bring (v2 ticket 35: a man's size can take
        /// another choice), by template key, in the language of the user.
        #[serde(default)]
        names: std::collections::BTreeMap<String, String>,
    },
    /// Set one option of a design (`value: None`: the template's default): its pieces and seams
    /// are made again. Another option whose value the template no longer takes goes back to its
    /// default. One undo step.
    SetDesignOption {
        design: crate::id::DesignId,
        option: String,
        #[serde(default)]
        value: Option<crate::template::OptionValue>,
        /// The names of the pieces that the option can bring (v2 ticket 06: an elastic waist has
        /// its own pieces), by template key, in the language of the user.
        #[serde(default)]
        names: std::collections::BTreeMap<String, String>,
    },

    /// Put a detail on an attach point of a design (v2 ticket 05, `template/detail.rs`): the
    /// detail with the id `detail` goes to the attach point `attach` (a kind: "neckline",
    /// "armhole"), instead of the one that was there; `detail: None` takes the detail off. The
    /// new detail has its options' defaults. The design's pieces and seams are made again; the
    /// pieces that are new are named by `names` (a piece key to a name, in the language of the
    /// user; a piece without a name gets its key). One undo step.
    SetDesignDetail {
        design: crate::id::DesignId,
        attach: String,
        #[serde(default)]
        detail: Option<String>,
        #[serde(default)]
        names: std::collections::BTreeMap<String, String>,
    },
    /// Set one option of the detail at an attach point of a design (`value: None`: its default).
    /// One undo step.
    SetDetailOption {
        design: crate::id::DesignId,
        attach: String,
        option: String,
        #[serde(default)]
        value: Option<crate::template::OptionValue>,
    },

    /// Give a design a lining `shorter` mm above its hem (v2 ticket 27), change it, or
    /// (`shorter: None`) take it away. One undo step. `names`: the new pieces' names by key;
    /// `fabric_name`: the name of a new lining fabric.
    SetDesignLining {
        design: crate::id::DesignId,
        #[serde(default)]
        shorter: Option<f64>,
        #[serde(default)]
        names: std::collections::BTreeMap<String, String>,
        #[serde(default, rename = "fabricName")]
        fabric_name: String,
    },

    // Trims (v2 ticket 17). See `trim.rs`. A trim does not take a design off its template.
    /// Add a trim (buttons, a zip, topstitch) on edges of pieces (`color: None`: the color that
    /// goes with the fabric). One undo step.
    AddTrim {
        places: Vec<EdgeSpan>,
        spec: TrimSpec,
        #[serde(default)]
        color: Option<String>,
    },
    /// Give a trim other values and a color (its kind stays). One undo step.
    SetTrim {
        trim: TrimId,
        spec: TrimSpec,
        #[serde(default)]
        color: Option<String>,
    },
    /// Delete trims (one undo step for all of them). A trim that a template declares stays off.
    DeleteTrims { trims: Vec<TrimId> },
    /// Turn a trim that the design's template or details declare (its key) on or off. The pieces
    /// stay. One undo step.
    SetDesignTrim {
        design: crate::id::DesignId,
        key: String,
        on: bool,
    },

    // Images, prints and logos (v2 ticket 11). See `image.rs` and `print.rs`.
    /// Add an image to the project: a PNG or a JPEG file (at most 4 MiB and 4096 px on each side;
    /// all the images of a project at most 16 MiB), named `name`. `usage`: only add it (`none`),
    /// make a print of it on `pieces` (`print`), or put a logo of it on each of `pieces` (`logo`).
    /// One undo step.
    AddImage {
        name: String,
        bytes: ImageBytes,
        #[serde(default)]
        usage: ImageUsage,
        #[serde(default)]
        pieces: Vec<PieceId>,
    },
    /// Delete an image, its prints (their pieces get no print) and its logos.
    DeleteImage { image: ImageId },
    /// Make a print of an image of the project (named as the image, its repeat from the image's
    /// size at 150 dpi) and put it on `pieces` (none: only add it).
    AddPrint {
        image: ImageId,
        #[serde(default)]
        pieces: Vec<PieceId>,
    },
    /// Give a print a name, a repeat width (mm, 5 to 2000), an angle from the grain (degrees)
    /// and an offset (mm, each −1000 to 1000).
    EditPrint {
        print: PrintId,
        name: String,
        repeat: f64,
        angle: f64,
        offset: Point,
    },
    /// Put a print of the project on pieces (`print: None`: no print).
    SetPiecePrint {
        pieces: Vec<PieceId>,
        #[serde(default)]
        print: Option<PrintId>,
    },
    /// Delete a print. Its pieces get no print.
    DeletePrint { print: PrintId },
    /// Put a logo of an image of the project on each of `pieces`.
    AddLogo {
        image: ImageId,
        pieces: Vec<PieceId>,
    },
    /// Give a logo a place (mm from the top middle of its piece's bounding box, each −2000 to
    /// 2000), a width (mm, 5 to 1000) and an angle (degrees).
    SetLogo {
        logo: LogoId,
        x: f64,
        y: f64,
        width: f64,
        angle: f64,
    },
    /// Delete logos (one undo step for all of them).
    DeleteLogos { logos: Vec<LogoId> },

    // Colorways (v2 ticket 11). See `colorway.rs`.
    /// Add a colorway: a copy of the look of the pieces, active. `name` is the default name
    /// without a number, in the language of the user ("Colorway", "Phối màu"): the engine adds
    /// the smallest number that no colorway has. The first time, the current look also becomes
    /// colorway 1.
    AddColorway { name: String },
    /// Give a colorway a new name.
    RenameColorway { colorway: ColorwayId, name: String },
    /// Make a colorway active: the pieces get its fabrics and prints.
    SetColorway { colorway: ColorwayId },
    /// Delete a colorway. If it is active, its neighbor becomes active.
    DeleteColorway { colorway: ColorwayId },

    // The collection (v2 ticket 12). See `collection.rs`.
    /// Put a design on screen. Not an undo step: the 3D view, the pattern view, the toolbar and
    /// the exports have this design.
    ShowDesign { design: DesignId },
    /// Make a copy of a design after it, with its pieces, seams, trims, logos and colorways, and
    /// put it on screen: a variant of the garment.
    DuplicateDesign { design: DesignId },
    /// Give a design a new name.
    RenameDesign { design: DesignId, name: String },
    /// Move a design to the place `to` (0: the first) in the order of the designs.
    MoveDesign { design: DesignId, to: usize },
    /// Delete a design with its pieces, seams, trims, logos and colorways.
    DeleteDesign { design: DesignId },
    /// Which designs are worn together (v2 ticket 34, `outfit.rs`): two, from inside to
    /// outside, or none.
    SetOutfit { designs: Vec<DesignId> },

    // Cut, join, duplicate, rotate and mirror (v2 ticket 28). See `reshape.rs`.
    /// Cut a piece in two along the straight lines through `points` (mm): the first and the last
    /// on its edges. A new seam sews the two parts. One undo step.
    CutPiece { piece: PieceId, points: Vec<Point> },
    // Move a dart, slash and spread, princess seam (v2 ticket 29). See `reshape/patterns.rs`.
    /// Move a dart to the place `at` mm along the outline from its first point: the pattern
    /// turns about the apex. `share` below 1 moves that part of the angle (two darts).
    MoveDart {
        piece: PieceId,
        dart: DartId,
        at: f64,
        share: f64,
    },
    /// Open a piece along straight cut lines, each from its closed end to its open end (two
    /// points of `lines` for each). No lines: `count` even lines, up and down (or `across`), closed at the top or left (the
    /// other end when `flip`). `amounts` (one for all, or one for each line) are degrees about
    /// the closed end, or mm at both ends when `parallel`.
    SlashSpread {
        piece: PieceId,
        lines: Vec<Point>,
        count: u32,
        across: bool,
        flip: bool,
        amounts: Vec<f64>,
        parallel: bool,
        smooth: bool,
    },
    /// Make the darts of a front piece into a princess seam that starts on the shoulder or the
    /// armhole, `at` mm along the outline.
    PrincessSeam {
        piece: PieceId,
        at: f64,
        /// The name of the side part, in the language of the app; else "Front 2".
        #[serde(default, rename = "sideName")]
        side_name: Option<String>,
    },
    /// As `CutPiece`, along an inner line that goes from edge to edge (with its curves).
    CutAlongLine { line: InternalLineId },
    /// A new piece from edges and inner lines of pieces (v2 ticket 30, `trace.rs`): their outline
    /// (`width` 0), or the band `width` mm beside them. `sew`: sew it to the edges it lies on.
    TracePiece {
        parts: Vec<crate::trace::TracePart>,
        width: f64,
        sew: bool,
        /// The name of the new piece, in the language of the app.
        name: String,
    },
    /// Round the corner at an outline point with a radius, mm (v2 ticket 30). With `sewn`, also
    /// each corner that a seam sews to this one, so that the two edges stay equal.
    RoundCorner {
        point: PointId,
        radius: f64,
        #[serde(default)]
        sewn: bool,
    },
    /// Join the two pieces of a seam into one.
    JoinSeam { seam: SeamId },
    /// Make copies of pieces beside the pattern, with their marks.
    DuplicatePieces { pieces: Vec<PieceId> },
    /// Turn pieces by `angle` degrees (clockwise on the screen), each about its middle.
    RotatePieces { pieces: Vec<PieceId>, angle: f64 },
    /// Turn pieces over: each becomes the opposite piece.
    MirrorPieces {
        pieces: Vec<PieceId>,
        axis: crate::reshape::MirrorAxis,
    },

    // Sizes of a pattern of one's own (v2 ticket 33). See `grade.rs`.
    /// The size table of the garment on screen: the sizes from small to large, and the base size
    /// (the one that the pieces are drawn in). No sizes: no table. A size keeps its pattern when
    /// `from` says which size of the old table it was.
    SetSizes { sizes: Vec<SizeEntry>, base: usize },
    /// The step of points, mm. `row` none: the same step for each size, counted from the base.
    /// `row` r: from the size r to the next one; the sizes beyond it move with it. An axis that
    /// is left out stays as each point has it.
    SetSteps {
        points: Vec<PointId>,
        #[serde(default)]
        x: Option<f64>,
        #[serde(default)]
        y: Option<f64>,
        #[serde(default)]
        row: Option<usize>,
    },
    /// Drag points in the size `size` by `delta`. `all`: each size moves with it, by equal steps.
    MoveSizePoints {
        points: Vec<PointId>,
        size: usize,
        delta: Point,
        all: bool,
    },
    /// Gives points the steps of another point, mirrored in x (`flipX`) or in y.
    #[serde(rename_all = "camelCase")]
    CopySteps {
        from: PointId,
        to: Vec<PointId>,
        flip_x: bool,
        flip_y: bool,
    },
    /// Gives the outline points of a piece the steps of the points at the same places of another.
    #[serde(rename_all = "camelCase")]
    CopyPieceSteps {
        from: PieceId,
        to: PieceId,
        flip_x: bool,
        flip_y: bool,
    },
    /// The size on the avatar. The mannequin goes with it, if it is the body of the size before.
    ShowSize { size: usize },
    /// The design on screen leaves its template and takes the template's sizes.
    GradeByHand,

    /// Start a gesture (a drag): the next edits change the project live, and
    /// `CommitGesture` makes them one undo step. An open gesture is committed first.
    BeginGesture,
    /// End the gesture: one undo step for its edits (none if the project is the same as before).
    CommitGesture,
    /// End the gesture and put back the project as it was at `BeginGesture` (Esc during a drag).
    CancelGesture,
    /// Go back one change. Does nothing if there is nothing to undo.
    Undo,
    /// Do again the change that the last undo reverted. Does nothing if there is nothing to redo.
    Redo,
}
