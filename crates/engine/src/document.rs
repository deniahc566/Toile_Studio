//! The project file (`.toile`): the open project as bytes ([`Engine::save`]) and back
//! ([`Engine::load`]). The app stores these bytes (autosave) and exports them as a file.
//!
//! A file is a JSON document (UTF-8, pretty-printed, so a person can read and diff it):
//!
//! ```json
//! {
//!   "format": "toile",
//!   "version": 2,
//!   "nextId": 6,
//!   "project": {
//!     "name": "Untitled",
//!     "pieces": [{
//!       "id": 1,
//!       "name": "Piece 1",
//!       "points": { "2": { "x": 0.0, "y": 0.0 }, "3": { "x": 30.0, "y": 0.0 }, "4": { "x": 0.0, "y": 40.0 } },
//!       "outline": [
//!         { "start": 2, "curve": { "type": "line" } },
//!         { "start": 3, "curve": { "type": "cubic", "ctrl1": { "x": 0.0, "y": 10.0 }, "ctrl2": { "x": 10.0, "y": 0.0 } } },
//!         { "start": 4, "curve": { "type": "line" } }
//!       ]
//!     }],
//!     "seams": [{
//!       "id": 5, "number": 1, "reversed": false,
//!       "a": { "piece": 1, "from": 2, "to": 3 }, "b": { "piece": 1, "from": 4, "to": 2 }
//!     }]
//!   }
//! }
//! ```
//!
//! - `format` is always `"toile"`. `version` is [`FILE_VERSION`] when this engine writes the file.
//! - `nextId` is the engine's ID counter, so new pieces and points never get an ID of the file.
//!   If it is too small (a file edited by hand), the engine uses the largest ID + 1.
//! - `project` is the serde shape of `Project` and its parts (camelCase; enums tagged with
//!   `"type"`). UI state (selection, view, tool, draft) and the undo history are not in the file.
//!
//! Load: bytes → JSON → check `format` and `version` → migrate an older version one step at a time
//! ([`MIGRATIONS`]) → the typed project → check it (references, positions, unique IDs). Damaged
//! data gives a [`LoadError`], never a panic, and the engine state does not change.
//!
//! Rules for a change to the saved data (a new field in `Project`, `Piece` …):
//! 1. Give the new field `#[serde(default)]` (or `default = "…"`), so older files load. Data that
//!    the engine makes from other data (a cache, a mesh) gets `#[serde(skip)]`.
//! 2. Increase [`FILE_VERSION`] and add one step to [`MIGRATIONS`] (`no_change` if the serde
//!    default is enough). Then an older Toile (an old cached app) refuses the new file with a clear
//!    error: it cannot open it and save it again without the new data.
//! 3. A rename or a new structure: the migration step changes the JSON of the older version.
//! 4. Add checks for the new data to `check_project` or `Piece::check_loaded` (for example, a seam
//!    refers to pieces and points that exist).
//! 5. Keep the fixture test of each older version (`VERSION_1`) and add one for the new version.
//!
//! Later, the bytes can also be compressed: `load` can look at the first bytes (`{` is JSON).

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::id::IdSource;
use crate::piece::clean_name;
use crate::project::Project;
use crate::{Engine, Snapshot};

/// The `format` field of every project file.
pub const FILE_FORMAT: &str = "toile";
/// The version of the project file that this engine writes. It opens this version and older ones.
pub const FILE_VERSION: u32 = 2;
/// The largest project file that the engine opens, in bytes.
pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
/// The largest ID in a file: IDs are numbers in JavaScript too (`Number.MAX_SAFE_INTEGER`).
pub const MAX_ID: u64 = (1 << 53) - 1;

/// One migration step: changes the JSON of a version n document into version n + 1. The caller
/// sets `version`. The error says what is wrong, for the developer console.
pub type Migration = fn(&mut Map<String, Value>) -> Result<(), String>;

/// `MIGRATIONS[i]` changes a version `i + 1` document into version `i + 2`.
///
/// - 1 → 2 (ticket 10): `project.seams` (default: none).
const MIGRATIONS: &[Migration] = &[no_change];
const _: () = assert!(
    MIGRATIONS.len() + 1 == FILE_VERSION as usize,
    "add one migration step for each new file version"
);

/// The step for a version that only adds fields with serde defaults.
fn no_change(_: &mut Map<String, Value>) -> Result<(), String> {
    Ok(())
}

/// What the engine writes. The field order is the order in the file.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocumentOut<'a> {
    format: &'static str,
    version: u32,
    next_id: u64,
    project: &'a Project,
}

/// What the engine reads after the migrations (`format` and `version` are checked before).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocumentIn {
    next_id: u64,
    project: Project,
}

/// Why a project file did not open. The engine state did not change. The message is for the user
/// (ASD-STE100); [`LoadError::detail`] is for the developer console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Not a Toile project file: an image, a text, other JSON.
    NotToile,
    /// A file from a newer Toile: its version is larger than [`FILE_VERSION`].
    NewerVersion(u64),
    /// A Toile file that cannot open: incomplete, changed by hand, or wrong data. The text says
    /// what is wrong.
    Damaged(String),
    /// Larger than [`MAX_FILE_BYTES`].
    TooLarge,
}

impl LoadError {
    /// What is wrong, for the developer console (not for the user).
    pub fn detail(&self) -> String {
        match self {
            Self::NotToile => format!("the data is not JSON with \"format\": \"{FILE_FORMAT}\""),
            Self::NewerVersion(version) => {
                format!("file version {version}; this engine opens version {FILE_VERSION} or older")
            }
            Self::Damaged(detail) => detail.clone(),
            Self::TooLarge => format!("larger than {MAX_FILE_BYTES} bytes"),
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotToile => write!(f, "The file is not a Toile project."),
            Self::NewerVersion(_) => write!(
                f,
                "The file is from a newer version of Toile. Update Toile, then open the file again."
            ),
            Self::Damaged(_) => write!(f, "The file is damaged. Toile cannot open it."),
            Self::TooLarge => write!(
                f,
                "The file is too large. Toile opens project files of {} MB or smaller.",
                MAX_FILE_BYTES / (1024 * 1024)
            ),
        }
    }
}

impl std::error::Error for LoadError {}

impl Engine {
    /// The open project as a project file (see the module documentation), or `None` if no
    /// project is open. The file has the project and the ID counter; not the undo history and
    /// no UI state.
    pub fn save(&self) -> Option<Vec<u8>> {
        let project = self.project.as_ref()?;
        let document = DocumentOut {
            format: FILE_FORMAT,
            version: FILE_VERSION,
            next_id: self.ids.next(),
            project,
        };
        // Into a Vec, a project cannot fail: map keys are IDs and all numbers are finite.
        Some(serde_json::to_vec_pretty(&document).expect("a project serializes to JSON"))
    }

    /// Opens a project file: it replaces the open project. Not a [`Command`](crate::Command)
    /// and not an undo step: like `NewProject`, it clears the undo history. The ID counter
    /// continues from the file. The revision increases by one.
    ///
    /// If the file cannot open, the error says why and the state does not change.
    pub fn load(&mut self, bytes: &[u8]) -> Result<Snapshot, LoadError> {
        let (project, next_id) = read(bytes)?;
        self.project = Some(project);
        self.history.clear();
        self.ids = IdSource::starting_at(next_id);
        self.revision += 1;
        Ok(self.snapshot())
    }
}

/// The project in a file and the next free ID.
fn read(bytes: &[u8]) -> Result<(Project, u64), LoadError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(LoadError::TooLarge);
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let value: Value = serde_json::from_slice(bytes).map_err(|error| {
        // A file that starts like a JSON object is a damaged Toile file more probably.
        if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{') {
            LoadError::Damaged(format!("not valid JSON: {error}"))
        } else {
            LoadError::NotToile
        }
    })?;
    let Value::Object(mut document) = value else {
        return Err(LoadError::NotToile);
    };
    if document.get("format").and_then(Value::as_str) != Some(FILE_FORMAT) {
        return Err(LoadError::NotToile);
    }
    let version = match document.get("version").and_then(Value::as_u64) {
        Some(version) if version > u64::from(FILE_VERSION) => {
            return Err(LoadError::NewerVersion(version));
        }
        Some(version) if version >= 1 => version,
        _ => return Err(LoadError::Damaged("no valid \"version\"".into())),
    };
    migrate(&mut document, version, MIGRATIONS).map_err(LoadError::Damaged)?;
    let DocumentIn {
        next_id,
        mut project,
    } = serde_json::from_value(Value::Object(document))
        .map_err(|error| LoadError::Damaged(error.to_string()))?;
    let largest = check_project(&mut project).map_err(LoadError::Damaged)?;
    if next_id > MAX_ID {
        return Err(LoadError::Damaged(format!("nextId {next_id} is too large")));
    }
    Ok((project, next_id.max(largest + 1)))
}

/// Runs the steps after `version`: `steps[i]` changes version `i + 1` into `i + 2`. Each step
/// also sets `version`.
fn migrate(
    document: &mut Map<String, Value>,
    version: u64,
    steps: &[Migration],
) -> Result<(), String> {
    let first = usize::try_from(version.saturating_sub(1)).unwrap_or(usize::MAX);
    for (index, step) in steps.iter().enumerate().skip(first) {
        let to = index as u64 + 2;
        step(document).map_err(|error| format!("migration to version {to}: {error}"))?;
        document.insert("version".into(), Value::from(to));
    }
    Ok(())
}

/// Checks a project read from a file and cleans its names. Returns the largest ID in it (0 if
/// none). IDs are unique in the project (one counter for all kinds), from 1 to [`MAX_ID`].
fn check_project(project: &mut Project) -> Result<u64, String> {
    project.name = clean_name(&project.name).map_err(|error| format!("project name: {error}"))?;
    let mut ids = HashSet::new();
    for piece in &mut project.pieces {
        let piece = Arc::make_mut(piece);
        piece.check_loaded()?;
        for id in piece.ids() {
            if id == 0 || id > MAX_ID {
                return Err(format!("ID {id} is out of range"));
            }
            if !ids.insert(id) {
                return Err(format!("ID {id} is used two times"));
            }
        }
    }
    project.check_seams()?;
    for seam in &project.seams {
        let id = seam.id.0;
        if id == 0 || id > MAX_ID {
            return Err(format!("ID {id} is out of range"));
        }
        if !ids.insert(id) {
            return Err(format!("ID {id} is used two times"));
        }
    }
    Ok(ids.into_iter().max().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::{Command, Curve, EdgeSpan, Piece, PieceId, PointId, SeamId};
    use serde_json::json;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn rectangle(x: f64) -> Command {
        Command::AddPiece {
            points: vec![p(x, 0.0), p(x + 100.0, 0.0), p(x + 100.0, 50.0), p(x, 50.0)],
        }
    }

    fn model(engine: &Engine) -> Vec<Piece> {
        engine.pieces().cloned().collect()
    }

    /// A project with a name, two pieces (one renamed), a gap in the IDs (a deleted piece) and a
    /// seam.
    fn sample() -> Engine {
        let mut engine = Engine::new();
        engine.apply(Command::NewProject).unwrap();
        engine
            .apply(Command::RenameProject {
                name: "Shirt".into(),
            })
            .unwrap();
        engine.apply(rectangle(0.0)).unwrap();
        engine.apply(rectangle(200.0)).unwrap();
        engine.apply(rectangle(400.0)).unwrap();
        engine
            .apply(Command::DeletePieces {
                pieces: vec![PieceId(6)],
            })
            .unwrap();
        engine
            .apply(Command::RenamePiece {
                piece: PieceId(11),
                name: "Back".into(),
            })
            .unwrap();
        // A seam (ID 16): the right side of piece 1 to the left side of "Back".
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan {
                    piece: PieceId(1),
                    from: PointId(3),
                    to: PointId(4),
                },
                b: EdgeSpan {
                    piece: PieceId(11),
                    from: PointId(15),
                    to: PointId(12),
                },
            })
            .unwrap();
        engine
    }

    /// A version 1 file as Toile wrote it, with a curve. Keep this test: files of version 1
    /// must open in every later version (add a migration step instead of changing it).
    const VERSION_1: &str = r#"{
  "format": "toile",
  "version": 1,
  "nextId": 9,
  "project": {
    "name": "Skirt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 100.0, "y": 0.0 },
          "4": { "x": 100.0, "y": 100.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "cubic", "ctrl1": { "x": -50.0, "y": 0.0 }, "ctrl2": { "x": 0.0, "y": 50.0 } } }
        ]
      },
      {
        "id": 5,
        "name": "Back",
        "points": {
          "6": { "x": 200.0, "y": 0.0 },
          "7": { "x": 300.0, "y": 0.0 },
          "8": { "x": 250.0, "y": 80.5 }
        },
        "outline": [
          { "start": 6, "curve": { "type": "line" } },
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } }
        ]
      }
    ]
  }
}"#;

    #[test]
    fn save_and_load_give_the_same_project() {
        let source = sample();
        let bytes = source.save().unwrap();
        let mut copy = Engine::new();
        let snapshot = copy.load(&bytes).unwrap();
        assert_eq!(
            model(&copy),
            model(&source),
            "pieces, point IDs and positions"
        );
        assert_eq!(snapshot.project, source.snapshot().project);
        assert_eq!(snapshot.project.as_ref().unwrap().name, "Shirt");
        assert_eq!(copy.save().unwrap(), bytes, "the same bytes again");
    }

    #[test]
    fn a_curve_goes_through_a_save_and_load() {
        let mut engine = Engine::new();
        engine.load(VERSION_1.as_bytes()).unwrap();
        let bytes = engine.save().unwrap();
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        assert_eq!(model(&copy), model(&engine));
        assert_eq!(
            copy.piece(PieceId(1)).unwrap().outline()[2].curve,
            Curve::Cubic {
                ctrl1: p(-50.0, 0.0),
                ctrl2: p(0.0, 50.0)
            }
        );
    }

    /// A version 2 file (ticket 10: seams). Keep this test too.
    const VERSION_2: &str = r#"{
  "format": "toile",
  "version": 2,
  "nextId": 11,
  "project": {
    "name": "Skirt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 100.0, "y": 0.0 },
          "4": { "x": 100.0, "y": 100.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } }
        ]
      },
      {
        "id": 5,
        "name": "Back",
        "points": {
          "6": { "x": 200.0, "y": 0.0 },
          "7": { "x": 300.0, "y": 0.0 },
          "8": { "x": 300.0, "y": 100.0 }
        },
        "outline": [
          { "start": 6, "curve": { "type": "line" } },
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } }
        ]
      }
    ],
    "seams": [
      {
        "id": 9,
        "number": 1,
        "a": { "piece": 1, "from": 2, "to": 3 },
        "b": { "piece": 5, "from": 6, "to": 7 },
        "reversed": true
      },
      {
        "id": 10,
        "number": 3,
        "a": { "piece": 1, "from": 3, "to": 2 },
        "b": { "piece": 5, "from": 7, "to": 6 },
        "reversed": false
      }
    ]
  }
}"#;

    #[test]
    fn the_version_2_file_opens_with_its_seams() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_2.as_bytes()).unwrap();
        let seams = snapshot.project.unwrap().seams;
        let tags: Vec<&str> = seams.iter().map(|s| s.tag.as_str()).collect();
        assert_eq!(tags, ["S1", "S3"]);
        assert_eq!(seams[0].id, SeamId(9));
        assert!(seams[0].reversed);
        assert_eq!((seams[0].a.length, seams[0].b.length), (100.0, 100.0));
        // 3 → 4 → 2 walks over the end of the outline list.
        assert_eq!(seams[1].a.segments, [PointId(3), PointId(4)]);
        assert_eq!(seams[1].color, 2);
        assert_eq!(engine.ids.next(), 11);
        assert_eq!(engine.next_seam_number(), 2);
        // A version 1 file has no seams.
        let snapshot = Engine::new().load(VERSION_1.as_bytes()).unwrap();
        assert!(snapshot.project.unwrap().seams.is_empty());
        // Seams go through a save and a load.
        let bytes = engine.save().unwrap();
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        assert_eq!(copy.seams(), engine.seams());
        assert_eq!(copy.save().unwrap(), bytes);
    }

    #[test]
    fn a_damaged_seam_does_not_open() {
        let damaged = [
            // A piece or a point that is not there.
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6",
                "\"b\": { \"piece\": 50, \"from\": 6",
            ),
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6",
                "\"b\": { \"piece\": 5, \"from\": 60",
            ),
            // A point of the other piece.
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6",
                "\"b\": { \"piece\": 5, \"from\": 2",
            ),
            // The same point at the two ends.
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6, \"to\": 7",
                "\"b\": { \"piece\": 5, \"from\": 7, \"to\": 7",
            ),
            // Two sides on one piece that overlap.
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6, \"to\": 7",
                "\"b\": { \"piece\": 1, \"from\": 4, \"to\": 3",
            ),
            // Tag numbers: 0, or two times the same.
            VERSION_2.replace("\"number\": 3", "\"number\": 0"),
            VERSION_2.replace("\"number\": 3", "\"number\": 1"),
            // IDs: one that a point has, 0, too large.
            VERSION_2.replace("\"id\": 10", "\"id\": 8"),
            VERSION_2.replace("\"id\": 10", "\"id\": 9"),
            VERSION_2.replace("\"id\": 10", "\"id\": 0"),
            VERSION_2.replace("\"id\": 10", "\"id\": 9007199254740992"),
            // Not the right shape.
            VERSION_2.replace("\"seams\": [", "\"seams\": [7, "),
            VERSION_2.replace("\"a\": { \"piece\": 1, \"from\": 2, \"to\": 3 },", ""),
        ];
        for text in &damaged {
            assert_ne!(text, VERSION_2, "the replace found its text");
            let error = Engine::new().load(text.as_bytes()).unwrap_err();
            assert!(
                matches!(error, LoadError::Damaged(_)),
                "{error:?} for {text}"
            );
        }
        // Without "reversed", a seam is not reversed.
        let without = VERSION_2.replace(",\n        \"reversed\": true", "");
        assert_ne!(without, VERSION_2);
        let mut engine = Engine::new();
        engine.load(without.as_bytes()).unwrap();
        assert!(!engine.seams()[0].reversed);
        // The ID counter continues after the largest seam ID.
        let small = VERSION_2.replace("\"nextId\": 11", "\"nextId\": 3");
        let mut engine = Engine::new();
        engine.load(small.as_bytes()).unwrap();
        assert_eq!(engine.ids.next(), 11);
    }

    #[test]
    fn the_version_1_file_opens() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_1.as_bytes()).unwrap();
        let project = snapshot.project.unwrap();
        assert_eq!(project.name, "Skirt");
        let names: Vec<&str> = project.pieces.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Front", "Back"]);
        let front = engine.piece(PieceId(1)).unwrap();
        assert_eq!(front.point(PointId(4)), Some(p(100.0, 100.0)));
        assert_eq!(front.outline()[0].curve, Curve::Line);
        assert!(project.pieces[0].area > 5000.0, "the curve bulges out");
        assert_eq!(
            engine.piece(PieceId(5)).unwrap().point(PointId(8)),
            Some(p(250.0, 80.5))
        );
        assert_eq!(engine.ids.next(), 9);
    }

    #[test]
    fn the_file_format() {
        let mut engine = Engine::new();
        assert_eq!(engine.save(), None, "no project, no file");
        engine.apply(Command::NewProject).unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(30.0, 0.0), p(0.0, 40.0)],
            })
            .unwrap();
        let file: Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(
            file,
            json!({
                "format": "toile",
                "version": 2,
                "nextId": 5,
                "project": {
                    "name": "Untitled",
                    "pieces": [{
                        "id": 1,
                        "name": "Piece 1",
                        "points": {
                            "2": { "x": 0.0, "y": 0.0 },
                            "3": { "x": 30.0, "y": 0.0 },
                            "4": { "x": 0.0, "y": 40.0 }
                        },
                        "outline": [
                            { "start": 2, "curve": { "type": "line" } },
                            { "start": 3, "curve": { "type": "line" } },
                            { "start": 4, "curve": { "type": "line" } }
                        ]
                    }],
                    "seams": []
                }
            })
        );
        let text = String::from_utf8(engine.save().unwrap()).unwrap();
        assert!(
            text.starts_with("{\n  \"format\": \"toile\",\n  \"version\": 2,"),
            "readable: {text}"
        );
    }

    #[test]
    fn after_a_load_new_ids_continue_from_the_file() {
        let mut source = sample();
        let bytes = source.save().unwrap();
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        let loaded: HashSet<u64> = model(&copy).iter().flat_map(|p| p.ids()).collect();
        // The next piece gets the same IDs in both engines, and no ID of the file.
        source.apply(rectangle(600.0)).unwrap();
        copy.apply(rectangle(600.0)).unwrap();
        assert_eq!(model(&copy), model(&source));
        let added = model(&copy).last().unwrap().clone();
        assert!(added.ids().all(|id| !loaded.contains(&id)), "{added:?}");
        assert_eq!(added.id(), PieceId(17));
    }

    #[test]
    fn a_next_id_that_is_too_small_becomes_the_largest_id_plus_one() {
        let changed = VERSION_1.replace("\"nextId\": 9", "\"nextId\": 2");
        let mut engine = Engine::new();
        engine.load(changed.as_bytes()).unwrap();
        assert_eq!(engine.ids.next(), 9);
        engine.apply(rectangle(500.0)).unwrap();
        assert_eq!(model(&engine).last().unwrap().id(), PieceId(9));
    }

    #[test]
    fn load_replaces_the_project_and_clears_the_history() {
        let mut engine = sample();
        engine.apply(Command::Undo).unwrap();
        let revision = engine.revision();
        assert!(engine.snapshot().undo.is_some() && engine.snapshot().redo.is_some());
        let snapshot = engine.load(VERSION_1.as_bytes()).unwrap();
        assert_eq!(snapshot.revision, revision + 1);
        assert_eq!((snapshot.undo, snapshot.redo), (None, None));
        assert_eq!(engine.history.len(), (0, 0));
        assert_eq!(snapshot.project.unwrap().piece_count, 2);
        // Undo after a load does nothing.
        assert_eq!(engine.apply(Command::Undo).unwrap().revision, revision + 1);
    }

    #[test]
    fn a_file_from_a_newer_version_does_not_open() {
        let mut engine = sample();
        let before = engine.snapshot();
        let newer = VERSION_1.replace("\"version\": 1", "\"version\": 3");
        let error = engine.load(newer.as_bytes()).unwrap_err();
        assert_eq!(error, LoadError::NewerVersion(3));
        assert_eq!(
            error.to_string(),
            "The file is from a newer version of Toile. Update Toile, then open the file again."
        );
        assert!(error.detail().contains("file version 3"));
        assert_eq!(engine.snapshot(), before, "the open project stays");
        // Newer is newer, also if the rest is not what this engine knows.
        let future = json!({ "format": "toile", "version": 99, "everything": "new" });
        assert_eq!(
            Engine::new().load(future.to_string().as_bytes()),
            Err(LoadError::NewerVersion(99))
        );
    }

    #[test]
    fn other_files_and_damaged_files_give_an_error_never_a_panic() {
        let not_toile: [&[u8]; 7] = [
            b"",
            b"   ",
            b"hello",
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR",
            b"[1, 2]",
            br#"{ "format": "other", "version": 1 }"#,
            br#"{ "version": 1, "nextId": 1, "project": { "name": "A", "pieces": [] } }"#,
        ];
        for bytes in not_toile {
            assert_eq!(
                Engine::new().load(bytes),
                Err(LoadError::NotToile),
                "{bytes:?}"
            );
        }
        let damaged = [
            r#"{ "format": "toile", "version": 1, "#.to_owned(),
            r#"{ "format": "toile" }"#.to_owned(),
            r#"{ "format": "toile", "version": "1" }"#.to_owned(),
            r#"{ "format": "toile", "version": 0 }"#.to_owned(),
            r#"{ "format": "toile", "version": 1.5 }"#.to_owned(),
            r#"{ "format": "toile", "version": 1, "nextId": 1 }"#.to_owned(),
            VERSION_1.replace("\"nextId\": 9", "\"nextId\": -1"),
            VERSION_1.replace("\"nextId\": 9", "\"nextId\": 9007199254740993"),
            VERSION_1.replace("\"start\": 3", "\"start\": 30"),
            VERSION_1.replace("\"start\": 3", "\"start\": 2"),
            VERSION_1.replace("\"id\": 5", "\"id\": 1"),
            VERSION_1.replace("\"id\": 5", "\"id\": 2"),
            VERSION_1.replace("\"id\": 5", "\"id\": 0"),
            VERSION_1.replace("\"id\": 5", "\"id\": 9007199254740992"),
            VERSION_1.replace("\"name\": \"Back\"", "\"name\": \"  \""),
            VERSION_1.replace("\"name\": \"Skirt\"", "\"name\": \"\""),
            VERSION_1.replace("\"y\": 80.5", "\"y\": 1e9"),
            VERSION_1.replace("\"y\": 80.5", "\"y\": 1e999"),
            VERSION_1.replace("\"y\": 80.5", "\"y\": null"),
            VERSION_1.replace("\"ctrl1\": { \"x\": -50.0", "\"ctrl1\": { \"x\": -5e10"),
            VERSION_1.replace("\"type\": \"cubic\"", "\"type\": \"spiral\""),
            VERSION_1.replace(
                "{ \"start\": 8, \"curve\": { \"type\": \"line\" } }",
                "{ \"start\": 8 }",
            ),
            VERSION_1.replace(
                ",\n          { \"start\": 8, \"curve\": { \"type\": \"line\" } }",
                "",
            ),
            VERSION_1.replace("\"pieces\": [", "\"pieces\": [7, "),
        ];
        for text in &damaged {
            assert_ne!(text, VERSION_1, "the replace found its text");
            let error = Engine::new().load(text.as_bytes()).unwrap_err();
            assert!(
                matches!(error, LoadError::Damaged(_)),
                "{error:?} for {text}"
            );
            assert_eq!(
                error.to_string(),
                "The file is damaged. Toile cannot open it."
            );
            assert!(!error.detail().is_empty());
        }
    }

    #[test]
    fn every_cut_or_changed_byte_gives_an_error_or_a_valid_project() {
        let bytes = sample().save().unwrap();
        let mut engine = sample();
        let before = engine.snapshot();
        for end in 0..bytes.len() {
            assert!(engine.load(&bytes[..end]).is_err(), "cut at {end}");
        }
        assert_eq!(engine.snapshot(), before);
        // Change each byte: the engine refuses the file or opens a project that it can draw.
        for i in 0..bytes.len() {
            for replacement in [b'9', b'"', b'}', b'-', b'x', 0xff] {
                let mut changed = bytes.clone();
                changed[i] = replacement;
                let mut engine = Engine::new();
                if engine.load(&changed).is_ok() {
                    for piece in engine.pieces() {
                        let path = piece.path();
                        assert!(path.length().is_finite() && path.signed_area().is_finite());
                    }
                    assert!(engine.save().is_some());
                }
            }
        }
    }

    #[test]
    fn a_byte_order_mark_and_spaces_around_the_json_are_accepted() {
        let mut text = b"\xEF\xBB\xBF\n".to_vec();
        text.extend_from_slice(VERSION_1.as_bytes());
        text.extend_from_slice(b"\n\n");
        assert!(Engine::new().load(&text).is_ok());
    }

    #[test]
    fn names_from_a_file_are_trimmed() {
        let changed = VERSION_1.replace("\"name\": \"Back\"", "\"name\": \"  Back \"");
        let mut engine = Engine::new();
        engine.load(changed.as_bytes()).unwrap();
        assert_eq!(engine.piece(PieceId(5)).unwrap().name(), "Back");
    }

    #[test]
    fn a_file_that_is_too_large_does_not_open() {
        let bytes = vec![b' '; MAX_FILE_BYTES + 1];
        assert_eq!(Engine::new().load(&bytes), Err(LoadError::TooLarge));
    }

    #[test]
    fn migrations_run_in_order_from_the_version_of_the_file() {
        // Two fake steps: version 1 to 2 adds "unit", version 2 to 3 renames it to "units".
        fn add_unit(document: &mut Map<String, Value>) -> Result<(), String> {
            document.insert("unit".into(), json!("mm"));
            Ok(())
        }
        fn rename_unit(document: &mut Map<String, Value>) -> Result<(), String> {
            let unit = document.remove("unit").ok_or("no unit")?;
            document.insert("units".into(), unit);
            Ok(())
        }
        let steps: &[Migration] = &[add_unit, rename_unit];
        let object = |value: Value| match value {
            Value::Object(map) => map,
            _ => unreachable!(),
        };

        let mut from_1 = object(json!({ "format": "toile", "version": 1 }));
        migrate(&mut from_1, 1, steps).unwrap();
        assert_eq!(
            Value::Object(from_1),
            json!({ "format": "toile", "version": 3, "units": "mm" })
        );

        let mut from_2 = object(json!({ "format": "toile", "version": 2, "unit": "in" }));
        migrate(&mut from_2, 2, steps).unwrap();
        assert_eq!(
            Value::Object(from_2),
            json!({ "format": "toile", "version": 3, "units": "in" })
        );

        let mut current = object(json!({ "version": 3, "units": "cm" }));
        migrate(&mut current, 3, steps).unwrap();
        assert_eq!(
            Value::Object(current),
            json!({ "version": 3, "units": "cm" })
        );

        let mut broken = object(json!({ "version": 2 }));
        assert_eq!(
            migrate(&mut broken, 2, steps),
            Err("migration to version 3: no unit".to_owned())
        );
        assert_eq!(no_change(&mut Map::new()), Ok(()));
    }

    #[test]
    fn rename_project_is_a_command_with_undo() {
        let mut engine = Engine::new();
        engine.apply(Command::NewProject).unwrap();
        let rename = |name: &str| Command::RenameProject { name: name.into() };
        let renamed = engine.apply(rename("  Shirt ")).unwrap();
        assert_eq!(renamed.project.unwrap().name, "Shirt");
        assert_eq!(renamed.undo.as_deref(), Some("Rename project"));
        assert_eq!(
            engine.apply(rename("Shirt")).unwrap().revision,
            renamed.revision
        );
        assert_eq!(
            engine.apply(rename(" ")),
            Err(crate::CommandError::EmptyName)
        );
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(undone.project.unwrap().name, "Untitled");
    }
}
