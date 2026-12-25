//! Piece meshes for JavaScript (ticket 11). The meshes live here, in Rust, next to the engine
//! ([`Meshes`], shared by `Rc` with the canvases): the 2D overlay draws them, and the 3D view and
//! the simulation (tickets 13, 14) read them without a copy through JavaScript.
//!
//! The meshing itself runs in the mesh worker (app/src/mesh), in its own instance of this wasm
//! module: the main thread takes jobs with `engine.meshJobs(limit)`, the worker runs
//! `meshPiece(job.input)`, and the main thread hands the bytes back with
//! `engine.acceptMesh(job.id, bytes)` (or `failMesh` with the error message).

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Float64Array, Object, Reflect};
use serde::Serialize;
use toile_mesher::{Mesh, MeshCache, MeshError, MeshInput, MeshState, SeamCounts};
use toile_render::{StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::{Engine, to_js};

#[wasm_bindgen(typescript_custom_section)]
const MESH_PROTOCOL: &'static str = r#"
/** One piece to mesh: run meshPiece(input) in the mesh worker, then give the bytes to Engine.acceptMesh(id, bytes), or the key of the error message to Engine.failMesh(id, key). */
export interface MeshJob {
  id: number;
  piece: PieceId;
  /** The piece's outline, internal lines and mesh edge length, as numbers (toile_mesher::MeshInput). */
  input: Float64Array;
}

/** "ready": the mesh is made from the current geometry. "meshing": the geometry changed since (a job is out or due). "failed": the current geometry cannot be meshed. */
export type MeshState = "ready" | "meshing" | "failed";

export interface PieceMeshStatus {
  piece: PieceId;
  state: MeshState;
  /** The counts of the last mesh (0 if there is none). */
  vertices: number;
  triangles: number;
  /** Why the current geometry has no mesh, for the user: a key of the app's catalogs (ticket 39: "mesh.outlineCrosses"). */
  error: string | null;
}

/** The meshes of the open project. Returned by Engine.meshStatus(). */
export interface MeshStatus {
  /** True while a piece's mesh is out of date. */
  meshing: boolean;
  /** Changes when a mesh or an error is stored. */
  version: number;
  /** In piece order. */
  pieces: PieceMeshStatus[];
}
"#;

/// The mesh cache of one engine, and the engine revision it last read the pieces at.
#[derive(Debug, Default)]
pub struct Meshes {
    pub cache: MeshCache,
    synced: Option<u64>,
    /// The seams' edge counts (ticket 19): a seam keeps its count while the pattern is edited,
    /// so an edit re-meshes only the edited piece.
    seam_counts: SeamCounts,
    /// Coarse meshes (v2 ticket 04): while a slider moves, the pieces mesh at twice their edge
    /// length, so the cloth that follows the slider has about a quarter of the vertices.
    coarse: bool,
}

/// The mesh edge length of coarse meshes: this times the piece's (v2 ticket 04).
pub const COARSE_SCALE: f64 = 2.0;

/// Shared by the engine and its canvases (main thread only).
pub type SharedMeshes = Rc<RefCell<Meshes>>;

impl Meshes {
    /// Gives the cache the current input of every piece, if the project changed since the last
    /// call. Cheap when nothing changed.
    pub fn sync(&mut self, engine: &toile_engine::Engine) {
        if self.synced == Some(engine.revision()) {
            return;
        }
        self.synced = Some(engine.revision());
        // With the edge counts of the seams (ticket 16): both sides of a seam get the same; a
        // seam keeps its count within limits (ticket 19).
        let scale = if self.coarse { COARSE_SCALE } else { 1.0 };
        self.cache.update(toile_mesher::mesh_inputs_scaled(
            // The pieces in the size on the avatar (v2 ticket 33).
            engine.sized(),
            &mut self.seam_counts,
            scale,
        ));
    }

    /// Coarse meshes on or off (see `coarse`): the next sync gives every piece its new input.
    pub fn set_coarse(&mut self, coarse: bool) {
        if self.coarse != coarse {
            self.coarse = coarse;
            self.synced = None;
        }
    }

    /// The edges of the last mesh of every piece (a piece whose meshing failed has none).
    pub fn draw(&self, strokes: &mut Strokes) {
        for (_, mesh) in self.cache.meshes() {
            draw_mesh(strokes, mesh);
        }
    }
}

fn draw_mesh(strokes: &mut Strokes, mesh: &Mesh) {
    for [a, b] in mesh.each_edge() {
        strokes.line(
            mesh.positions[a as usize],
            mesh.positions[b as usize],
            StrokeStyle::Mesh,
        );
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MeshStatus {
    meshing: bool,
    version: u64,
    pieces: Vec<PieceMeshStatus>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PieceMeshStatus {
    piece: toile_engine::PieceId,
    state: &'static str,
    vertices: usize,
    triangles: usize,
    error: Option<String>,
}

#[wasm_bindgen]
impl Engine {
    /// New mesh jobs for pieces whose mesh is out of date, so that at most `limit` jobs are out.
    /// A piece has at most one job out; when its result comes and the piece changed meanwhile, it
    /// gets a new job at the next call.
    #[wasm_bindgen(js_name = meshJobs, unchecked_return_type = "MeshJob[]")]
    pub fn mesh_jobs(&self, limit: u32) -> Result<Array, JsValue> {
        let engine = self.core.borrow();
        let mut meshes = self.meshes.borrow_mut();
        meshes.sync(&engine);
        let list = Array::new();
        for job in meshes.cache.jobs(limit as usize) {
            let object = Object::new();
            Reflect::set(&object, &"id".into(), &(job.id as f64).into())?;
            Reflect::set(&object, &"piece".into(), &(job.piece.0 as f64).into())?;
            let numbers = job.input.to_numbers();
            Reflect::set(
                &object,
                &"input".into(),
                &Float64Array::from(&numbers[..]).into(),
            )?;
            list.push(&object);
        }
        Ok(list)
    }

    /// Stores the mesh of job `id` (the bytes from `meshPiece`). Returns false if the job was
    /// cancelled or its piece is gone (the mesh is dropped). Throws if the bytes are damaged.
    #[wasm_bindgen(js_name = acceptMesh)]
    pub fn accept_mesh(&self, id: f64, bytes: &[u8]) -> Result<bool, JsError> {
        let mesh = Mesh::from_bytes(bytes)
            .map_err(|detail| JsError::new(&format!("The mesh is damaged: {detail}")))?;
        Ok(self.meshes.borrow_mut().cache.accept(id as u64, mesh))
    }

    /// Stores the error of job `id` (the key of a message for the user, ticket 39). Returns false
    /// if the job was cancelled or its piece is gone.
    #[wasm_bindgen(js_name = failMesh)]
    pub fn fail_mesh(&self, id: f64, message: String) -> bool {
        self.meshes.borrow_mut().cache.fail(id as u64, message)
    }

    /// Coarse meshes (v2 ticket 04): while a slider of the design editor moves, every piece is
    /// meshed at twice its mesh edge length (the cloth follows the slider with about a quarter of
    /// the vertices); off, the pieces are meshed at their own edge length again. Not saved, not
    /// undone. The next `meshJobs` gives the jobs.
    #[wasm_bindgen(js_name = setCoarseMeshes)]
    pub fn set_coarse_meshes(&self, coarse: bool) {
        self.meshes.borrow_mut().set_coarse(coarse);
    }

    /// Forgets the jobs that are out (the mesh worker stopped): their pieces get new jobs.
    #[wasm_bindgen(js_name = cancelMeshJobs)]
    pub fn cancel_mesh_jobs(&self) {
        self.meshes.borrow_mut().cache.cancel_all();
    }

    /// The mesh of each piece of the open project: its state and counts.
    #[wasm_bindgen(js_name = meshStatus, unchecked_return_type = "MeshStatus")]
    pub fn mesh_status(&self) -> Result<JsValue, JsError> {
        let engine = self.core.borrow();
        let mut meshes = self.meshes.borrow_mut();
        meshes.sync(&engine);
        let cache = &meshes.cache;
        to_js(&MeshStatus {
            meshing: cache.is_meshing(),
            version: cache.version(),
            pieces: cache
                .status()
                .into_iter()
                .map(|status| PieceMeshStatus {
                    piece: status.piece,
                    state: match status.state {
                        MeshState::Ready => "ready",
                        MeshState::Meshing => "meshing",
                        MeshState::Failed => "failed",
                    },
                    vertices: status.vertices,
                    triangles: status.triangles,
                    error: status.error,
                })
                .collect(),
        })
    }
}

/// Meshes one piece (in the mesh worker): `input` is a `MeshJob.input`, the result the bytes for
/// `Engine.acceptMesh`. Throws an `Error` if the piece cannot be meshed (its outline crosses
/// itself, it is too large for its edge length): its `key` is the message for the user (ticket
/// 39, the app's catalogs), its `message` is for the console.
#[wasm_bindgen(js_name = meshPiece)]
pub fn mesh_piece(input: &[f64]) -> Result<Vec<u8>, JsValue> {
    let error = |error: MeshError| {
        crate::message_error(
            &toile_engine::Message::new(error.key()).text("detail", error.to_string()),
        )
    };
    let input = MeshInput::from_numbers(input).map_err(|detail| error(MeshError::Input(detail)))?;
    let mesh = toile_mesher::mesh(&input).map_err(error)?;
    Ok(mesh.to_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use toile_engine::Command;
    use toile_engine::geometry::Point;

    #[test]
    fn the_cache_follows_the_project() {
        let mut engine = toile_engine::Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        let points = vec![
            Point::new(0.0, 0.0),
            Point::new(200.0, 0.0),
            Point::new(200.0, 100.0),
        ];
        engine
            .apply(Command::AddPiece {
                points,
                name: "Piece".into(),
            })
            .unwrap();
        let mut meshes = Meshes::default();
        meshes.sync(&engine);
        let jobs = meshes.cache.jobs(4);
        assert_eq!(jobs.len(), 1);
        let bytes = mesh_piece(&jobs[0].input.to_numbers()).unwrap();
        assert!(
            meshes
                .cache
                .accept(jobs[0].id, Mesh::from_bytes(&bytes).unwrap())
        );
        assert!(!meshes.cache.is_meshing());
        let mut instances = Vec::new();
        meshes.draw(&mut Strokes::new(&mut instances, 0.1));
        let edges = meshes.cache.meshes().next().unwrap().1.edges().len();
        assert_eq!(instances.len(), edges);

        // A new edge length: the piece is meshed again.
        let piece = engine.pieces().next().unwrap().id();
        engine
            .apply(Command::SetMeshEdgeLength {
                pieces: vec![piece],
                length: 10.0,
            })
            .unwrap();
        meshes.sync(&engine);
        assert!(meshes.cache.is_meshing());
        assert_eq!(meshes.cache.jobs(4).len(), 1);
    }

    #[test]
    fn coarse_meshes_have_twice_the_edge_length_until_they_are_off() {
        let mut engine = toile_engine::Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        let points = vec![
            Point::new(0.0, 0.0),
            Point::new(300.0, 0.0),
            Point::new(300.0, 200.0),
        ];
        engine
            .apply(Command::AddPiece {
                points,
                name: "Piece".into(),
            })
            .unwrap();
        let mut meshes = Meshes::default();
        let mesh_all = |meshes: &mut Meshes| {
            meshes.sync(&engine);
            let jobs = meshes.cache.jobs(4);
            assert_eq!(jobs.len(), 1);
            let bytes = mesh_piece(&jobs[0].input.to_numbers()).unwrap();
            let mesh = Mesh::from_bytes(&bytes).unwrap();
            let vertices = mesh.positions.len();
            assert!(meshes.cache.accept(jobs[0].id, mesh));
            (jobs[0].input.edge_length, vertices)
        };
        let (fine, fine_vertices) = mesh_all(&mut meshes);
        meshes.set_coarse(true);
        let (coarse, coarse_vertices) = mesh_all(&mut meshes);
        assert_eq!(coarse, fine * COARSE_SCALE);
        assert!(
            coarse_vertices * 3 < fine_vertices,
            "{coarse_vertices} of {fine_vertices}"
        );
        // On again changes nothing; off meshes at the piece's edge length again.
        meshes.set_coarse(true);
        meshes.sync(&engine);
        assert!(!meshes.cache.is_meshing());
        meshes.set_coarse(false);
        assert_eq!(mesh_all(&mut meshes), (fine, fine_vertices));
    }
}
