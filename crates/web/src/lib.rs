//! The bridge from JavaScript to the Toile engine (wasm-bindgen, `--target web`).
//!
//! JavaScript gives a `Command` as a plain object and gets a `Snapshot` back as a plain
//! object (serde-wasm-bindgen, JSON-compatible). The engine itself stays free of web code.
//!
//! This crate also owns the GPU: [`Gpu`] is the one WebGPU device of the app, and each canvas
//! ([`PatternCanvas`]) has its own surface on that device. A canvas reads the engine directly
//! (shared `Rc`), so the pattern never goes through JavaScript.

mod document;
mod gpu;
mod meshes;
mod pattern_canvas;
mod pattern_edit;
mod pattern_tools;
mod surface;
mod viewport_canvas;

use std::cell::RefCell;
use std::rc::Rc;

use serde::Serialize;
use toile_engine::Command;
use wasm_bindgen::prelude::*;

pub use gpu::Gpu;
pub use meshes::{Meshes, SharedMeshes};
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
export type Command =
  | { type: "newProject" }
  /** Name the open project (an undo step). Engine.load(bytes) opens a .toile file: it is not a command. */
  | { type: "renameProject"; name: string }
  /** A straight closed outline through the points, in order (3 or more; do not repeat the first). */
  | { type: "addPiece"; points: Point[] }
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
  /** The target edge length of the pieces' meshes, mm (5 to 100). One undo step. */
  | { type: "setMeshEdgeLength"; pieces: PieceId[]; length: number }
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
  /** What undo reverts ("Add piece"), or null if there is nothing to undo. */
  undo: string | null;
  /** What redo does again, or null if there is nothing to redo. */
  redo: string | null;
}

export interface ProjectSnapshot {
  name: string;
  pieceCount: number;
  /** In drawing order: the last piece is on top. */
  pieces: PieceSnapshot[];
}

/** One piece. Lengths in mm, area in mm². */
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
  /** The target edge length of the piece's mesh, mm (saved in the file). */
  meshEdgeLength: number;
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
    /// value is not a valid command or the engine refuses it (the message is for the user);
    /// then the state does not change.
    #[wasm_bindgen(unchecked_return_type = "Snapshot")]
    pub fn dispatch(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Command")] command: JsValue,
    ) -> Result<JsValue, JsError> {
        let command: Command = serde_wasm_bindgen::from_value(command)
            .map_err(|e| JsError::new(&format!("The engine cannot read the command: {e}")))?;
        let snapshot = self
            .core
            .borrow_mut()
            .apply(command)
            .map_err(|e| JsError::new(&e.to_string()))?;
        to_js(&snapshot)
    }
}

pub(crate) fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsError> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|e| JsError::new(&e.to_string()))
}
