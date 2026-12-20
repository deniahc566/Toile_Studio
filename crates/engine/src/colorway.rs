//! Colorways (v2 ticket 11): named sets of a fabric and a print for each piece.
//!
//! A designer shows one style in some colors ("Navy", "Sand"): each [`Colorway`] keeps the
//! fabric and the print of every piece. One colorway is active: the pieces show its fabrics and
//! prints, and a change of a piece's fabric or print changes the active colorway
//! ([`Project::tidy_colorways`] after every command). Logos are the same in all colorways.
//!
//! - No colorways (a new project): the pieces have their fabrics and prints, as before.
//! - [`Command::AddColorway`]: the first time, the current look becomes "Colorway 1" and a copy
//!   "Colorway 2" is active; later, a copy of the active one ("Colorway 3" …) is active.
//! - [`Command::SetColorway`]: the pieces get the fabrics and prints of that colorway.
//! - [`Command::RenameColorway`], [`Command::DeleteColorway`] (the active one: its neighbor is
//!   active; the last one: no colorways, the pieces keep their look).
//! - A new piece goes into every colorway with its fabric and print; a deleted piece, fabric or
//!   print goes out of every colorway (its pieces get the default fabric, or no print).
//!
//! The colorways are on the project until the design of v2 ticket 01 exists; then they move to
//! the design, with this code (the commands do not change).
//!
//! File (version 14): `"colorways": [{ "id", "name", "pieces": [{ "piece", "fabric", "print" }] }]`
//! and `"colorway"`: the ID of the active one (each written only when there are colorways; the
//! `fabric` and `print` of a piece only when it has one).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::error::CommandError;
use crate::id::{ColorwayId, FabricId, IdSource, PieceId, PrintId};
use crate::piece::clean_name;
use crate::project::Project;

/// The fabric and the print of one piece in a colorway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorwayPiece {
    pub piece: PieceId,
    /// `None`: the default fabric.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<FabricId>,
    /// `None`: no print.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print: Option<PrintId>,
}

/// One colorway of the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Colorway {
    pub id: ColorwayId,
    pub name: String,
    /// One entry for each piece, in the order of the pieces.
    pub pieces: Vec<ColorwayPiece>,
}

/// One colorway as the app shows it. Wire format (camelCase).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorwaySnapshot {
    pub id: ColorwayId,
    pub name: String,
    pub active: bool,
    /// The fabric and the print of each piece, in the order of the pieces.
    pub pieces: Vec<ColorwayPiece>,
}

impl Project {
    /// The commands of colorways. Returns the label of the undo step, or `None` if nothing
    /// changed.
    pub(crate) fn apply_colorway(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::AddColorway { name } => self.add_colorway(&name, ids).map(Some),
            Command::RenameColorway { colorway, name } => self.rename_colorway(colorway, &name),
            Command::SetColorway { colorway } => self.set_colorway(colorway),
            Command::DeleteColorway { colorway } => self.delete_colorway(colorway).map(Some),
            other => unreachable!("not a colorway command: {other:?}"),
        }
    }

    /// The look of the pieces now.
    fn current_look(&self) -> Vec<ColorwayPiece> {
        self.pieces
            .iter()
            .map(|p| ColorwayPiece {
                piece: p.id(),
                fabric: p.fabric(),
                print: p.print(),
            })
            .collect()
    }

    /// "{name} n" with the smallest n that no colorway has ("Colorway 1").
    fn next_colorway_name(&self, name: &str) -> String {
        (1..)
            .map(|n| format!("{name} {n}"))
            .find(|candidate| self.colorways.iter().all(|c| &c.name != candidate))
            .expect("a free name")
    }

    fn colorway_index(&self, id: ColorwayId) -> Result<usize, CommandError> {
        self.colorways
            .iter()
            .position(|c| c.id == id)
            .ok_or(CommandError::ColorwayNotFound(id))
    }

    fn add_colorway(
        &mut self,
        name: &str,
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let name = clean_name(name)?;
        let look = self.current_look();
        if self.colorways.is_empty() {
            let first = Colorway {
                id: ids.colorway(),
                name: self.next_colorway_name(&name),
                pieces: look.clone(),
            };
            self.colorways.push(first);
        }
        let colorway = Colorway {
            id: ids.colorway(),
            name: self.next_colorway_name(&name),
            pieces: look,
        };
        self.colorway = Some(colorway.id);
        self.colorways.push(colorway);
        Ok("undo.addColorway")
    }

    fn rename_colorway(
        &mut self,
        id: ColorwayId,
        name: &str,
    ) -> Result<Option<&'static str>, CommandError> {
        let index = self.colorway_index(id)?;
        let name = clean_name(name)?;
        if self.colorways[index].name == name {
            return Ok(None);
        }
        self.colorways[index].name = name;
        Ok(Some("undo.renameColorway"))
    }

    fn set_colorway(&mut self, id: ColorwayId) -> Result<Option<&'static str>, CommandError> {
        let index = self.colorway_index(id)?;
        if self.colorway == Some(id) {
            return Ok(None);
        }
        self.colorway = Some(id);
        self.wear(index);
        Ok(Some("undo.switchColorway"))
    }

    /// The pieces get the fabrics and prints of colorway `index`.
    fn wear(&mut self, index: usize) {
        let look = self.colorways[index].pieces.clone();
        for piece in &mut self.pieces {
            let Some(entry) = look.iter().find(|e| e.piece == piece.id()) else {
                continue;
            };
            if piece.fabric() != entry.fabric || piece.print() != entry.print {
                let piece = Arc::make_mut(piece);
                piece.set_fabric(entry.fabric);
                piece.set_print(entry.print);
            }
        }
    }

    fn delete_colorway(&mut self, id: ColorwayId) -> Result<&'static str, CommandError> {
        let index = self.colorway_index(id)?;
        self.colorways.remove(index);
        if self.colorways.is_empty() {
            self.colorway = None;
        } else if self.colorway == Some(id) {
            let next = index.min(self.colorways.len() - 1);
            self.colorway = Some(self.colorways[next].id);
            self.wear(next);
        }
        Ok("undo.deleteColorway")
    }

    /// After every change (`Project::tidy_decorations`): each colorway has one entry for each
    /// piece, in the order of the pieces, and no fabric or print that is gone; the active one has
    /// the look of the pieces now.
    pub(crate) fn tidy_colorways(&mut self) {
        if self.colorways.is_empty() {
            self.colorway = None;
            return;
        }
        let look = self.current_look();
        let fabrics: Vec<FabricId> = self.fabrics.iter().map(|f| f.id).collect();
        let prints: Vec<PrintId> = self.prints.iter().map(|p| p.id).collect();
        if self
            .colorway
            .is_none_or(|id| self.colorway_index(id).is_err())
        {
            self.colorway = Some(self.colorways[0].id);
        }
        let active = self.colorway;
        for colorway in &mut self.colorways {
            let pieces = if Some(colorway.id) == active {
                look.clone()
            } else {
                look.iter()
                    .map(|now| {
                        let mut entry = colorway
                            .pieces
                            .iter()
                            .find(|e| e.piece == now.piece)
                            .copied()
                            .unwrap_or(*now);
                        if entry.fabric.is_some_and(|f| !fabrics.contains(&f)) {
                            entry.fabric = None;
                        }
                        if entry.print.is_some_and(|p| !prints.contains(&p)) {
                            entry.print = None;
                        }
                        entry
                    })
                    .collect()
            };
            if colorway.pieces != pieces {
                colorway.pieces = pieces;
            }
        }
    }

    pub(crate) fn colorway_snapshots(&self) -> Vec<ColorwaySnapshot> {
        self.colorways
            .iter()
            .map(|c| ColorwaySnapshot {
                id: c.id,
                name: c.name.clone(),
                active: self.colorway == Some(c.id),
                pieces: c.pieces.clone(),
            })
            .collect()
    }

    /// Checks the colorways of a project file and cleans their names. The tidy step after the
    /// load makes the entries follow the pieces.
    pub(crate) fn check_colorways(&mut self) -> Result<(), String> {
        for colorway in &mut self.colorways {
            colorway.name = clean_name(&colorway.name)
                .map_err(|e| format!("colorway {}: name: {e}", colorway.id.0))?;
        }
        if let Some(id) = self.colorway
            && self.colorways.iter().all(|c| c.id != id)
        {
            return Err(format!(
                "the active colorway {} is not in the project",
                id.0
            ));
        }
        if self.colorway.is_none() && !self.colorways.is_empty() {
            return Err("the project has colorways and no active one".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::tests::engine_with_pieces;
    use crate::{Engine, ProjectSnapshot, Snapshot};

    fn project(snapshot: &Snapshot) -> &ProjectSnapshot {
        snapshot.project.as_ref().unwrap()
    }

    fn add_fabric(engine: &mut Engine, preset: &str, pieces: Vec<PieceId>) -> FabricId {
        let snapshot = engine
            .apply(Command::AddFabric {
                preset: preset.into(),
                name: preset.into(),
                pieces,
            })
            .unwrap();
        project(&snapshot).fabrics.last().unwrap().id
    }

    fn fabrics(snapshot: &Snapshot) -> Vec<Option<FabricId>> {
        project(snapshot).pieces.iter().map(|p| p.fabric).collect()
    }

    #[test]
    fn colorways_keep_a_fabric_for_each_piece() {
        let (mut engine, pieces) = engine_with_pieces(2);
        let denim = add_fabric(&mut engine, "denim", pieces.clone());
        let snapshot = engine
            .apply(Command::AddColorway {
                name: "Colorway".into(),
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.addColorway"));
        let colorways = &project(&snapshot).colorways;
        let names: Vec<_> = colorways
            .iter()
            .map(|c| (c.name.as_str(), c.active))
            .collect();
        assert_eq!(names, [("Colorway 1", false), ("Colorway 2", true)]);
        let (first, second) = (colorways[0].id, colorways[1].id);
        // A change in colorway 2 stays in colorway 2.
        let silk = add_fabric(&mut engine, "silk-satin", vec![pieces[0]]);
        let snapshot = engine
            .apply(Command::SetColorway { colorway: first })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.switchColorway"));
        assert_eq!(fabrics(&snapshot), [Some(denim), Some(denim)]);
        let snapshot = engine
            .apply(Command::SetColorway { colorway: second })
            .unwrap();
        assert_eq!(fabrics(&snapshot), [Some(silk), Some(denim)]);
        // The same colorway again: no step.
        let revision = snapshot.revision;
        let again = engine
            .apply(Command::SetColorway { colorway: second })
            .unwrap();
        assert_eq!(again.revision, revision);
        // One undo step for each switch.
        let snapshot = engine.apply(Command::Undo).unwrap();
        assert_eq!(fabrics(&snapshot), [Some(denim), Some(denim)]);
        assert!(project(&snapshot).colorways[0].active);
        let snapshot = engine
            .apply(Command::RenameColorway {
                colorway: first,
                name: " Navy ".into(),
            })
            .unwrap();
        assert_eq!(project(&snapshot).colorways[0].name, "Navy");
        assert_eq!(snapshot.undo.as_deref(), Some("undo.renameColorway"));
        // A third one copies the active one.
        let snapshot = engine
            .apply(Command::AddColorway {
                name: "Colorway".into(),
            })
            .unwrap();
        let third = &project(&snapshot).colorways[2];
        assert_eq!((third.name.as_str(), third.active), ("Colorway 1", true));
        assert_eq!(fabrics(&snapshot), [Some(denim), Some(denim)]);
    }

    #[test]
    fn new_and_deleted_pieces_and_fabrics_follow_in_every_colorway() {
        let (mut engine, pieces) = engine_with_pieces(1);
        let denim = add_fabric(&mut engine, "denim", pieces.clone());
        engine
            .apply(Command::AddColorway {
                name: "Colorway".into(),
            })
            .unwrap();
        // A new piece goes into both colorways.
        let snapshot = engine
            .apply(Command::AddPiece {
                points: vec![
                    crate::geometry::Point::new(500.0, 0.0),
                    crate::geometry::Point::new(600.0, 0.0),
                    crate::geometry::Point::new(600.0, 100.0),
                ],
                name: "Piece".into(),
            })
            .unwrap();
        assert!(
            project(&snapshot)
                .colorways
                .iter()
                .all(|c| c.pieces.len() == 2)
        );
        // A deleted fabric goes out of colorway 1 too.
        let snapshot = engine
            .apply(Command::DeleteFabric { fabric: denim })
            .unwrap();
        assert!(
            project(&snapshot)
                .colorways
                .iter()
                .all(|c| c.pieces.iter().all(|e| e.fabric.is_none()))
        );
        let snapshot = engine
            .apply(Command::DeletePieces {
                pieces: vec![pieces[0]],
            })
            .unwrap();
        assert!(
            project(&snapshot)
                .colorways
                .iter()
                .all(|c| c.pieces.len() == 1)
        );
    }

    #[test]
    fn a_deleted_colorway_gives_the_look_of_its_neighbor() {
        let (mut engine, pieces) = engine_with_pieces(1);
        let add = Command::AddColorway {
            name: "Colorway".into(),
        };
        let snapshot = engine.apply(add).unwrap();
        let second = project(&snapshot).colorways[1].id;
        let denim = add_fabric(&mut engine, "denim", pieces.clone());
        let snapshot = engine
            .apply(Command::DeleteColorway { colorway: second })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.deleteColorway"));
        assert_eq!(fabrics(&snapshot), [None]);
        assert!(project(&snapshot).colorways[0].active);
        let only = project(&snapshot).colorways[0].id;
        // The last one: no colorways; the pieces keep their look.
        engine
            .apply(Command::SetPieceFabric {
                pieces: pieces.clone(),
                fabric: Some(denim),
            })
            .unwrap();
        let snapshot = engine
            .apply(Command::DeleteColorway { colorway: only })
            .unwrap();
        assert!(project(&snapshot).colorways.is_empty());
        assert_eq!(fabrics(&snapshot), [Some(denim)]);
        assert_eq!(
            engine
                .apply(Command::SetColorway { colorway: only })
                .unwrap_err(),
            CommandError::ColorwayNotFound(only)
        );
    }
}
