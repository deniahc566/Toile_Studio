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
//! **Each design has its colorways** (v2 ticket 12; [`Colorways`]): they are about its pieces and
//! the pieces that are in no design, and the commands act on those of the design on screen. A
//! project without designs has its own.
//!
//! File (version 15): `"colorways": [{ "id", "name", "pieces": [{ "piece", "fabric", "print" }] }]`
//! and `"colorway"`: the ID of the active one (each written only when there are colorways; the
//! `fabric` and `print` of a piece only when it has one). Version 19: they are in each design
//! (`document.rs`, `colorways_of_the_designs`).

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

/// The colorways of one garment: of a design, or of a project without designs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Colorways {
    #[serde(rename = "colorways", default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) list: Vec<Colorway>,
    #[serde(rename = "colorway", default, skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<ColorwayId>,
}

impl Colorways {
    pub(crate) fn snapshots(&self) -> Vec<ColorwaySnapshot> {
        self.list
            .iter()
            .map(|c| ColorwaySnapshot {
                id: c.id,
                name: c.name.clone(),
                active: self.active == Some(c.id),
                pieces: c.pieces.clone(),
            })
            .collect()
    }

    /// "{name} n" with the smallest n that no colorway has ("Colorway 1").
    fn next_name(&self, name: &str) -> String {
        (1..)
            .map(|n| format!("{name} {n}"))
            .find(|candidate| self.list.iter().all(|c| &c.name != candidate))
            .expect("a free name")
    }

    fn has(&self, id: ColorwayId) -> bool {
        self.list.iter().any(|c| c.id == id)
    }

    /// Cleans the names of colorways read from a file and checks the active one.
    fn check(&mut self) -> Result<(), String> {
        for colorway in &mut self.list {
            colorway.name = clean_name(&colorway.name)
                .map_err(|e| format!("colorway {}: name: {e}", colorway.id.0))?;
        }
        if let Some(id) = self.active
            && !self.has(id)
        {
            return Err(format!(
                "the active colorway {} is not in the project",
                id.0
            ));
        }
        if self.active.is_none() && !self.list.is_empty() {
            return Err("the project has colorways and no active one".into());
        }
        Ok(())
    }

    /// Each colorway gets one entry for each piece of `look`, in its order, and no fabric or
    /// print that is gone; the active one has `look`.
    fn tidy(&mut self, look: &[ColorwayPiece], fabrics: &[FabricId], prints: &[PrintId]) {
        if self.list.is_empty() {
            self.active = None;
            return;
        }
        if self.active.is_none_or(|id| !self.has(id)) {
            self.active = Some(self.list[0].id);
        }
        let active = self.active;
        for colorway in &mut self.list {
            let pieces = if Some(colorway.id) == active {
                look.to_vec()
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

    /// The colorways of the design at `design`, or the project's.
    fn colorways_of(&mut self, design: Option<usize>) -> &mut Colorways {
        match design {
            Some(index) => &mut self.designs[index].looks,
            None => &mut self.looks,
        }
    }

    /// The colorways of what is on screen: the design's, or the project's without designs.
    pub(crate) fn shown_colorways(&self) -> &Colorways {
        self.shown_index()
            .map_or(&self.looks, |index| &self.designs[index].looks)
    }

    /// The look now of the pieces that the colorways of `design` are about: its pieces and those
    /// in no design; without a design, every piece.
    fn current_look(&self, design: Option<usize>) -> Vec<ColorwayPiece> {
        let other = |piece: PieceId| {
            design.is_some()
                && self.designs.iter().enumerate().any(|(index, d)| {
                    Some(index) != design && d.pieces.iter().any(|p| p.piece == piece)
                })
        };
        self.pieces
            .iter()
            .filter(|p| !other(p.id()))
            .map(|p| ColorwayPiece {
                piece: p.id(),
                fabric: p.fabric(),
                print: p.print(),
            })
            .collect()
    }

    /// The design (or the project: `None`) that has the colorway, and its index there.
    fn colorway_place(&self, id: ColorwayId) -> Result<(Option<usize>, usize), CommandError> {
        let at = |set: &Colorways| set.list.iter().position(|c| c.id == id);
        if let Some(index) = at(&self.looks) {
            return Ok((None, index));
        }
        self.designs
            .iter()
            .enumerate()
            .find_map(|(design, d)| at(&d.looks).map(|index| (Some(design), index)))
            .ok_or(CommandError::ColorwayNotFound(id))
    }

    fn add_colorway(
        &mut self,
        name: &str,
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let name = clean_name(name)?;
        let design = self.shown_index();
        let look = self.current_look(design);
        let set = self.colorways_of(design);
        if set.list.is_empty() {
            let first = Colorway {
                id: ids.colorway(),
                name: set.next_name(&name),
                pieces: look.clone(),
            };
            set.list.push(first);
        }
        let colorway = Colorway {
            id: ids.colorway(),
            name: set.next_name(&name),
            pieces: look,
        };
        set.active = Some(colorway.id);
        set.list.push(colorway);
        Ok("undo.addColorway")
    }

    fn rename_colorway(
        &mut self,
        id: ColorwayId,
        name: &str,
    ) -> Result<Option<&'static str>, CommandError> {
        let (design, index) = self.colorway_place(id)?;
        let name = clean_name(name)?;
        let colorway = &mut self.colorways_of(design).list[index];
        if colorway.name == name {
            return Ok(None);
        }
        colorway.name = name;
        Ok(Some("undo.renameColorway"))
    }

    fn set_colorway(&mut self, id: ColorwayId) -> Result<Option<&'static str>, CommandError> {
        let (design, index) = self.colorway_place(id)?;
        let set = self.colorways_of(design);
        if set.active == Some(id) {
            return Ok(None);
        }
        set.active = Some(id);
        let look = set.list[index].pieces.clone();
        self.wear(&look);
        Ok(Some("undo.switchColorway"))
    }

    /// The pieces get the fabrics and prints of `look`.
    fn wear(&mut self, look: &[ColorwayPiece]) {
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
        let (design, index) = self.colorway_place(id)?;
        let set = self.colorways_of(design);
        set.list.remove(index);
        if set.list.is_empty() {
            set.active = None;
        } else if set.active == Some(id) {
            let next = index.min(set.list.len() - 1);
            set.active = Some(set.list[next].id);
            let look = set.list[next].pieces.clone();
            self.wear(&look);
        }
        Ok("undo.deleteColorway")
    }

    /// After every change (`Project::tidy_decorations`): the colorways of the project and of each
    /// design follow their pieces ([`Colorways::tidy`]).
    pub(crate) fn tidy_colorways(&mut self) {
        let fabrics: Vec<FabricId> = self.fabrics.iter().map(|f| f.id).collect();
        let prints: Vec<PrintId> = self.prints.iter().map(|p| p.id).collect();
        for design in std::iter::once(None).chain((0..self.designs.len()).map(Some)) {
            let look = self.current_look(design);
            self.colorways_of(design).tidy(&look, &fabrics, &prints);
        }
    }

    /// Checks the colorways of a project file and cleans their names. The tidy step after the
    /// load makes the entries follow the pieces.
    pub(crate) fn check_colorways(&mut self) -> Result<(), String> {
        self.looks.check()?;
        for design in &mut self.designs {
            design.looks.check()?;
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
