use std::fmt;

use crate::allowance::MAX_ALLOWANCE;
use crate::id::{
    ColorwayId, DartId, FabricId, ImageId, InternalLineId, LogoId, NotchId, PieceId, PleatId,
    PointId, PrintId, SeamId, TrimId,
};
use crate::mesh_edge::{MAX_MESH_EDGE_LENGTH, MIN_MESH_EDGE_LENGTH};
use crate::message::Message;
use crate::piece::MIN_SEGMENT_LENGTH;
use crate::placement::{MAX_OFFSET_MM, MIN_OFFSET_MM};

/// Why the engine refused a command. The state does not change. [`CommandError::message`] is for
/// the user: what is wrong, then what to do.
#[derive(Debug, Clone, PartialEq)]
pub enum CommandError {
    NoProject,
    TooFewPoints,
    PointNotValid,
    ZeroLengthSegment,
    NoArea,
    PieceNotFound(PieceId),
    EmptyName,
    NameTooLong,
    PointNotFound(PointId),
    SegmentNotFound(PointId),
    /// The command needs a curve (a cubic segment), and the segment is a straight line.
    NotACurve,
    /// A position on a segment (the parameter t) is not between its two points.
    PositionNotValid,
    LengthNotValid,
    /// Deleting the points would leave fewer than 3 points in a piece.
    TooFewPointsLeft,
    // Seams (ticket 10, seam.rs).
    SeamNotFound(SeamId),
    /// A side of a seam is not a run of outline segments: its two points are the same, or one of
    /// them is not an outline point of its piece.
    SpanNotValid,
    /// The two sides of a seam on one piece have a segment in common.
    SidesOverlap,
    /// A seam with the same two sides exists (or, ticket 36, a seam whose mirror has them): its
    /// tag number.
    AlreadySewn(u32),
    /// A mirrored side of a seam on a piece without a fold line (ticket 36).
    NoMirroredHalf,
    // Internal lines, notches and the grainline (ticket 08, marks.rs).
    InternalLineNotFound(InternalLineId),
    /// An internal line needs 2 or more points.
    TooFewLinePoints,
    /// An internal line would be outside its piece.
    OutsidePiece,
    NotchNotFound(NotchId),
    /// A grainline angle that is not a number.
    AngleNotValid,
    /// A grainline placement that is too short or not at a valid position.
    GrainlineNotValid,
    /// A mesh edge length outside the range (ticket 11).
    MeshEdgeLengthNotValid,
    // Placement on the avatar (ticket 14, placement.rs).
    /// The avatar has no arrangement point with this key.
    PlacementPointNotFound(String),
    /// A placement offset outside the range.
    PlacementOffsetNotValid,
    /// A placement shift or rotation that is not a valid number.
    PlacementNotValid,
    // The fold line (ticket 09, fold.rs).
    /// The segment is not a straight outline segment.
    FoldNotValid,
    /// A notch on the fold segment.
    NotchOnFold,
    /// A seam side over the fold segment.
    SeamOnFold,
    /// The half of a folded piece on both sides of its fold line.
    AcrossFold,
    /// A seam allowance outside the range (ticket 07).
    AllowanceNotValid,
    /// A seam allowance for the fold segment of a folded piece, which is not an edge.
    AllowanceOnFold,
    /// An elastic ratio outside the range (v2 ticket 37).
    ElasticNotValid,
    /// An elastic on the fold segment of a folded piece, which is not an edge.
    ElasticOnFold,
    // Fabrics (ticket 18, fabric.rs).
    FabricNotFound(FabricId),
    /// The library has no preset with this key.
    PresetNotFound(String),
    /// A color that is not `#rrggbb`.
    ColorNotValid,
    /// A quilt pattern for a fabric that is not quilted, or a cell size out of range.
    QuiltNotValid,
    /// A physical property of a fabric out of its range.
    FabricValueNotValid(crate::fabric::FabricValue),
    /// A measurement of a fabric that is missing or not valid (ticket 26, `measure.rs`).
    MeasurementNotValid(crate::measure::MeasurementError),
    /// A measurement of the mannequin out of its plausible range for the body (tickets 44 and v2
    /// 02, `mannequin.rs`), and that range.
    MannequinNotValid(toile_avatar::OutOfRange),
    /// A layer above the highest (ticket 46, `layer.rs`).
    LayerNotValid,
    /// An interfaced strip too narrow or too wide (v2 ticket 27, `interfacing.rs`).
    InterfacingWidthNotValid,
    // Darts and pleats (ticket 47, darts.rs).
    DartNotFound(DartId),
    PleatNotFound(PleatId),
    /// A dart or a pleat on a curve (or an internal line): it goes on a straight outline segment.
    NotStraight,
    /// A dart or a pleat that does not fit on its segment.
    NotOnSegment,
    /// A dart whose apex or legs would be outside the piece, or cross an edge.
    DartOutside,
    /// A dart or a pleat on the fold segment of a folded piece.
    OnFoldSegment,
    /// A dart or a pleat on the legs or the folds of another one.
    OnDartOrPleat,
    /// A number of a dart or a pleat out of its range.
    DartValueNotValid(crate::darts::DartValue),
    /// A seam side only on the legs of a dart or the folds of a pleat: they are sewn already.
    SeamOnDart,
    // Cut and join (v2 ticket 28, reshape.rs).
    /// A cut line whose two ends are not on the edge of the piece.
    CutNotAcross,
    /// A cut line that leaves the piece or meets its edge between its ends.
    CutLeavesPiece,
    CutCrossesItself,
    /// A cut line through a dart or a pleat.
    CutDartOrPleat,
    /// A cut that needs a point in a dart or a pleat of a piece sewn to this one.
    CutSewnDart,
    /// A cut along a line that folds the cloth.
    CutFoldLine,
    /// A cut of a piece on a fold that does not leave both parts on the fold.
    CutFold,
    /// A join of two edges of one piece.
    JoinSamePiece,
    /// A join that would not keep a fold: one piece on a fold, or two folds that are not one line.
    JoinFold,
    /// The two edges of a join differ by this many mm.
    JoinDoesNotFit(f64),
    /// The two pieces of a join would lie on each other.
    JoinOverlap,
    /// A join along an edge with a dart or a pleat.
    JoinDart,
    // Move a dart, slash and spread, princess seam (v2 ticket 29).
    /// A change that would make the piece lie on itself.
    PatternOverlaps,
    /// An inner line that the change would break.
    LineInTheWay,
    /// A change that would break a seam or stitches on an inner line (v2 ticket 26).
    SewnLine,
    /// A new place for a dart that is on a dart, a pleat or the fold.
    DartPlace,
    /// The part of a dart to move leaves a dart of less than 1 mm.
    DartShare,
    /// Cut lines that cross, too many of them, or none.
    SlashLines,
    /// A cut line that ends on the fold of a folded piece.
    SlashFold,
    /// An amount of a slash and spread, or a part of a dart, out of its range.
    SlashNumbers,
    /// A princess seam on a piece without a dart.
    PrincessNoDart,
    /// Darts that do not make a princess seam: more than a bust and a waist dart, or they do
    /// not point to one place.
    PrincessDarts,
    /// A start of a princess seam that is not on the shoulder or the armhole.
    PrincessPlace,
    /// A trace that gives no good piece (v2 ticket 30): the key of the reason.
    Trace(&'static str),
    /// A size table or a step that cannot be (v2 ticket 33): the key of the reason.
    Grade(&'static str),
    /// The sewn edges of two traced pieces differ by this much, mm.
    TraceDoesNotLie(f64),
    /// A trace that fails, with an inner line (its number on its piece) that ends this far from
    /// the edge, mm.
    TraceLineShort {
        line: usize,
        gap: f64,
    },
    // Designs (v2 ticket 01, design.rs).
    DesignNotFound(crate::id::DesignId),
    /// An outfit that is not two different designs (v2 ticket 34, `outfit.rs`).
    Outfit,
    /// The project keeps no body of this name (v2 ticket 02, `body.rs`).
    BodyNotFound(String),
    /// No built-in template has this id.
    TemplateNotFound(String),
    /// No built-in size chart has this size ("vn-women XXL").
    SizeNotFound(String),
    /// The design's pieces do not follow its recipe any more.
    DesignDetached,
    /// The design has no piece that takes a lining.
    LiningNotOffered,
    /// The lining's hem is out of range.
    LiningNotValid,
    /// The template has no such option, or does not take the value.
    DesignOptionNotValid(String),
    /// No built-in detail has this id, or the template cannot take it (v2 ticket 05).
    DesignDetailNotValid(String),
    /// The template cannot make the pieces for this recipe: where and why, for the console.
    TemplateFailed(String),
    // Images, prints, logos and colorways (v2 ticket 11, image.rs, print.rs, colorway.rs).
    /// An image that cannot go into the project: not a PNG or a JPEG, too large, too many pixels,
    /// or the project's images are full.
    ImageNotValid(crate::image::ImageError),
    ImageNotFound(ImageId),
    PrintNotFound(PrintId),
    LogoNotFound(LogoId),
    ColorwayNotFound(ColorwayId),
    /// A number of a print or a logo out of its range.
    PrintValueNotValid(crate::print::PrintValue),
    // Trims (v2 ticket 17, trim.rs).
    TrimNotFound(TrimId),
    /// The design's template and details declare no trim with this key.
    DesignTrimNotValid(String),
    /// A value of a trim out of its range.
    TrimValueNotValid(crate::trim::TrimValue),
}

/// The longest piece name, in characters.
pub const MAX_NAME_LENGTH: usize = 200;

/// The keys of the errors ([`CommandError::message`]).
pub const KEYS: &[&str] = &[
    "error.noProject",
    "error.tooFewPoints",
    "error.pointNotValid",
    "error.zeroLengthSegment",
    "error.noArea",
    "error.pieceNotFound",
    "error.emptyName",
    "error.nameTooLong",
    "error.pointNotFound",
    "error.segmentNotFound",
    "error.notACurve",
    "error.positionNotValid",
    "error.lengthNotValid",
    "error.tooFewPointsLeft",
    "error.seamNotFound",
    "error.spanNotValid",
    "error.sidesOverlap",
    "error.alreadySewn",
    "error.noMirroredHalf",
    "error.internalLineNotFound",
    "error.tooFewLinePoints",
    "error.outsidePiece",
    "error.notchNotFound",
    "error.angleNotValid",
    "error.grainlineNotValid",
    "error.meshEdgeLengthNotValid",
    "error.placementPointNotFound",
    "error.placementOffsetNotValid",
    "error.placementNotValid",
    "error.foldNotValid",
    "error.notchOnFold",
    "error.seamOnFold",
    "error.acrossFold",
    "error.allowanceNotValid",
    "error.allowanceOnFold",
    "error.elasticNotValid",
    "error.elasticOnFold",
    "error.stretchLimitNotValid",
    "error.fabricNotFound",
    "error.presetNotFound",
    "error.colorNotValid",
    "error.quiltNotValid",
    "error.fabricValueNotValid",
    "error.mannequinNotValid",
    "error.layerNotValid",
    "error.interfacingWidthNotValid",
    "error.liningNotOffered",
    "error.liningNotValid",
    "error.dartNotFound",
    "error.pleatNotFound",
    "error.notStraight",
    "error.notOnSegment",
    "error.dartOutside",
    "error.onFoldSegment",
    "error.onDartOrPleat",
    "error.dartValueNotValid",
    "error.seamOnDart",
    "error.cutNotAcross",
    "error.cutLeavesPiece",
    "error.cutCrossesItself",
    "error.cutDartOrPleat",
    "error.cutSewnDart",
    "error.cutFoldLine",
    "error.cutFold",
    "error.joinSamePiece",
    "error.joinFold",
    "error.joinDoesNotFit",
    "error.joinOverlap",
    "error.joinDart",
    "error.patternOverlaps",
    "error.lineInTheWay",
    "error.sewnLine",
    "error.dartPlace",
    "error.dartShare",
    "error.slashLines",
    "error.slashNumbers",
    "error.slashFold",
    "error.princessNoDart",
    "error.princessDarts",
    "error.princessPlace",
    "error.traceChoose",
    "error.traceNumbers",
    "error.traceTight",
    "error.traceNotSewn",
    "error.traceDoesNotLie",
    "error.traceLineShort",
    "error.traceOverlaps",
    "error.traceEmpty",
    "error.traceCrosses",
    "error.traceAcrossFold",
    "error.traceTwoShapes",
    "error.traceNothingToSew",
    "error.traceNotFollowing",
    "error.traceRing",
    "error.traceTooWide",
    "error.roundCorner",
    "error.gradeTemplate",
    "error.gradeNoSizes",
    "error.gradeSizes",
    "error.gradeName",
    "error.gradeLoose",
    "error.roundTooLarge",
    "error.designNotFound",
    "error.outfitNotValid",
    "error.bodyNotFound",
    "error.templateNotFound",
    "error.sizeNotFound",
    "error.designDetached",
    "error.designDetailNotValid",
    "error.designOptionNotValid",
    "error.templateFailed",
    "error.imageNotValid",
    "error.imageTooLarge",
    "error.imageTooManyPixels",
    "error.imagesFull",
    "error.imageNotFound",
    "error.printNotFound",
    "error.logoNotFound",
    "error.colorwayNotFound",
    "error.printValueNotValid",
    "error.trimNotFound",
    "error.designTrimNotValid",
    "error.trimValueNotValid",
];

impl CommandError {
    /// The message for the user (ticket 39): what is wrong, then what to do. The app has the text
    /// of each key in English and Vietnamese (ASD-STE100 and its Vietnamese rules).
    pub fn message(&self) -> Message {
        let id = |key, name, id: u64| Message::new(key).number(name, id as f64);
        match self {
            Self::NoProject => Message::new("error.noProject"),
            Self::TooFewPoints => Message::new("error.tooFewPoints"),
            Self::PointNotValid => Message::new("error.pointNotValid"),
            Self::ZeroLengthSegment => Message::new("error.zeroLengthSegment"),
            Self::NoArea => Message::new("error.noArea"),
            Self::PieceNotFound(piece) => id("error.pieceNotFound", "piece", piece.0),
            Self::EmptyName => Message::new("error.emptyName"),
            Self::NameTooLong => {
                Message::new("error.nameTooLong").number("max", MAX_NAME_LENGTH as f64)
            }
            Self::PointNotFound(point) => id("error.pointNotFound", "point", point.0),
            Self::SegmentNotFound(point) => id("error.segmentNotFound", "point", point.0),
            Self::NotACurve => Message::new("error.notACurve"),
            Self::PositionNotValid => Message::new("error.positionNotValid"),
            Self::LengthNotValid => {
                Message::new("error.lengthNotValid").number("min", MIN_SEGMENT_LENGTH)
            }
            Self::TooFewPointsLeft => Message::new("error.tooFewPointsLeft"),
            Self::SeamNotFound(seam) => id("error.seamNotFound", "seam", seam.0),
            Self::SpanNotValid => Message::new("error.spanNotValid"),
            Self::SidesOverlap => Message::new("error.sidesOverlap"),
            Self::AlreadySewn(number) => {
                Message::new("error.alreadySewn").text("tag", format!("S{number}"))
            }
            Self::NoMirroredHalf => Message::new("error.noMirroredHalf"),
            Self::InternalLineNotFound(line) => id("error.internalLineNotFound", "line", line.0),
            Self::TooFewLinePoints => Message::new("error.tooFewLinePoints"),
            Self::OutsidePiece => Message::new("error.outsidePiece"),
            Self::NotchNotFound(notch) => id("error.notchNotFound", "notch", notch.0),
            Self::AngleNotValid => Message::new("error.angleNotValid"),
            Self::GrainlineNotValid => Message::new("error.grainlineNotValid"),
            Self::MeshEdgeLengthNotValid => Message::new("error.meshEdgeLengthNotValid")
                .number("min", MIN_MESH_EDGE_LENGTH)
                .number("max", MAX_MESH_EDGE_LENGTH),
            Self::PlacementPointNotFound(key) => {
                Message::new("error.placementPointNotFound").text("point", key.clone())
            }
            Self::PlacementOffsetNotValid => Message::new("error.placementOffsetNotValid")
                .number("min", MIN_OFFSET_MM)
                .number("max", MAX_OFFSET_MM),
            Self::PlacementNotValid => Message::new("error.placementNotValid"),
            Self::FoldNotValid => Message::new("error.foldNotValid"),
            Self::NotchOnFold => Message::new("error.notchOnFold"),
            Self::SeamOnFold => Message::new("error.seamOnFold"),
            Self::AcrossFold => Message::new("error.acrossFold"),
            Self::AllowanceNotValid => {
                Message::new("error.allowanceNotValid").number("max", MAX_ALLOWANCE)
            }
            Self::AllowanceOnFold => Message::new("error.allowanceOnFold"),
            Self::ElasticNotValid => Message::new("error.elasticNotValid")
                .number("min", crate::elastic::ELASTIC_RANGE.0 * 100.0),
            Self::ElasticOnFold => Message::new("error.elasticOnFold"),
            Self::FabricNotFound(fabric) => id("error.fabricNotFound", "fabric", fabric.0),
            Self::PresetNotFound(key) => {
                Message::new("error.presetNotFound").text("preset", key.clone())
            }
            Self::ColorNotValid => Message::new("error.colorNotValid"),
            Self::QuiltNotValid => Message::new("error.quiltNotValid"),
            Self::FabricValueNotValid(value @ crate::fabric::FabricValue::StretchLimit) => {
                // 0 is also valid: no limit.
                let (min, max) = value.range();
                Message::new("error.stretchLimitNotValid")
                    .number("min", min)
                    .number("max", max)
            }
            Self::FabricValueNotValid(value) => {
                let (min, max) = value.range();
                Message::new("error.fabricValueNotValid")
                    .key("value", value.key())
                    .number("min", min)
                    .number("max", max)
                    .text(
                        "unit",
                        match value.unit() {
                            "" => String::new(),
                            unit => format!(" {unit}"),
                        },
                    )
            }
            Self::MeasurementNotValid(error) => error.message(),
            Self::MannequinNotValid(error) => {
                let [min, max] = error.range;
                Message::new("error.mannequinNotValid")
                    .key(
                        "value",
                        crate::mannequin::value_key(error.kind, error.measurement),
                    )
                    .number("min", min)
                    .number("max", max)
            }
            Self::InterfacingWidthNotValid => Message::new("error.interfacingWidthNotValid")
                .number("min", crate::interfacing::MIN_STRIP_WIDTH)
                .number("max", crate::interfacing::MAX_STRIP_WIDTH),
            Self::LayerNotValid => {
                Message::new("error.layerNotValid").number("max", crate::layer::MAX_LAYER as f64)
            }
            Self::DartNotFound(dart) => id("error.dartNotFound", "dart", dart.0),
            Self::PleatNotFound(pleat) => id("error.pleatNotFound", "pleat", pleat.0),
            Self::NotStraight => Message::new("error.notStraight"),
            Self::NotOnSegment => Message::new("error.notOnSegment"),
            Self::DartOutside => Message::new("error.dartOutside"),
            Self::OnFoldSegment => Message::new("error.onFoldSegment"),
            Self::OnDartOrPleat => Message::new("error.onDartOrPleat"),
            Self::DartValueNotValid(value) => {
                let ([min, max], unit) = value.range();
                Message::new("error.dartValueNotValid")
                    .key("value", value.key())
                    .number("min", min)
                    .number("max", max)
                    .text("unit", unit.to_owned())
            }
            Self::SeamOnDart => Message::new("error.seamOnDart"),
            Self::CutNotAcross => Message::new("error.cutNotAcross"),
            Self::CutLeavesPiece => Message::new("error.cutLeavesPiece"),
            Self::CutCrossesItself => Message::new("error.cutCrossesItself"),
            Self::CutDartOrPleat => Message::new("error.cutDartOrPleat"),
            Self::CutSewnDart => Message::new("error.cutSewnDart"),
            Self::CutFoldLine => Message::new("error.cutFoldLine"),
            Self::CutFold => Message::new("error.cutFold"),
            Self::JoinSamePiece => Message::new("error.joinSamePiece"),
            Self::JoinFold => Message::new("error.joinFold"),
            Self::JoinDoesNotFit(mm) => Message::new("error.joinDoesNotFit")
                .number("difference", (mm * 10.0 - 1e-3).ceil() / 10.0)
                .number("limit", crate::piece::JOIN_TOLERANCE),
            Self::JoinOverlap => Message::new("error.joinOverlap"),
            Self::JoinDart => Message::new("error.joinDart"),
            Self::PatternOverlaps => Message::new("error.patternOverlaps"),
            Self::LineInTheWay => Message::new("error.lineInTheWay"),
            Self::SewnLine => Message::new("error.sewnLine"),
            Self::DartPlace => Message::new("error.dartPlace"),
            Self::DartShare => Message::new("error.dartShare"),
            Self::SlashLines => Message::new("error.slashLines"),
            Self::SlashNumbers => Message::new("error.slashNumbers"),
            Self::SlashFold => Message::new("error.slashFold"),
            Self::PrincessNoDart => Message::new("error.princessNoDart"),
            Self::PrincessDarts => Message::new("error.princessDarts"),
            Self::PrincessPlace => Message::new("error.princessPlace"),
            Self::Trace(key) | Self::Grade(key) => Message::new(key),
            Self::TraceDoesNotLie(mm) => Message::new("error.traceDoesNotLie")
                .number("difference", (mm * 10.0).ceil() / 10.0),
            Self::TraceLineShort { line, gap } => Message::new("error.traceLineShort")
                .number("line", *line as f64)
                .number("gap", gap.ceil()),
            Self::DesignNotFound(design) => id("error.designNotFound", "design", design.0),
            Self::BodyNotFound(name) => {
                Message::new("error.bodyNotFound").text("name", name.clone())
            }
            Self::TemplateNotFound(template) => {
                Message::new("error.templateNotFound").text("template", template.clone())
            }
            Self::SizeNotFound(size) => {
                Message::new("error.sizeNotFound").text("size", size.clone())
            }
            Self::DesignDetached => Message::new("error.designDetached"),
            Self::Outfit => Message::new("error.outfitNotValid"),
            Self::LiningNotOffered => Message::new("error.liningNotOffered"),
            // In cm, as the field has it.
            Self::LiningNotValid => Message::new("error.liningNotValid")
                .number("min", crate::lining::MIN_SHORTER / 10.0)
                .number("max", crate::lining::MAX_SHORTER / 10.0),
            Self::DesignOptionNotValid(option) => {
                Message::new("error.designOptionNotValid").text("option", option.clone())
            }
            Self::DesignDetailNotValid(detail) => {
                Message::new("error.designDetailNotValid").text("detail", detail.clone())
            }
            Self::TemplateFailed(detail) => {
                Message::new("error.templateFailed").text("detail", detail.clone())
            }
            Self::ImageNotValid(error) => Self::image_message(error),
            Self::ImageNotFound(image) => id("error.imageNotFound", "image", image.0),
            Self::PrintNotFound(print) => id("error.printNotFound", "print", print.0),
            Self::LogoNotFound(logo) => id("error.logoNotFound", "logo", logo.0),
            Self::ColorwayNotFound(colorway) => {
                id("error.colorwayNotFound", "colorway", colorway.0)
            }
            Self::PrintValueNotValid(value) => {
                let ([min, max], unit) = value.range();
                Message::new("error.printValueNotValid")
                    .key("value", value.key())
                    .number("min", min)
                    .number("max", max)
                    .text("unit", unit.to_owned())
            }
            Self::TrimNotFound(trim) => id("error.trimNotFound", "trim", trim.0),
            Self::DesignTrimNotValid(key) => {
                Message::new("error.designTrimNotValid").text("trim", key.clone())
            }
            Self::TrimValueNotValid(value) => {
                let ([min, max], unit) = value.range();
                Message::new("error.trimValueNotValid")
                    .key("value", value.key())
                    .number("min", min)
                    .number("max", max)
                    .text("unit", unit.to_owned())
            }
        }
    }
}

/// For logs and the developer console: the key and the values ([`CommandError::message`]).
impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for CommandError {}
