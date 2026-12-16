//! The meshes of a project, kept next to the engine. Meshes are derived data: they are not in the
//! undo history and not in the file, and they are made again when the geometry changes.
//!
//! The cache does not mesh by itself. Its owner (the web engine) tells it the current input of
//! every piece ([`MeshCache::update`]), takes the jobs for pieces whose mesh is out of date
//! ([`MeshCache::jobs`]), runs them somewhere (the mesh worker; natively, [`crate::mesh`] on the
//! same thread) and hands the results back ([`MeshCache::accept`], [`MeshCache::fail`]).
//!
//! - A mesh is up to date when it was made from the piece's current input (same
//!   [`MeshInput::key`]).
//! - At most one job per piece is out at a time. A result whose piece changed meanwhile is kept
//!   (the overlay shows the last mesh while the next is made) and the piece gets a new job at the
//!   next [`MeshCache::jobs`]; so during a drag the mesh follows as fast as the worker goes, and
//!   once more for the final geometry.
//! - A result of a cancelled job, or of a piece that is gone, is dropped.

use std::collections::BTreeMap;
use std::sync::Arc;

use toile_engine::PieceId;

use crate::{Mesh, MeshInput};

/// One piece to mesh: run [`crate::mesh`] on `input`, then pass the result with `id` to
/// [`MeshCache::accept`] or [`MeshCache::fail`].
#[derive(Debug, Clone, PartialEq)]
pub struct MeshJob {
    pub id: u64,
    pub piece: PieceId,
    pub input: MeshInput,
}

/// Where the mesh of a piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshState {
    /// The mesh is made from the current geometry.
    Ready,
    /// The geometry changed since the last mesh (or there is none yet): a job is out or due.
    Meshing,
    /// The current geometry cannot be meshed; the status has the message.
    Failed,
}

/// The mesh status of one piece, for the status bar and the inspector.
#[derive(Debug, Clone, PartialEq)]
pub struct PieceMeshStatus {
    pub piece: PieceId,
    pub state: MeshState,
    /// The counts of the last mesh (0 if there is none).
    pub vertices: usize,
    pub triangles: usize,
    /// Why the current geometry has no mesh (for the user).
    pub error: Option<String>,
}

#[derive(Debug)]
struct Entry {
    /// The current input of the piece and its key.
    input: MeshInput,
    key: u64,
    /// The key of the last result (mesh or error), if any.
    result_key: Option<u64>,
    /// The last mesh, or the last error: never both.
    mesh: Option<Arc<Mesh>>,
    error: Option<String>,
    /// The job that is out for this piece, and the key it was made for.
    pending: Option<(u64, u64)>,
    /// Counts the meshes this piece had (ticket 19: the simulation state is mapped to a new mesh
    /// when this changes).
    generation: u64,
}

/// The meshes of the pieces of one project.
#[derive(Debug, Default)]
pub struct MeshCache {
    entries: BTreeMap<PieceId, Entry>,
    next_job: u64,
    version: u64,
}

impl MeshCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the current input of every piece. A piece that is not in the list is gone: its
    /// mesh is dropped, and a result for it will be dropped.
    pub fn update(&mut self, pieces: impl IntoIterator<Item = (PieceId, MeshInput)>) {
        let mut seen = Vec::new();
        for (piece, input) in pieces {
            let key = input.key();
            seen.push(piece);
            match self.entries.get_mut(&piece) {
                Some(entry) => {
                    if entry.key != key {
                        entry.key = key;
                        entry.input = input;
                    }
                }
                None => {
                    self.entries.insert(
                        piece,
                        Entry {
                            input,
                            key,
                            result_key: None,
                            mesh: None,
                            error: None,
                            pending: None,
                            generation: 0,
                        },
                    );
                }
            }
        }
        seen.sort_unstable();
        let before = self.entries.len();
        self.entries
            .retain(|piece, _| seen.binary_search(piece).is_ok());
        if self.entries.len() != before {
            self.version += 1;
        }
    }

    /// New jobs for pieces whose mesh is out of date and that have no job out, so that at most
    /// `max_in_flight` jobs are out in all.
    pub fn jobs(&mut self, max_in_flight: usize) -> Vec<MeshJob> {
        let mut free = max_in_flight.saturating_sub(self.in_flight());
        let mut jobs = Vec::new();
        for (&piece, entry) in &mut self.entries {
            if free == 0 {
                break;
            }
            if entry.pending.is_some() || entry.result_key == Some(entry.key) {
                continue;
            }
            self.next_job += 1;
            entry.pending = Some((self.next_job, entry.key));
            jobs.push(MeshJob {
                id: self.next_job,
                piece,
                input: entry.input.clone(),
            });
            free -= 1;
        }
        jobs
    }

    /// The number of jobs out.
    pub fn in_flight(&self) -> usize {
        self.entries
            .values()
            .filter(|e| e.pending.is_some())
            .count()
    }

    /// Stores the mesh of job `job`. False (and the mesh is dropped) if the job was cancelled or
    /// its piece is gone.
    pub fn accept(&mut self, job: u64, mesh: Mesh) -> bool {
        self.finish(job, Ok(Arc::new(mesh)))
    }

    /// Stores the error of job `job` (a message for the user). False if the job was cancelled or
    /// its piece is gone.
    pub fn fail(&mut self, job: u64, message: String) -> bool {
        self.finish(job, Err(message))
    }

    fn finish(&mut self, job: u64, result: Result<Arc<Mesh>, String>) -> bool {
        let Some(entry) = self
            .entries
            .values_mut()
            .find(|e| e.pending.is_some_and(|(id, _)| id == job))
        else {
            return false;
        };
        let (_, key) = entry.pending.take().expect("found by its pending job");
        entry.result_key = Some(key);
        match result {
            Ok(mesh) => {
                entry.mesh = Some(mesh);
                entry.error = None;
                entry.generation += 1;
            }
            Err(message) => {
                if entry.mesh.take().is_some() {
                    entry.generation += 1;
                }
                entry.error = Some(message);
            }
        }
        self.version += 1;
        true
    }

    /// Forgets every job that is out (the worker stopped): their pieces get new jobs.
    pub fn cancel_all(&mut self) {
        for entry in self.entries.values_mut() {
            entry.pending = None;
        }
    }

    /// The last mesh of a piece, even if its geometry changed since (the overlay draws it while
    /// the next one is made). None if the piece has none, or its last meshing failed.
    pub fn mesh(&self, piece: PieceId) -> Option<&Arc<Mesh>> {
        self.entries.get(&piece)?.mesh.as_ref()
    }

    /// The mesh of a piece if it is made from the piece's current geometry.
    pub fn current_mesh(&self, piece: PieceId) -> Option<&Arc<Mesh>> {
        let entry = self.entries.get(&piece)?;
        (entry.result_key == Some(entry.key))
            .then_some(entry.mesh.as_ref())
            .flatten()
    }

    /// The last meshes of all pieces, in piece order.
    pub fn meshes(&self) -> impl Iterator<Item = (PieceId, &Arc<Mesh>)> {
        self.entries
            .iter()
            .filter_map(|(&piece, entry)| Some((piece, entry.mesh.as_ref()?)))
    }

    /// The state of a piece's mesh; None for a piece the cache does not know.
    pub fn state(&self, piece: PieceId) -> Option<MeshState> {
        self.entries.get(&piece).map(Entry::state)
    }

    /// True while a piece's mesh is out of date.
    pub fn is_meshing(&self) -> bool {
        self.entries
            .values()
            .any(|e| e.state() == MeshState::Meshing)
    }

    /// The status of every piece, in piece order.
    pub fn status(&self) -> Vec<PieceMeshStatus> {
        self.entries
            .iter()
            .map(|(&piece, entry)| PieceMeshStatus {
                piece,
                state: entry.state(),
                vertices: entry.mesh.as_ref().map_or(0, |m| m.vertex_count()),
                triangles: entry.mesh.as_ref().map_or(0, |m| m.triangle_count()),
                error: entry
                    .error
                    .clone()
                    .filter(|_| entry.result_key == Some(entry.key)),
            })
            .collect()
    }

    /// Goes up whenever a mesh or an error is stored or a piece is dropped: whoever draws or
    /// simulates the meshes compares it to know when to read them again.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Goes up whenever the mesh of this piece changes (0 before its first mesh).
    pub fn generation(&self, piece: PieceId) -> u64 {
        self.entries.get(&piece).map_or(0, |e| e.generation)
    }
}

impl Entry {
    fn state(&self) -> MeshState {
        if self.result_key != Some(self.key) {
            MeshState::Meshing
        } else if self.mesh.is_some() {
            MeshState::Ready
        } else {
            MeshState::Failed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use toile_engine::geometry::{Point, Segment};

    fn square(x: f64, size: f64) -> MeshInput {
        let p = Point::new;
        let corners = [p(x, 0.0), p(x + size, 0.0), p(x + size, size), p(x, size)];
        let outline = (0..4)
            .map(|i| {
                (
                    corners[i],
                    Segment::Line {
                        to: corners[(i + 1) % 4],
                    },
                )
            })
            .collect();
        MeshInput::new(outline, 20.0)
    }

    fn run(cache: &mut MeshCache, jobs: Vec<MeshJob>) {
        for job in jobs {
            match crate::mesh(&job.input) {
                Ok(mesh) => assert!(cache.accept(job.id, mesh)),
                Err(error) => assert!(cache.fail(job.id, error.to_string())),
            }
        }
    }

    fn run_due(cache: &mut MeshCache) {
        let jobs = cache.jobs(4);
        run(cache, jobs);
    }

    #[test]
    fn pieces_get_meshes_and_new_ones_when_they_change() {
        let (a, b) = (PieceId(1), PieceId(2));
        let mut cache = MeshCache::new();
        cache.update([(a, square(0.0, 100.0)), (b, square(200.0, 100.0))]);
        assert!(cache.is_meshing());
        assert_eq!(cache.state(a), Some(MeshState::Meshing));
        let jobs = cache.jobs(1);
        assert_eq!(jobs.len(), 1);
        assert!(cache.jobs(1).is_empty(), "one job out at a time");
        run(&mut cache, jobs);
        run_due(&mut cache);
        assert!(!cache.is_meshing());
        assert!(cache.jobs(4).is_empty());
        assert_eq!(cache.state(a), Some(MeshState::Ready));
        assert_eq!(cache.generation(a), 1);
        let version = cache.version();

        // The same geometry again: nothing to do.
        cache.update([(a, square(0.0, 100.0)), (b, square(200.0, 100.0))]);
        assert!(cache.jobs(4).is_empty());
        assert_eq!(cache.version(), version);

        // A changed piece is meshed again; the old mesh stays until the new one comes.
        cache.update([(a, square(0.0, 140.0)), (b, square(200.0, 100.0))]);
        assert_eq!(cache.state(a), Some(MeshState::Meshing));
        assert!(cache.mesh(a).is_some());
        assert!(cache.current_mesh(a).is_none());
        let jobs = cache.jobs(4);
        assert_eq!(jobs.iter().map(|j| j.piece).collect::<Vec<_>>(), [a]);
        run(&mut cache, jobs);
        assert!(cache.current_mesh(a).is_some());
        assert_eq!(cache.generation(a), 2);
        assert!(cache.version() > version);

        // A deleted piece loses its mesh.
        cache.update([(a, square(0.0, 140.0))]);
        assert!(cache.mesh(b).is_none());
        assert_eq!(cache.meshes().count(), 1);
    }

    #[test]
    fn a_result_for_old_geometry_is_kept_and_the_piece_is_meshed_again() {
        let a = PieceId(1);
        let mut cache = MeshCache::new();
        cache.update([(a, square(0.0, 100.0))]);
        let jobs = cache.jobs(4);
        // The piece moves while the job is out: no second job for it.
        cache.update([(a, square(10.0, 100.0))]);
        assert!(cache.jobs(4).is_empty());
        run(&mut cache, jobs);
        assert!(cache.mesh(a).is_some());
        assert_eq!(cache.state(a), Some(MeshState::Meshing));
        let jobs = cache.jobs(4);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].input, square(10.0, 100.0));
        run(&mut cache, jobs);
        assert_eq!(cache.state(a), Some(MeshState::Ready));
    }

    #[test]
    fn results_of_cancelled_jobs_and_gone_pieces_are_dropped() {
        let (a, b) = (PieceId(1), PieceId(2));
        let mut cache = MeshCache::new();
        cache.update([(a, square(0.0, 100.0)), (b, square(200.0, 100.0))]);
        let jobs = cache.jobs(4);
        cache.cancel_all();
        assert_eq!(cache.in_flight(), 0);
        let mesh = crate::mesh(&jobs[0].input).unwrap();
        assert!(!cache.accept(jobs[0].id, mesh.clone()));
        let again = cache.jobs(4);
        assert_eq!(again.len(), 2);
        cache.update([(a, square(0.0, 100.0))]);
        assert!(!cache.accept(again[1].id, mesh.clone()));
        assert!(cache.accept(again[0].id, mesh));
        assert!(cache.mesh(b).is_none());
    }

    #[test]
    fn an_error_replaces_the_mesh_until_the_geometry_is_fixed() {
        let a = PieceId(1);
        let mut cache = MeshCache::new();
        cache.update([(a, square(0.0, 100.0))]);
        run_due(&mut cache);
        let mut crossing = square(0.0, 100.0);
        // Swap two corners: the outline crosses itself.
        let (p1, p2) = (crossing.outline[1].0, crossing.outline[2].0);
        crossing.outline[1] = (p2, Segment::Line { to: p1 });
        crossing.outline[0].1 = Segment::Line { to: p2 };
        crossing.outline[2] = (
            p1,
            Segment::Line {
                to: crossing.outline[3].0,
            },
        );
        cache.update([(a, crossing)]);
        run_due(&mut cache);
        assert_eq!(cache.state(a), Some(MeshState::Failed));
        assert!(cache.mesh(a).is_none());
        let status = cache.status();
        assert_eq!(status[0].state, MeshState::Failed);
        assert_eq!(
            status[0].error.as_deref(),
            Some("The outline crosses itself. Move the points so that the outline does not cross.")
        );
        assert!(!cache.is_meshing());
        cache.update([(a, square(0.0, 100.0))]);
        assert_eq!(cache.status()[0].error, None);
        run_due(&mut cache);
        assert_eq!(cache.state(a), Some(MeshState::Ready));
    }
}
