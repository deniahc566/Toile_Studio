//! The bridge from JavaScript to the Toile engine (wasm-bindgen, `--target web`).
//!
//! JavaScript gives a `Command` as a plain object and gets a `Snapshot` back as a plain
//! object (serde-wasm-bindgen, JSON-compatible). The engine itself stays free of web code.
//!
//! This crate also owns the GPU: [`Gpu`] is the one WebGPU device of the app, and each canvas
//! ([`PatternCanvas`]) has its own surface on that device. A canvas reads the engine directly
//! (shared `Rc`), so the pattern never goes through JavaScript.

mod avatar;
mod cloth;
mod cloth_drag;
mod cloth_wire;
mod cloth_worker;
mod collar;
mod cpu_cloth;
mod design;
mod document;
mod drafting;
mod drape_stills;
mod drapes;
mod export;
mod export_trims;
mod fabric;
mod fine;
mod fit_map;
mod garment;
mod gpu;
mod hem;
mod look;
mod meshes;
mod mockup;
mod outfit;
mod pattern_allowance;
mod pattern_canvas;
mod pattern_darts;
mod pattern_edit;
mod pattern_export;
mod pattern_fold;
mod pattern_marks;
mod pattern_nest;
mod pattern_preview;
mod pattern_sew;
mod pattern_tools;
mod person;
mod simulation;
mod studio;
mod surface;
mod tech_pack;
mod trims;
mod viewport_canvas;
mod viewport_pieces;

use std::cell::RefCell;
use std::rc::Rc;

use serde::Serialize;
use toile_engine::Command;
use wasm_bindgen::prelude::*;

pub use cloth_worker::ClothWorker;
pub use gpu::Gpu;
pub use meshes::{Meshes, SharedMeshes};
pub use mockup::MockupRead;
pub use pattern_canvas::PatternCanvas;
pub use viewport_canvas::ViewportCanvas;

// The TypeScript side of the wire format. Keep it equal to the serde shape of
// `toile_engine::Command` and `toile_engine::Snapshot`; the engine tests pin that shape.
#[wasm_bindgen(typescript_custom_section)]
const PROTOCOL: &'static str = r#"
/** A stable piece ID: it never changes and is never given again in a session. */
export type PieceId = number;

/** A stable point ID, unique in the project (one counter for all pieces). A segment is known by the ID of its start point. */
export type PointId = number;

/** A stable internal line ID (ticket 08), from the same counter. */
export type InternalLineId = number;

/** A stable notch ID (ticket 08), from the same counter. */
export type NotchId = number;

/** A stable fabric ID (ticket 18), from the same counter. */
export type FabricId = number;

/** A stable dart ID (ticket 47), from the same counter. */
export type DartId = number;
/** The ID of an image, a print, a logo or a colorway of the project (v2 ticket 11). */
export type ImageId = number;
export type PrintId = number;
export type LogoId = number;
export type ColorwayId = number;
/** The ID of a trim (v2 ticket 17). */
export type TrimId = number;

/** A stable pleat ID (ticket 47), from the same counter. */
export type PleatId = number;

/** A knife pleat (one fold) or a box pleat (two folds that turn away from each other). */
export type PleatKind = "knife" | "box";

/** The physical properties of a fabric (ticket 18): the solver's units, except bending. */
export interface FabricProperties {
  /** Stretch stiffness along the warp and the weft, N/m (on the Green strain). */
  stretchWarp: number;
  stretchWeft: number;
  /** Shear rigidity, N/m. */
  shear: number;
  /** Bending rigidity for a curvature along the warp and the weft, µN·m. */
  bendWarp: number;
  bendWeft: number;
  /** Weight, g/m². */
  density: number;
  /** Thickness, mm. */
  thickness: number;
  /** Friction coefficient against the avatar. */
  friction: number;
  /** The stretch (%) past which the fabric gets much stiffer; absent or 0: never. */
  stretchLimit?: number;
}

/** The stitched pattern of a quilted fabric (v2 ticket 36): its cells and the distance between two seams, mm. */
export interface Quilt {
  pattern: "diamonds" | "squares" | "channels";
  size: number;
}

/** One hanging test of ticket 26: a mass on a strip 5 cm wide and the distance between its two marks (100 mm without it). */
export interface HangingTest {
  /** The mass with its clip, g. */
  mass: number;
  /** The distance between the marks with the mass on the strip, mm. */
  length: number;
}

/** What the user measured to make a fabric (ticket 26), as typed. 0 is "not typed". See measureFabric(). */
export interface FabricMeasurements {
  /** The day of the measurement, YYYY-MM-DD. */
  date: string;
  /** A key of fabricTypes(): the typical thickness, friction and color. */
  fabricType: string;
  /** The weight of a 10 × 10 cm square, g. */
  square: number;
  /** The overhang of a 2.5 cm strip when its tip touches the 41.5° line, mm. */
  overhangWarp: number;
  overhangWeft: number;
  /** 5 cm strips along the warp, the weft and the 45° bias. */
  stretchWarp: HangingTest;
  stretchWeft: HangingTest;
  bias: HangingTest;
}

/** Where the Grainline tool drew a grainline: its center and its length, mm. */
export interface GrainPlacement {
  center: Point;
  length: number;
}

/** A straight segment or a cubic Bézier curve. */
export type SegmentKind = "line" | "cubic";

/** The handle (control point) of a curve at its start point (ctrl1) or at its end point (ctrl2). */
export type HandleEnd = "start" | "end";

/** A point in the pattern plane, mm. x is right, y is down. */
export interface Point {
  x: number;
  y: number;
}

/** A request to change the engine state. See toile_engine::Command. */
/** What a pattern change would do (v2 ticket 29): smoothing's largest move and the largest difference a seam gets, mm. */
export interface PreviewInfo { smoothed: number; difference: number }
/** An edge (by its start point) or an inner line of a piece, traced `offset` mm into the piece (v2 ticket 30). */
export interface TracePart { piece: PieceId; edge?: PointId; line?: InternalLineId; offset: number }
/** A tap on the pattern: the place, mm, and the distance along the piece's outline to the place nearest to it. */
export interface PickedPlace { x: number; y: number; at: number; distance: number }

export type Command =
  /** Open an empty project named `name` (the default name in the language of the user, ticket 39). */
  | { type: "newProject"; name: string }
  /** Name the open project (an undo step). Engine.load(bytes) opens a .toile file: it is not a command. */
  | { type: "renameProject"; name: string }
  /** A straight closed outline through the points, in order (3 or more; do not repeat the first). `name`: the default name without its number, in the language of the user ("Piece"); the engine adds the smallest free number. */
  | { type: "addPiece"; points: Point[]; name: string }
  | { type: "renamePiece"; piece: PieceId; name: string }
  | { type: "deletePieces"; pieces: PieceId[] }
  /** Move points (in any pieces) by delta, mm. */
  | { type: "movePoints"; points: PointId[]; delta: Point }
  | { type: "setPointPosition"; point: PointId; position: Point }
  /** A line, or a curve with its handles at 1/3 and 2/3 of the chord. */
  | { type: "convertSegment"; segment: PointId; kind: SegmentKind }
  | { type: "moveHandle"; segment: PointId; handle: HandleEnd; position: Point }
  /** Add a point at the parameter t (0 < t < 1); a curve keeps its shape. */
  | { type: "insertPoint"; segment: PointId; t: number }
  /** Each piece keeps 3 or more points. */
  | { type: "deletePoints"; points: PointId[] }
  /** Scale the segment about its start point: the end point moves along the chord. */
  | { type: "setSegmentLength"; segment: PointId; length: number }
  /** Sew two edges (ticket 10): a new seam with the next free tag. The engine chooses the direction of side B; flipSeam changes it. */
  | { type: "addSeam"; a: EdgeSpan; b: EdgeSpan }
  | { type: "flipSeam"; seam: SeamId }
  /** The fold angle of a seam (v2 ticket 25), degrees: positive toward the right side; -180 turns a facing to the inside. */
  | { type: "setSeamFold"; seam: SeamId; angle: number }
  | { type: "deleteSeams"; seams: SeamId[] }
  /** An internal line through the points, in order (2 or more), inside the piece or on its outline. Its points and segments take the point and segment commands above; deletePoints deletes a line with fewer than 2 points left. */
  | { type: "addInternalLine"; piece: PieceId; points: Point[] }
  | { type: "deleteInternalLines"; lines: InternalLineId[] }
  /** The fold angle of internal lines (v2 ticket 23), degrees from -180 to 180: the cloth folds toward its right side for a positive angle, toward its wrong side for a negative one; 0 is flat. */
  | { type: "setFoldAngle"; lines: InternalLineId[]; angle: number }
  /** A notch on an outline segment at a fraction (0 to 1) of its arc length from its start point. */
  | { type: "addNotch"; segment: PointId; fraction: number }
  | { type: "moveNotch"; notch: NotchId; segment: PointId; fraction: number }
  | { type: "deleteNotches"; notches: NotchId[] }
  /** The grain angle in degrees: 0 is along the pattern's y axis, a positive angle turns clockwise on the screen (45 is "/"). Kept in (-90, 90]. */
  | { type: "setGrainAngle"; piece: PieceId; angle: number }
  /** The angle and where the grainline is drawn (placement null: at the center of the piece). */
  | { type: "setGrainline"; piece: PieceId; angle: number; placement?: GrainPlacement | null }
  /** A straight outline segment becomes the fold line of its piece (ticket 09): the piece is its outline and the mirror of it. Replaces the piece's fold line. */
  | { type: "setFold"; segment: PointId }
  | { type: "clearFold"; piece: PieceId }
  /** A folded piece becomes a normal piece with the full outline; the mirrored half gets new IDs. */
  | { type: "unfold"; piece: PieceId }
  /** Cut a piece in two along a line through the points, from an edge to another (v2 ticket 28): the larger part keeps the piece, the two are sewn with a new seam. */
  | { type: "cutPiece"; piece: PieceId; points: Point[] }
  /** Cut a piece along one of its internal lines, straight or curved. */
  | { type: "cutAlongLine"; line: InternalLineId }
  /** Move a dart (v2 ticket 29): it turns about its apex and opens at `at` mm along the outline from the first point. `share` below 1 leaves the rest in the old dart. */
  | { type: "moveDart"; piece: PieceId; dart: DartId; at: number; share: number }
  /** Cut a piece along lines and spread it (no lines: `count` even ones, `across` the grain, `flip` which end stays closed). `amounts`: one for all lines or one each, degrees, or mm when `parallel`. */
  | { type: "slashSpread"; piece: PieceId; lines: Point[]; count: number; across: boolean; flip: boolean; amounts: number[]; parallel: boolean; smooth: boolean }
  /** The darts of a front become a princess seam from `at` mm along the outline (shoulder or armhole) through the bust point; the piece is cut in two. */
  | { type: "princessSeam"; piece: PieceId; at: number; sideName?: string | null }
  /** A new piece from edges and inner lines (v2 ticket 30): their outline (`width` 0), or the band `width` mm beside them. `sew`: sew it to the edges it lies on. */
  | { type: "tracePiece"; parts: TracePart[]; width: number; sew: boolean; name: string }
  /** Round the corner at an outline point with a radius, mm. */
  | { type: "roundCorner"; point: PointId; radius: number; sewn: boolean }
  /** Join the two pieces of a seam into one: the edges fit within 1 mm. */
  | { type: "joinSeam"; seam: SeamId }
  /** Copies of the pieces with their marks, to the right of all pieces. */
  | { type: "duplicatePieces"; pieces: PieceId[] }
  /** Turn each piece about its middle, degrees clockwise on the screen; its grain turns with it. */
  | { type: "rotatePieces"; pieces: PieceId[]; angle: number }
  /** Mirror each piece about its middle: "horizontal" left to right, "vertical" top to bottom. */
  | { type: "mirrorPieces"; pieces: PieceId[]; axis: "horizontal" | "vertical" }
  /** A dart on a straight outline segment (ticket 47): its middle `position` mm from the segment's start point, `width` mm between its legs, its apex `length` mm into the piece, turned `angle` degrees from square to the edge (positive toward the segment's end). One undo step. */
  | { type: "addDart"; segment: PointId; position: number; width: number; length: number; angle: number }
  /** New numbers for a dart (`position` from the start of its edge: the outline point before the dart). A drag along its edge sends it in a gesture. */
  | { type: "setDart"; dart: DartId; position: number; width: number; length: number; angle: number }
  /** A pleat on a straight outline segment (ticket 47): its middle `position` mm from the segment's start point, `depth` mm between its fold lines, the fold lines `length` mm into the piece. `reverse`: a knife pleat folds toward the segment's start, a box pleat is inverted. One undo step. */
  | { type: "addPleat"; segment: PointId; position: number; kind: PleatKind; depth: number; length: number; reverse?: boolean }
  /** New numbers for a pleat (`position` from the start of its edge). Another kind gets new points. */
  | { type: "setPleat"; pleat: PleatId; position: number; kind: PleatKind; depth: number; length: number; reverse?: boolean }
  /** Delete darts and pleats: each dart closes, each edge is one segment again. One undo step for all of them. */
  | { type: "deleteDartsAndPleats"; darts?: DartId[]; pleats?: PleatId[] }
  /** The target edge length of the pieces' meshes, mm (5 to 100). One undo step. */
  | { type: "setMeshEdgeLength"; pieces: PieceId[]; length: number }
  /** Put pieces on an arrangement point of the avatar (ticket 14; point null: each on the point its name suggests). A placed piece keeps its offset, rotation and flip; its shift goes back to 0. */
  | { type: "placePieces"; pieces: PieceId[]; point?: string | null }
  /** Give one piece a placement (a 3D drag sends it in a gesture). See Placement (viewport_pieces.rs). */
  | { type: "setPlacement"; piece: PieceId; placement: Placement }
  /** Take pieces off the avatar ("Remove from avatar"). */
  | { type: "unplacePieces"; pieces: PieceId[] }
  | { type: "setMannequin"; mannequin: Mannequin }
  /** Keep a named body in the project (v2 ticket 02); a body of the same name is replaced. One undo step. */
  | { type: "saveBody"; name: string; measurements: Mannequin }
  /** Delete a body the project keeps. One undo step. */
  | { type: "deleteBody"; name: string }
  /** Put pieces on a layer (ticket 46; 0 to 9): where pieces of the cloth overlap, a piece of a higher layer stays outside one of a lower layer. One undo step. */
  | { type: "setPieceLayer"; pieces: PieceId[]; layer: number }
  | { type: "setClothCollision"; on: boolean }
  /** The interfacing of whole pieces (v2 ticket 27), or null: none. One undo step. */
  | { type: "setInterfacing"; pieces: PieceId[]; weight?: Weight | null }
  /** An interfaced strip `width` mm (5 to 300) wide along an outline segment (by its start point), or (weight null) none. One undo step. */
  | { type: "setEdgeInterfacing"; segment: PointId; width?: number; weight?: Weight | null }
  /** Add a design from a built-in template (v2 ticket 01; designTemplates()): its pieces and seams, placed on the avatar, with the template's fabric, drafted for `size` with `options` (the others: their defaults). The mannequin gets the size's measurements. One undo step. */
  | { type: "addDesign"; template: string; size: DesignSize; options?: Record<string, OptionValue>; names: DesignNames }
  /** Put a design on screen (v2 ticket 12): the 3D view, the cloth, the pattern view, the toolbar, the panels and the exports have this design. Not an undo step. */
  | { type: "showDesign"; design: DesignId }
  /** Copy a design after it (its pieces, seams, trims, logos, colorways and recipe) and show the copy. One undo step. */
  | { type: "duplicateDesign"; design: DesignId }
  | { type: "renameDesign"; design: DesignId; name: string }
  /** Move a design to the place `to` (0: the first). One undo step. */
  | { type: "moveDesign"; design: DesignId; to: number }
  /** Delete a design with all that is its own. One undo step. */
  | { type: "deleteDesign"; design: DesignId }
  /** Which two designs are worn together, from inside to outside, or none. One undo step. */
  | { type: "setOutfit"; designs: DesignId[] }
  /** Draft a design for another size: its pieces and seams are made again; the mannequin gets the size. One undo step. */
  | { type: "setDesignSize"; design: DesignId; size: DesignSize; names?: Record<string, string> }
  /** Set one option of a design (value null: the default): its pieces and seams are made again. One undo step. */
  | { type: "setDesignOption"; design: DesignId; option: string; value?: OptionValue | null; names?: Record<string, string> }
  /** Put a detail on an attach point of a design (v2 ticket 05; designDetails()): `detail` (an id) goes to `attach` (a kind: "neckline", "armhole") instead of the one there; null takes the detail off. The new detail has its options' defaults. The design's pieces and seams are made again; new pieces are named by `names` (a template key to a name in the language of the user). One undo step. */
  | { type: "setDesignDetail"; design: DesignId; attach: string; detail?: string | null; names?: Record<string, string> }
  /** Give a design a lining `shorter` mm (0 to 200) above its hem, change it, or (null) take it away (v2 ticket 27). The new pieces are named by `names`, a new fabric by `fabricName`. One undo step. */
  | { type: "setDesignLining"; design: DesignId; shorter?: number | null; names?: Record<string, string>; fabricName?: string }
  /** Set one option of the detail on an attach point of a design (value null: its default). One undo step. */
  | { type: "setDetailOption"; design: DesignId; attach: string; option: string; value?: OptionValue | null }
  /** The seam allowance of pieces, mm (ticket 07; 0 to 100, 0: none). One undo step. */
  | { type: "setAllowance"; pieces: PieceId[]; width: number }
  /** Give outline segments (by their start points) a seam allowance of their own, mm, or (width null) their piece's again. One undo step. */
  | { type: "setSegmentAllowance"; segments: PointId[]; width?: number | null }
  /** v2 ticket 37: an elastic on outline segments and internal lines, cut to `ratio` (0.6 to 1) of each edge's length; absent, null or 1 takes it off. One undo step. */
  | { type: "setElastic"; segments?: PointId[]; lines?: InternalLineId[]; ratio?: number | null }
  /** Add a fabric to the project (ticket 18): a copy of the library preset `preset` (its key, see fabricPresets()) named `name` (the preset's name in the language of the user; "name 2" if a fabric has it), put on `pieces`. One undo step. */
  | { type: "addFabric"; preset: string; name: string; pieces?: PieceId[] }
  /** Put a fabric of the project on pieces (null: the default fabric). One undo step. */
  | { type: "setPieceFabric"; pieces: PieceId[]; fabric?: FabricId | null }
  /** Give a fabric a name, a color (#rrggbb) and physical properties. One undo step. */
  | { type: "editFabric"; fabric: FabricId; name: string; color: string; properties: FabricProperties }
  /** Choose the stitched pattern of a quilted fabric (v2 ticket 36; cell size 20 to 200 mm). One undo step. */
  | { type: "setFabricQuilt"; fabric: FabricId; quilt: Quilt }
  /** Delete a fabric; its pieces get the default fabric. One undo step. */
  | { type: "deleteFabric"; fabric: FabricId }
  /** Add a fabric from the user's measurements (ticket 26), put on `pieces`. The values come from the measurements (see measureFabric()), the color from the fabric type. The fabric keeps the measurements. One undo step. */
  | { type: "addMeasuredFabric"; name: string; measurements: FabricMeasurements; thickness: number; friction: number; pieces?: PieceId[] }
  /** Add an image (v2 ticket 11): a PNG or JPEG file (imageLimits()). `usage`: only add it ("none", the default), make a print of it on `pieces` ("print"), or a logo of it on each of `pieces` ("logo"). One undo step. */
  | { type: "addImage"; name: string; bytes: Uint8Array; usage?: "none" | "print" | "logo"; pieces?: PieceId[] }
  /** Delete an image with its prints (their pieces get no print) and logos. */
  | { type: "deleteImage"; image: ImageId }
  /** Make a print of an image and put it on `pieces`. */
  | { type: "addPrint"; image: ImageId; pieces?: PieceId[] }
  /** A print's name, repeat width (mm), angle from the grain (degrees, clockwise) and offset (mm: x along the weft, y along the warp). Ranges: imageLimits(). */
  | { type: "editPrint"; print: PrintId; name: string; repeat: number; angle: number; offset: Point }
  /** Put a print on pieces (null: no print). */
  | { type: "setPiecePrint"; pieces: PieceId[]; print?: PrintId | null }
  | { type: "deletePrint"; print: PrintId }
  /** Put a logo of an image on each of `pieces`. */
  | { type: "addLogo"; image: ImageId; pieces: PieceId[] }
  /** A logo's place (mm from the top middle of its piece's bounding box: x right, y down), width (mm) and angle (degrees, clockwise). */
  | { type: "setLogo"; logo: LogoId; x: number; y: number; width: number; angle: number }
  | { type: "deleteLogos"; logos: LogoId[] }
  /** Add a colorway, a copy of the pieces' look, active (the first time, the current look is also colorway 1). `name`: the default name without a number ("Colorway"). */
  | { type: "addColorway"; name: string }
  | { type: "renameColorway"; colorway: ColorwayId; name: string }
  /** Make a colorway active: the pieces get its fabrics and prints. */
  | { type: "setColorway"; colorway: ColorwayId }
  /** Delete a colorway; if it is active, its neighbor becomes active. */
  | { type: "deleteColorway"; colorway: ColorwayId }
  /** Add a trim on edges of pieces (v2 ticket 17): buttons, a zipper or topstitch. color null: the color that goes with the fabric. A trim does not detach a design. One undo step. */
  | { type: "addTrim"; places: EdgeSpan[]; spec: TrimSpec; color?: string | null }
  /** New values and a color for a trim (its kind stays). One undo step. */
  | { type: "setTrim"; trim: TrimId; spec: TrimSpec; color?: string | null }
  /** Delete trims; one that the design's template declares stays off. */
  | { type: "deleteTrims"; trims: TrimId[] }
  /** Turn a trim that the design's template or details declare (`key`) on or off. */
  | { type: "setDesignTrim"; design: DesignId; key: string; on: boolean }
  /** The sizes of the pattern on screen, smallest first, and the one the pieces are drawn in (v2 ticket 33). `from`: the place of the size in the table before, for its steps. */
  | { type: "setSizes"; sizes: { name: string; from?: number | null }[]; base: number }
  /** The step of points, mm. Without `row`: `step` for each size, counted from the base. With `row` r: from size r to size r + 1. */
  | { type: "setSteps"; points: PointId[]; x?: number | null; y?: number | null; row?: number | null }
  /** Drag points in the size `size`. `all`: each size moves with it, by equal steps. */
  | { type: "moveSizePoints"; points: PointId[]; size: number; delta: Point; all: boolean }
  | { type: "copySteps"; from: PointId; to: PointId[]; flipX: boolean; flipY: boolean }
  | { type: "copyPieceSteps"; from: PieceId; to: PieceId; flipX: boolean; flipY: boolean }
  /** The size on the avatar. */
  | { type: "showSize"; size: number }
  /** The design leaves its template and takes the template's sizes. */
  | { type: "gradeByHand" }
  /** A drag: the next edits are live, and commitGesture makes them one undo step. cancelGesture puts the project back. */
  | { type: "beginGesture" }
  | { type: "commitGesture" }
  | { type: "cancelGesture" }
  | { type: "undo" }
  | { type: "redo" };

/** A read-only copy of the engine state after a command. See toile_engine::Snapshot. */
export interface Snapshot {
  /** Increases by one for each command that changes the state. */
  revision: number;
  /** The open project, or null before the first newProject. */
  project: ProjectSnapshot | null;
  /** What undo reverts, a message key of the app's catalogs ("undo.addPiece", ticket 39), or null if there is nothing to undo. */
  undo: string | null;
  /** What redo does again (a message key), or null if there is nothing to redo. */
  redo: string | null;
}

export interface ProjectSnapshot {
  name: string;
  pieceCount: number;
  /** In drawing order: the last piece is on top. */
  pieces: PieceSnapshot[];
  /** In the order they were made. See SeamSnapshot (pattern_sew.rs). */
  seams: SeamSnapshot[];
  /** The fabrics of the project (ticket 18), in the order they were added. */
  fabrics: FabricSnapshot[];
  /** The mannequin's measurements (ticket 44). */
  mannequin: Mannequin;
  /** Whether the cloth collides with itself and its other pieces (ticket 46; on by default). */
  clothCollision: boolean;
  /** The designs (v2 ticket 01), in the order they were made. */
  designs: DesignSnapshot[];
  /** The designs worn together, from inside to outside: two, or none (v2 ticket 34). */
  outfit: DesignId[];
  /** The bodies the project keeps (v2 ticket 02), in the order saved. */
  bodies: SavedBody[];
  /** The uploaded images (v2 ticket 11), in the order they were added, and their size together, bytes. */
  images: ImageSnapshot[];
  imageBytes: number;
  /** The prints and logos (v2 ticket 11), in the order they were added. */
  prints: PrintSnapshot[];
  logos: LogoSnapshot[];
  /** The colorways (v2 ticket 11): none, or one is active. */
  colorways: ColorwaySnapshot[];
  /** The trims (v2 ticket 17), in the order they were made. */
  trims: TrimSnapshot[];
  /** The size table of the pattern on screen (v2 ticket 33), or absent for a design that follows its template. */
  grading?: {
    /** Empty: no table yet. */
    sizes: string[];
    /** The size the pieces are drawn in, and the size on the avatar. */
    base: number;
    shown: number;
    /** The sewn edges that do not fit in a size: side A minus side B, mm. */
    gaps: { seam: SeamId; size: number; mm: number }[];
  };
}

/** The values of a trim (v2 ticket 17), mm. */
export type TrimSpec =
  /** A row of round buttons: `size` across, from `first` to `last` mm from the ends of each edge, `offset` mm into the piece. */
  | { kind: "buttons"; size: number; row: { count: number } | { spacing: number }; first: number; last: number; offset: number }
  /** A zipper from the top of each edge, `length` mm down (or the whole edge if it is shorter). */
  | { kind: "zip"; length: number; invisible: boolean }
  /** One or two rows of stitches, the first `offset` mm into the piece. */
  | { kind: "topstitch"; offset: number; rows: number };

/** A trim of the project (v2 ticket 17). */
export interface TrimSnapshot {
  id: TrimId;
  spec: TrimSpec;
  /** The color the user set, or null. */
  color: string | null;
  /** The color it shows. */
  shownColor: string;
  /** The key that the design's template gives it, or null for a trim the user added. */
  key: string | null;
  pieces: PieceId[];
  /** Buttons: how many; zipper: how many; topstitch: rows. */
  count: number;
}

/** An uploaded image (v2 ticket 11). Its file: Engine.imageBytes(id). */
export interface ImageSnapshot {
  id: ImageId;
  name: string;
  format: "png" | "jpeg";
  /** Px. */
  width: number;
  height: number;
  /** The size of the file. */
  bytes: number;
  /** The prints and logos that show it. */
  prints: PrintId[];
  logos: LogoId[];
}

/** A print (v2 ticket 11): an image that repeats along the grain. */
export interface PrintSnapshot {
  id: PrintId;
  name: string;
  image: ImageId;
  /** The width and height of one repeat, mm (the height keeps the image's proportions). */
  repeat: number;
  repeatHeight: number;
  /** Degrees from the grain, clockwise, in (-180, 180]. */
  angle: number;
  /** Mm: x along the weft, y along the warp. */
  offset: Point;
  /** The pieces that have it, in drawing order. */
  pieces: PieceId[];
}

/** A logo on a piece (v2 ticket 11). */
export interface LogoSnapshot {
  id: LogoId;
  piece: PieceId;
  image: ImageId;
  /** Its middle, mm right of (x) and below (y) the top middle of the piece's bounding box. */
  x: number;
  y: number;
  /** Mm; the height keeps the image's proportions. */
  width: number;
  height: number;
  /** Degrees, clockwise, in (-180, 180]. */
  angle: number;
}

/** A colorway (v2 ticket 11): a fabric and a print for each piece. */
export interface ColorwaySnapshot {
  id: ColorwayId;
  name: string;
  active: boolean;
  pieces: { piece: PieceId; fabric?: FabricId; print?: PrintId }[];
}

/** The limits of images, prints and logos (v2 ticket 11): imageLimits(). Sizes in bytes, lengths in mm. */
export interface ImageLimits {
  maxImageBytes: number;
  maxProjectBytes: number;
  maxSide: number;
  repeat: [number, number];
  offset: [number, number];
  logoWidth: [number, number];
  logoPosition: [number, number];
}

/** The kind of body (v2 tickets 02 and 16). The male body has no under-bust (its value is not a measurement). */
export type BodyKind = "female" | "male";

/** The name of a measurement of the body. */
export type MeasurementName = "height" | "bust" | "waist" | "hip" | "neck" | "shoulder" | "backLength" | "armLength" | "underBust" | "upperArm" | "thigh" | "crotchHeight";

/** The mannequin's measurements, cm (ticket 44, v2 tickets 01 and 02; toile_avatar::Measurements): the main ones (height, bust, waist, hip) and the details. The body follows all of them. Ranges: mannequinRanges(); for one body: bodyRanges(). */
export interface Mannequin {
  /** Missing in a command: female. */
  kind?: BodyKind;
  height: number;
  bust: number;
  waist: number;
  hip: number;
  /** Around the base of the neck. */
  neck: number;
  /** Straight across the back from one shoulder point to the other. */
  shoulder: number;
  /** Down the back from the base of the neck to the waist. */
  backLength: number;
  /** From the shoulder point over the elbow to the wrist. */
  armLength: number;
  /** Around the chest just under the bust (v2 ticket 02). */
  underBust: number;
  /** Around the upper arm, half way to the elbow. */
  upperArm: number;
  /** Around one thigh, just under the crotch. */
  thigh: number;
  /** From the crotch to the floor. */
  crotchHeight: number;
  /** The details that the user set: they stay when a main measurement changes (missing: none). */
  set?: MeasurementName[];
}

/** A body that the project keeps ("Save as my body", v2 ticket 02). */
export interface SavedBody {
  name: string;
  measurements: Mannequin;
}

/** A fabric of the project (ticket 18). */
export interface FabricSnapshot {
  id: FabricId;
  name: string;
  /** The library preset it was made from (see fabricPresets()), or null. */
  preset: string | null;
  /** sRGB #rrggbb: the color of its pieces in the 3D view. */
  color: string;
  properties: FabricProperties;
  /** What the user measured to make it (ticket 26), or null. */
  measurements: FabricMeasurements | null;
  /** A quilted fabric's pattern (the default one until chosen), or null. */
  quilt: Quilt | null;
  /** The pieces that have this fabric, in drawing order. */
  pieces: PieceId[];
}

/** One piece. Lengths in mm, area in mm². The sizes are of the full piece, also for a folded piece (ticket 09); its points and segments are the drawn half. */
/** An edge or an inner line with an elastic (v2 ticket 37). */
export interface ElasticSnapshot {
  /** The outline segment by its start point, or null for an internal line. */
  segment: PointId | null;
  line: InternalLineId | null;
  /** The elastic's length as a share of the edge's. */
  ratio: number;
  /** The length of the edge on the drawn piece, mm. */
  length: number;
}

export interface PieceSnapshot {
  id: PieceId;
  name: string;
  pointCount: number;
  /** The size of the bounding box. */
  width: number;
  height: number;
  area: number;
  /** The length of the outline. */
  perimeter: number;
  /** The outline points, in outline order, mm. */
  points: PointSnapshot[];
  /** The outline segments: segment i goes from points[i] to points[i + 1] (the last one to the first point). */
  segments: SegmentSnapshot[];
  /** The internal lines (ticket 08), in drawing order. */
  internalLines: InternalLineSnapshot[];
  /** The notches, in the order they were added. */
  notches: NotchSnapshot[];
  grainline: GrainlineSnapshot;
  /** The target edge length of the piece's mesh, mm (saved in the file). */
  meshEdgeLength: number;
  /** The longest mesh edge length with which the piece drapes as it should, mm: the limit of its fabric (meshEdgeLimit of its project fabric, else of the default fabric; the inspector warns above it). Not saved. */
  meshEdgeLimit: number;
  /** Where the piece is on the avatar (ticket 14), or null: not in the 3D view. */
  placement: Placement | null;
  /** The fold line (ticket 09): an outline segment by its start point, or null. */
  fold: PointId | null;
  /** The seam allowance (ticket 07): widths, and why there is no cutting line. */
  allowance: AllowanceSnapshot;
  /** The elastics of its edges and lines (v2 ticket 37); absent: none. */
  elastics?: ElasticSnapshot[];
  /** The fabric of the piece (ticket 18), or null: the default fabric (defaultFabricPreset()). */
  fabric: FabricId | null;
  /** The darts and pleats (ticket 47), in the order they were added. */
  darts: DartSnapshot[];
  pleats: PleatSnapshot[];
  /** Its layer in the cloth (ticket 46): 0 to 9, 0 by default. */
  layer: number;
  /** The interfacing of the whole piece (v2 ticket 27), and strips along its edges. */
  interfacing?: Weight;
  interfacedEdges?: InterfacedEdge[];
  /** The interfacing is the template's, and the 3D view does not show it. */
  interfacingNotDraped?: boolean;
  /** The piece is the lining of the one it names in `tracedFrom`. */
  lining?: boolean;
  /** Its print (v2 ticket 11), or null. */
  print: PrintId | null;
  /** The pieces that this one was traced from (v2 ticket 30); it does not follow them. */
  tracedFrom?: string[];
}

export type Weight = "light" | "medium" | "firm";

/** An interfaced strip (v2 ticket 27): from the outline point `from` to `to`, `width` mm into the piece. */
export interface InterfacedEdge {
  from: PointId;
  to: PointId;
  width: number;
  weight: Weight;
  /** The template's strip that the 3D view does not show. */
  notDraped?: boolean;
}

/** A dart (ticket 47): three outline points in a row (its legs meet at the apex) and its numbers, mm and degrees. Its edge runs from the outline point before the dart to the point after it. */
export interface DartSnapshot {
  id: DartId;
  piece: PieceId;
  /** The length of its edge line. */
  edgeLength: number;
  /** From the start of its edge along it to the middle of the dart. */
  position: number;
  /** Between the legs on the edge. */
  width: number;
  /** From the middle on the edge to the apex. */
  length: number;
  /** The turn of the apex from square to the edge, degrees (positive toward the edge's end). */
  angle: number;
}

/** A pleat (ticket 47): outline points on an edge and its numbers, mm. Its edge runs from the outline point before its points to the point after them. */
export interface PleatSnapshot {
  id: PleatId;
  piece: PieceId;
  kind: PleatKind;
  /** A knife pleat folds toward the start of its edge; a box pleat is inverted. */
  reverse: boolean;
  points: PointId[];
  edgeLength: number;
  /** From the start of its edge along it to the middle of the pleat. */
  position: number;
  /** Between two fold lines. */
  depth: number;
  /** The length of the fold lines as given (inside the piece they can be shorter). */
  length: number;
  /** Its fold lines go to the hem, whatever `length` says (v2 ticket 24). */
  pressed: boolean;
}

/** An open path of its own points inside the piece. Its points and segments have the shape of the outline's. */
export interface InternalLineSnapshot {
  id: InternalLineId;
  points: PointSnapshot[];
  /** Segment i goes from points[i] to points[i + 1]. */
  segments: SegmentSnapshot[];
  /** The arc length, mm. */
  length: number;
  /** Degrees, -180 to 180 (see setFoldAngle); 0 is flat. */
  foldAngle: number;
}

export interface NotchSnapshot {
  id: NotchId;
  /** The outline segment, by its start point. */
  segment: PointId;
  /** The fraction of the segment's arc length from its start point, 0 to 1 (what the file keeps). */
  fraction: number;
  /** The arc length from the segment's start point, mm. */
  distance: number;
  /** The position on the outline, mm. */
  x: number;
  y: number;
}

export interface GrainlineSnapshot {
  /** Degrees in (-90, 90]: 0 is along the pattern's y axis (the warp vertical), a positive angle turns clockwise on the screen. */
  angle: number;
  /** Where the canvas draws it, mm. */
  center: Point;
  length: number;
  /** True if it is at the center of the piece (not drawn with the Grainline tool). */
  automatic: boolean;
}

export interface PointSnapshot {
  id: PointId;
  x: number;
  y: number;
}

export interface SegmentSnapshot {
  /** The segment's ID: its start point. */
  start: PointId;
  end: PointId;
  kind: SegmentKind;
  /** The handles of a curve, mm (null for a line): ctrl1 belongs to the start point, ctrl2 to the end point. */
  ctrl1: Point | null;
  ctrl2: Point | null;
  /** The arc length, mm. */
  length: number;
}

/** The 2D view (UI state, not a command). Returned by PatternCanvas.view(). */
export interface ViewSnapshot {
  /** 1 is 100 %: the pattern at its real size in CSS units (96 CSS px per inch). */
  zoom: number;
  /** CSS pixels per millimetre. */
  scale: number;
  /** Where the pattern origin (0, 0) is, in CSS px from the top-left corner of the canvas. x is right, y is down. */
  originX: number;
  originY: number;
  /** The canvas content box, CSS px. */
  width: number;
  height: number;
  /** The canvas backing store, device px. */
  pixelWidth: number;
  pixelHeight: number;
  /** The minor grid step at this zoom, mm: points snap to it. */
  gridStep: number;
}

export type Theme = "dark" | "light";
"#;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    pub(crate) fn console_error(message: &str);
}

/// Writes Rust panics to the browser console. Without this, a panic shows only as
/// "unreachable executed".
#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| console_error(&info.to_string())));
}

/// One Toile engine. `new Engine()` in JavaScript.
#[wasm_bindgen]
#[derive(Default)]
pub struct Engine {
    /// Shared with the canvases, which read it when they draw. All of this runs on the main
    /// thread and no call keeps a borrow, so the borrows never overlap.
    pub(crate) core: Rc<RefCell<toile_engine::Engine>>,
    /// The meshes of the pieces (derived data, see `meshes.rs`), shared with the canvases.
    pub(crate) meshes: SharedMeshes,
    /// The drape of each design (v2 ticket 12, `drapes.rs`), shared with the canvases.
    pub(crate) drapes: drapes::SharedDrapes,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine::default()
    }

    /// The current state.
    #[wasm_bindgen(unchecked_return_type = "Snapshot")]
    pub fn snapshot(&self) -> Result<JsValue, JsError> {
        to_js(&self.core.borrow().snapshot())
    }

    /// Applies one command and returns the snapshot after it. Throws an `Error` if the
    /// value is not a valid command or the engine refuses it; then the state does not change. A
    /// refusal has the message for the user as `key` and `values` (ticket 39, the app's catalogs).
    #[wasm_bindgen(unchecked_return_type = "Snapshot")]
    pub fn dispatch(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Command")] command: JsValue,
    ) -> Result<JsValue, JsValue> {
        let command: Command = serde_wasm_bindgen::from_value(command)
            .map_err(|e| JsError::new(&format!("The engine cannot read the command: {e}")))?;
        // Another project: its designs have no drape yet (v2 ticket 12).
        let replaces = matches!(command, Command::NewProject { .. });
        let snapshot = self
            .core
            .borrow_mut()
            .apply(command)
            .map_err(|e| message_error(&e.message()))?;
        if replaces {
            self.drapes.borrow_mut().clear();
        }
        Ok(to_js(&snapshot)?)
    }
}

#[wasm_bindgen]
impl Engine {
    /// How many seams the last command, a join, could not keep (v2 ticket 28).
    #[wasm_bindgen(js_name = lostSeams)]
    pub fn lost_seams(&self) -> usize {
        self.core.borrow().lost_seams()
    }

    /// The step of a point in each size of its garment (v2 ticket 33), mm from its place in the
    /// base size, or `undefined` without a size table.
    #[wasm_bindgen(js_name = stepsOf, unchecked_return_type = "Point[] | null")]
    pub fn steps_of(&self, point: f64) -> Result<JsValue, JsError> {
        to_js(&(self.core.borrow()).steps_of(toile_engine::PointId(point as u64)))
    }

    /// The file of an image of the project (v2 ticket 11), as it is (PNG or JPEG), or `undefined`.
    #[wasm_bindgen(js_name = imageBytes)]
    pub fn image_bytes(&self, id: f64) -> Option<Vec<u8>> {
        let core = self.core.borrow();
        let image = core.image(toile_engine::ImageId(id as u64))?;
        Some(image.data.as_slice().to_vec())
    }
}

/// The limits of images, prints and logos (v2 ticket 11).
#[wasm_bindgen(js_name = imageLimits, unchecked_return_type = "ImageLimits")]
pub fn image_limits() -> Result<JsValue, JsError> {
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Limits {
        max_image_bytes: usize,
        max_project_bytes: usize,
        max_side: u32,
        repeat: (f64, f64),
        offset: (f64, f64),
        logo_width: (f64, f64),
        logo_position: (f64, f64),
    }
    to_js(&Limits {
        max_image_bytes: toile_engine::MAX_IMAGE_BYTES,
        max_project_bytes: toile_engine::MAX_PROJECT_IMAGE_BYTES,
        max_side: toile_engine::MAX_IMAGE_SIDE,
        repeat: toile_engine::REPEAT_RANGE,
        offset: toile_engine::OFFSET_RANGE,
        logo_width: toile_engine::LOGO_WIDTH_RANGE,
        logo_position: toile_engine::LOGO_POSITION_RANGE,
    })
}

/// An `Error` with a message for the user (ticket 39): `key` and `values` for the app's catalogs;
/// its `message` is the key and the values, for the console.
pub(crate) fn message_error(message: &toile_engine::Message) -> JsValue {
    let error = js_sys::Error::new(&message.to_string());
    let _ = js_sys::Reflect::set(&error, &"key".into(), &message.key.into());
    if let Ok(values) = to_js(&message.values) {
        let _ = js_sys::Reflect::set(&error, &"values".into(), &values);
    }
    error.into()
}

/// The narrowest and the widest strip of interfacing, mm, and the most that a lining is shorter
/// than its garment, mm.
#[wasm_bindgen(js_name = stripWidths)]
pub fn strip_widths() -> Vec<f64> {
    vec![toile_engine::MIN_STRIP_WIDTH, toile_engine::MAX_STRIP_WIDTH]
}

#[wasm_bindgen(js_name = maxLiningShorter)]
pub fn max_lining_shorter() -> f64 {
    toile_engine::MAX_SHORTER
}

/// The highest layer of a piece (ticket 46, `toile_engine::MAX_LAYER`).
#[wasm_bindgen(js_name = maxLayer)]
pub fn max_layer() -> u32 {
    toile_engine::MAX_LAYER
}

/// Every key of the app's catalogs that the engine gives (ticket 39): the messages (the mesher's
/// too), the undo labels, the names of values in a sentence, and the texts of the fabric presets
/// and types, and the names of the avatar's placement points. The
/// app's tests check that both catalogs have each of them.
#[wasm_bindgen(js_name = messageKeys)]
pub fn message_keys() -> Vec<String> {
    toile_engine::message::keys()
        .into_iter()
        .chain(toile_mesher::MESSAGE_KEYS.iter().copied())
        .chain(simulation::MESSAGE_KEYS.iter().copied())
        .map(str::to_owned)
        .chain(toile_engine::message::data_keys())
        .chain(
            toile_avatar::arrange::KEYS
                .iter()
                .map(|key| format!("placementPoint.{key}")),
        )
        .collect()
}

pub(crate) fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsError> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|e| JsError::new(&e.to_string()))
}
