//! Prints and logos (v2 ticket 11): uploaded images on the pieces.
//!
//! - A [`Print`] is an image that repeats on the fabric: one repeat is `repeat` mm wide (its height
//!   keeps the image's proportions), turned `angle` degrees from the grain (positive turns
//!   clockwise on the screen, as the grainline), moved by `offset` mm. It repeats in the fabric's
//!   own frame (the warp and the weft of each piece's grainline, from the pattern's origin), so
//!   two pieces that line up in the pattern with the same grain show one print across their seam.
//!   A piece has one print or none (`Piece::print`); a print can be on many pieces.
//! - A [`Logo`] is an image placed on one piece: its middle `x` mm right of and `y` mm below the
//!   top middle of the piece's bounding box (of the full piece, also for a folded piece), `width`
//!   mm wide, turned `angle` degrees. So a logo keeps its place from the top and the middle of the
//!   piece when the piece changes (a longer hem, another size), as a tech pack places it ("x cm
//!   from the centre front, y cm below the shoulder"), and it moves with the piece.
//!
//! Commands (one undo step each): [`Command::AddImage`] (with `usage`: only the image, a print
//! on pieces, or a logo on each piece), [`Command::AddPrint`], [`Command::EditPrint`],
//! [`Command::SetPiecePrint`], [`Command::DeletePrint`], [`Command::AddLogo`],
//! [`Command::SetLogo`], [`Command::DeleteLogos`], [`Command::DeleteImage`] (with its prints and
//! logos). After every change, [`Project::tidy_decorations`] drops the logos of deleted pieces
//! and keeps the colorways in step (`colorway.rs`).
//!
//! File (version 15): `"prints": [{ "id", "name", "image", "repeat", "angle", "offset": { "x",
//! "y" } }]`, `"logos": [{ "id", "piece", "image", "x", "y", "width", "angle" }]`, and a piece's
//! `"print"` (each written only when there is one).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::{IdSource, ImageId, LogoId, PieceId, PrintId};
use crate::image::{Image, ImageBytes, ImageError, ImageFormat, megabytes};
use crate::piece::clean_name;
use crate::project::Project;

/// The width of one repeat of a print, mm.
pub const REPEAT_RANGE: (f64, f64) = (5.0, 2000.0);
/// How far a print's offset moves it, mm (each of x and y).
pub const OFFSET_RANGE: (f64, f64) = (-1000.0, 1000.0);
/// The width of a logo, mm.
pub const LOGO_WIDTH_RANGE: (f64, f64) = (5.0, 1000.0);
/// How far a logo's middle is from the top middle of its piece, mm (each of x and y).
pub const LOGO_POSITION_RANGE: (f64, f64) = (-2000.0, 2000.0);
/// The pixel density that gives a new print its repeat width (dpi): a 1024 px image is 173 mm.
pub const PRINT_DPI: f64 = 150.0;

/// What `AddImage` does with the new image. Wire format: `"none"`, `"print"`, `"logo"`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageUsage {
    /// Only add it (the project's uploads).
    #[default]
    None,
    /// Make a print of it and put the print on the pieces.
    Print,
    /// Put a logo of it on each of the pieces.
    Logo,
}

/// A print of the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Print {
    pub id: PrintId,
    pub name: String,
    pub image: ImageId,
    /// The width of one repeat, mm.
    pub repeat: f64,
    /// Degrees from the grain, in (−180, 180]: positive turns clockwise on the screen.
    pub angle: f64,
    /// Moves the repeat, mm (in the fabric's frame: x along the weft, y along the warp).
    pub offset: Point,
}

/// A logo on a piece.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Logo {
    pub id: LogoId,
    pub piece: PieceId,
    pub image: ImageId,
    /// Its middle, mm right of (x) and below (y) the top middle of the piece's bounding box.
    pub x: f64,
    pub y: f64,
    /// Its width, mm (the height keeps the image's proportions).
    pub width: f64,
    /// Degrees in (−180, 180]: positive turns clockwise on the screen.
    pub angle: f64,
}

impl Logo {
    /// Its middle on the pattern, mm: `x` right of and `y` below the top middle of the piece's
    /// bounding box (of the full piece).
    pub fn center(&self, piece: &crate::piece::Piece) -> Point {
        let bounds = piece.full_path().bounds();
        Point::new(
            (bounds.min.x + bounds.max.x) / 2.0 + self.x,
            bounds.min.y + self.y,
        )
    }
}

/// One value of a print or a logo (for an error message).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintValue {
    Repeat,
    Angle,
    Offset,
    LogoWidth,
    LogoPosition,
}

/// The keys of the names of the values ([`PrintValue::key`]).
pub const VALUE_KEYS: &[&str] = &[
    "printValue.repeat",
    "printValue.angle",
    "printValue.offset",
    "printValue.logoWidth",
    "printValue.logoPosition",
];

impl PrintValue {
    pub fn key(self) -> &'static str {
        match self {
            Self::Repeat => "printValue.repeat",
            Self::Angle => "printValue.angle",
            Self::Offset => "printValue.offset",
            Self::LogoWidth => "printValue.logoWidth",
            Self::LogoPosition => "printValue.logoPosition",
        }
    }

    /// The range and the unit.
    pub fn range(self) -> ([f64; 2], &'static str) {
        match self {
            Self::Repeat => ([REPEAT_RANGE.0, REPEAT_RANGE.1], " mm"),
            Self::Angle => ([-180.0, 180.0], "°"),
            Self::Offset => ([OFFSET_RANGE.0, OFFSET_RANGE.1], " mm"),
            Self::LogoWidth => ([LOGO_WIDTH_RANGE.0, LOGO_WIDTH_RANGE.1], " mm"),
            Self::LogoPosition => ([LOGO_POSITION_RANGE.0, LOGO_POSITION_RANGE.1], " mm"),
        }
    }
}

/// An angle in degrees in (−180, 180], if it is a number.
pub fn turn_angle(angle: f64) -> Option<f64> {
    if !angle.is_finite() {
        return None;
    }
    let mut a = angle % 360.0;
    if a <= -180.0 {
        a += 360.0;
    } else if a > 180.0 {
        a -= 360.0;
    }
    Some(a + 0.0)
}

fn in_range(value: f64, (min, max): (f64, f64)) -> bool {
    value.is_finite() && min <= value && value <= max
}

/// A print's values, checked: (repeat, angle, offset).
fn check_print_values(
    repeat: f64,
    angle: f64,
    offset: Point,
) -> Result<(f64, f64, Point), PrintValue> {
    if !in_range(repeat, REPEAT_RANGE) {
        return Err(PrintValue::Repeat);
    }
    let angle = turn_angle(angle).ok_or(PrintValue::Angle)?;
    if !in_range(offset.x, OFFSET_RANGE) || !in_range(offset.y, OFFSET_RANGE) {
        return Err(PrintValue::Offset);
    }
    Ok((repeat, angle, offset))
}

/// A logo's values, checked: (x, y, width, angle).
fn check_logo_values(
    x: f64,
    y: f64,
    width: f64,
    angle: f64,
) -> Result<(f64, f64, f64, f64), PrintValue> {
    if !in_range(x, LOGO_POSITION_RANGE) || !in_range(y, LOGO_POSITION_RANGE) {
        return Err(PrintValue::LogoPosition);
    }
    if !in_range(width, LOGO_WIDTH_RANGE) {
        return Err(PrintValue::LogoWidth);
    }
    let angle = turn_angle(angle).ok_or(PrintValue::Angle)?;
    Ok((x, y, width, angle))
}

/// One image as the app shows it (the project's uploads). Wire format (camelCase).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSnapshot {
    pub id: ImageId,
    pub name: String,
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    /// The size of the file, bytes.
    pub bytes: usize,
    /// The prints and the logos that show it.
    pub prints: Vec<PrintId>,
    pub logos: Vec<LogoId>,
}

/// One print as the inspector shows it. Wire format (camelCase).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintSnapshot {
    pub id: PrintId,
    pub name: String,
    pub image: ImageId,
    pub repeat: f64,
    /// The height of one repeat, mm (the image's proportions).
    pub repeat_height: f64,
    pub angle: f64,
    pub offset: Point,
    /// The pieces that have it, in drawing order.
    pub pieces: Vec<PieceId>,
}

/// One logo as the inspector shows it. Wire format (camelCase).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoSnapshot {
    pub id: LogoId,
    pub piece: PieceId,
    pub image: ImageId,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    /// Mm (the image's proportions).
    pub height: f64,
    pub angle: f64,
}

impl Project {
    pub(crate) fn image(&self, id: ImageId) -> Option<&Image> {
        self.images.iter().find(|i| i.id == id)
    }

    pub(crate) fn print(&self, id: PrintId) -> Option<&Print> {
        self.prints.iter().find(|p| p.id == id)
    }

    /// The size of all the images, bytes.
    pub(crate) fn image_bytes(&self) -> usize {
        self.images.iter().map(|i| i.data.len()).sum()
    }

    /// The commands of images, prints and logos. Returns the label of the undo step, or `None`
    /// if nothing changed.
    pub(crate) fn apply_decoration(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::AddImage {
                name,
                bytes,
                usage,
                pieces,
            } => self.add_image(&name, bytes, usage, &pieces, ids).map(Some),
            Command::DeleteImage { image } => self.delete_image(image).map(Some),
            Command::AddPrint { image, pieces } => self.add_print(image, &pieces, ids).map(Some),
            Command::EditPrint {
                print,
                name,
                repeat,
                angle,
                offset,
            } => self.edit_print(print, &name, repeat, angle, offset),
            Command::SetPiecePrint { pieces, print } => self.set_piece_print(&pieces, print),
            Command::DeletePrint { print } => self.delete_print(print).map(Some),
            Command::AddLogo { image, pieces } => self.add_logos(image, &pieces, ids).map(Some),
            Command::SetLogo {
                logo,
                x,
                y,
                width,
                angle,
            } => self.set_logo(logo, x, y, width, angle),
            Command::DeleteLogos { logos } => self.delete_logos(&logos),
            other => unreachable!("not a print command: {other:?}"),
        }
    }

    fn piece_indices(&self, pieces: &[PieceId]) -> Result<Vec<usize>, CommandError> {
        pieces.iter().map(|&id| self.index_of(id)).collect()
    }

    fn add_image(
        &mut self,
        name: &str,
        bytes: ImageBytes,
        usage: ImageUsage,
        pieces: &[PieceId],
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let name = clean_name(name)?;
        self.piece_indices(pieces)?;
        let image = Image::from_file(ids.image(), name, bytes, self.image_bytes())
            .map_err(CommandError::ImageNotValid)?;
        let id = image.id;
        self.images.push(image);
        Ok(match usage {
            ImageUsage::None => "undo.addImage",
            ImageUsage::Print => self.add_print(id, pieces, ids)?,
            ImageUsage::Logo if pieces.is_empty() => "undo.addImage",
            ImageUsage::Logo => self.add_logos(id, pieces, ids)?,
        })
    }

    fn delete_image(&mut self, id: ImageId) -> Result<&'static str, CommandError> {
        let before = self.images.len();
        self.images.retain(|i| i.id != id);
        if self.images.len() == before {
            return Err(CommandError::ImageNotFound(id));
        }
        let prints: Vec<PrintId> = self
            .prints
            .iter()
            .filter(|p| p.image == id)
            .map(|p| p.id)
            .collect();
        for print in prints {
            self.delete_print(print)?;
        }
        self.logos.retain(|l| l.image != id);
        Ok("undo.deleteImage")
    }

    /// `name`, or "name 2", "name 3" … if a print has it.
    fn free_print_name(&self, name: &str) -> String {
        std::iter::once(name.to_owned())
            .chain((2..).map(|n| format!("{name} {n}")))
            .find(|candidate| self.prints.iter().all(|p| &p.name != candidate))
            .expect("a free name")
    }

    fn add_print(
        &mut self,
        image: ImageId,
        pieces: &[PieceId],
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let indices = self.piece_indices(pieces)?;
        let source = self
            .image(image)
            .ok_or(CommandError::ImageNotFound(image))?;
        // The image at PRINT_DPI, within the limits that a person sees on a garment.
        let repeat = (f64::from(source.width) / PRINT_DPI * 25.4).clamp(50.0, 500.0);
        let print = Print {
            id: ids.print(),
            name: self.free_print_name(&source.name),
            image,
            repeat: repeat.round(),
            angle: 0.0,
            offset: Point::new(0.0, 0.0),
        };
        let id = print.id;
        self.prints.push(print);
        for index in indices {
            Arc::make_mut(&mut self.pieces[index]).set_print(Some(id));
        }
        Ok("undo.addPrint")
    }

    fn edit_print(
        &mut self,
        id: PrintId,
        name: &str,
        repeat: f64,
        angle: f64,
        offset: Point,
    ) -> Result<Option<&'static str>, CommandError> {
        let index = self
            .prints
            .iter()
            .position(|p| p.id == id)
            .ok_or(CommandError::PrintNotFound(id))?;
        let name = clean_name(name)?;
        let (repeat, angle, offset) =
            check_print_values(repeat, angle, offset).map_err(CommandError::PrintValueNotValid)?;
        let print = &mut self.prints[index];
        let label = if print.repeat != repeat || print.angle != angle || print.offset != offset {
            "undo.changePrint"
        } else if print.name != name {
            "undo.renamePrint"
        } else {
            return Ok(None);
        };
        print.name = name;
        print.repeat = repeat;
        print.angle = angle;
        print.offset = offset;
        Ok(Some(label))
    }

    fn set_piece_print(
        &mut self,
        pieces: &[PieceId],
        print: Option<PrintId>,
    ) -> Result<Option<&'static str>, CommandError> {
        if let Some(id) = print
            && self.print(id).is_none()
        {
            return Err(CommandError::PrintNotFound(id));
        }
        let mut changed = false;
        for index in self.piece_indices(pieces)? {
            if self.pieces[index].print() != print {
                Arc::make_mut(&mut self.pieces[index]).set_print(print);
                changed = true;
            }
        }
        Ok(changed.then_some("undo.setPrint"))
    }

    fn delete_print(&mut self, id: PrintId) -> Result<&'static str, CommandError> {
        let before = self.prints.len();
        self.prints.retain(|p| p.id != id);
        if self.prints.len() == before {
            return Err(CommandError::PrintNotFound(id));
        }
        for piece in &mut self.pieces {
            if piece.print() == Some(id) {
                Arc::make_mut(piece).set_print(None);
            }
        }
        Ok("undo.deletePrint")
    }

    fn add_logos(
        &mut self,
        image: ImageId,
        pieces: &[PieceId],
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let indices = self.piece_indices(pieces)?;
        if self.image(image).is_none() {
            return Err(CommandError::ImageNotFound(image));
        }
        for index in indices {
            let piece = &self.pieces[index];
            let bounds = piece.full_path().bounds();
            // A chest logo: in the middle, a quarter of the piece down, at most 80 mm wide.
            let width = (bounds.width() * 0.4).clamp(LOGO_WIDTH_RANGE.0, 80.0);
            let y = (bounds.height() * 0.25).clamp(0.0, LOGO_POSITION_RANGE.1);
            self.logos.push(Logo {
                id: ids.logo(),
                piece: piece.id(),
                image,
                x: 0.0,
                y: y.round(),
                width: width.round(),
                angle: 0.0,
            });
        }
        Ok("undo.addLogo")
    }

    fn set_logo(
        &mut self,
        id: LogoId,
        x: f64,
        y: f64,
        width: f64,
        angle: f64,
    ) -> Result<Option<&'static str>, CommandError> {
        let index = self
            .logos
            .iter()
            .position(|l| l.id == id)
            .ok_or(CommandError::LogoNotFound(id))?;
        let (x, y, width, angle) =
            check_logo_values(x, y, width, angle).map_err(CommandError::PrintValueNotValid)?;
        let logo = &mut self.logos[index];
        if (logo.x, logo.y, logo.width, logo.angle) == (x, y, width, angle) {
            return Ok(None);
        }
        (logo.x, logo.y, logo.width, logo.angle) = (x, y, width, angle);
        Ok(Some("undo.changeLogo"))
    }

    fn delete_logos(&mut self, logos: &[LogoId]) -> Result<Option<&'static str>, CommandError> {
        for &id in logos {
            if !self.logos.iter().any(|l| l.id == id) {
                return Err(CommandError::LogoNotFound(id));
            }
        }
        let before = self.logos.len();
        self.logos.retain(|l| !logos.contains(&l.id));
        Ok(match before - self.logos.len() {
            0 => None,
            1 => Some("undo.deleteLogo"),
            _ => Some("undo.deleteLogos"),
        })
    }

    /// After every change: logos of pieces that are gone go, a piece's print that is gone goes,
    /// and the colorways follow (`colorway.rs`).
    pub(crate) fn tidy_decorations(&mut self) {
        let pieces: Vec<PieceId> = self.pieces.iter().map(|p| p.id()).collect();
        let images: Vec<ImageId> = self.images.iter().map(|i| i.id).collect();
        self.logos
            .retain(|l| pieces.contains(&l.piece) && images.contains(&l.image));
        for index in 0..self.pieces.len() {
            if let Some(print) = self.pieces[index].print()
                && self.print(print).is_none()
            {
                Arc::make_mut(&mut self.pieces[index]).set_print(None);
            }
        }
        self.tidy_colorways();
    }

    pub(crate) fn image_snapshots(&self) -> Vec<ImageSnapshot> {
        self.images
            .iter()
            .map(|image| ImageSnapshot {
                id: image.id,
                name: image.name.clone(),
                format: image.format,
                width: image.width,
                height: image.height,
                bytes: image.data.len(),
                prints: self
                    .prints
                    .iter()
                    .filter(|p| p.image == image.id)
                    .map(|p| p.id)
                    .collect(),
                logos: self
                    .logos
                    .iter()
                    .filter(|l| l.image == image.id)
                    .map(|l| l.id)
                    .collect(),
            })
            .collect()
    }

    pub(crate) fn print_snapshots(&self) -> Vec<PrintSnapshot> {
        self.prints
            .iter()
            .map(|print| PrintSnapshot {
                id: print.id,
                name: print.name.clone(),
                image: print.image,
                repeat: print.repeat,
                repeat_height: self
                    .image(print.image)
                    .map_or(print.repeat, |i| i.height_for(print.repeat)),
                angle: print.angle,
                offset: print.offset,
                pieces: self
                    .pieces
                    .iter()
                    .filter(|p| p.print() == Some(print.id))
                    .map(|p| p.id())
                    .collect(),
            })
            .collect()
    }

    pub(crate) fn logo_snapshots(&self) -> Vec<LogoSnapshot> {
        self.logos
            .iter()
            .map(|logo| LogoSnapshot {
                id: logo.id,
                piece: logo.piece,
                image: logo.image,
                x: logo.x,
                y: logo.y,
                width: logo.width,
                height: self
                    .image(logo.image)
                    .map_or(logo.width, |i| i.height_for(logo.width)),
                angle: logo.angle,
            })
            .collect()
    }

    /// Checks the images, prints and logos of a project file and cleans their names.
    pub(crate) fn check_decorations(&mut self) -> Result<(), String> {
        let mut used = 0;
        for image in &mut self.images {
            let id = image.id.0;
            image.name = clean_name(&image.name).map_err(|e| format!("image {id}: name: {e}"))?;
            let info = crate::image::check_file(image.data.as_slice())
                .map_err(|e| format!("image {id}: {e:?}"))?;
            if (info.format, info.width, info.height) != (image.format, image.width, image.height) {
                return Err(format!(
                    "image {id}: the data is a {:?} of {} × {} px",
                    info.format, info.width, info.height
                ));
            }
            used += image.data.len();
        }
        if used > crate::image::MAX_PROJECT_IMAGE_BYTES {
            return Err(format!("the images have {used} bytes"));
        }
        for print in &mut self.prints {
            let id = print.id.0;
            print.name = clean_name(&print.name).map_err(|e| format!("print {id}: name: {e}"))?;
            (print.repeat, print.angle, print.offset) =
                check_print_values(print.repeat, print.angle, print.offset)
                    .map_err(|value| format!("print {id}: the {} is not valid", value.key()))?;
        }
        for print in &self.prints {
            if self.image(print.image).is_none() {
                return Err(format!(
                    "print {}: image {} is not in the project",
                    print.id.0, print.image.0
                ));
            }
        }
        for logo in &mut self.logos {
            let id = logo.id.0;
            (logo.x, logo.y, logo.width, logo.angle) =
                check_logo_values(logo.x, logo.y, logo.width, logo.angle)
                    .map_err(|value| format!("logo {id}: the {} is not valid", value.key()))?;
        }
        for logo in &self.logos {
            if self.piece(logo.piece).is_none() || self.image(logo.image).is_none() {
                return Err(format!(
                    "logo {}: its piece or its image is not in the project",
                    logo.id.0
                ));
            }
        }
        for piece in &self.pieces {
            if let Some(print) = piece.print()
                && self.print(print).is_none()
            {
                return Err(format!(
                    "piece {}: print {} is not in the project",
                    piece.id().0,
                    print.0
                ));
            }
        }
        self.check_colorways()
    }

    /// The IDs of the images, prints, logos and colorways (for the unique ID check of a file).
    pub(crate) fn decoration_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.images
            .iter()
            .map(|i| i.id.0)
            .chain(self.prints.iter().map(|p| p.id.0))
            .chain(self.logos.iter().map(|l| l.id.0))
            .chain(
                std::iter::once(&self.looks)
                    .chain(self.designs.iter().map(|d| &d.looks))
                    .flat_map(|set| set.list.iter().map(|c| c.id.0)),
            )
    }

    /// True if two projects have the same images, prints, logos and colorways (a gesture).
    pub(crate) fn same_decorations(&self, other: &Project) -> bool {
        self.images == other.images
            && self.prints == other.prints
            && self.logos == other.logos
            && self.looks == other.looks
            && (self.designs.iter().map(|d| &d.looks)).eq(other.designs.iter().map(|d| &d.looks))
    }
}

impl CommandError {
    /// The message of an image that cannot go into the project.
    pub(crate) fn image_message(error: &ImageError) -> crate::message::Message {
        use crate::image::{MAX_IMAGE_BYTES, MAX_IMAGE_SIDE, MAX_PROJECT_IMAGE_BYTES};
        use crate::message::Message;
        match *error {
            ImageError::NotValid => Message::new("error.imageNotValid"),
            ImageError::TooLarge(bytes) => Message::new("error.imageTooLarge")
                .number("size", megabytes(bytes))
                .number("max", megabytes(MAX_IMAGE_BYTES)),
            ImageError::TooManyPixels(width, height) => Message::new("error.imageTooManyPixels")
                .number("width", f64::from(width))
                .number("height", f64::from(height))
                .number("max", f64::from(MAX_IMAGE_SIDE)),
            ImageError::ProjectFull(used) => Message::new("error.imagesFull")
                .number("used", megabytes(used))
                .number("max", megabytes(MAX_PROJECT_IMAGE_BYTES)),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::image::tests::png;
    use crate::{Engine, Snapshot};

    pub(crate) fn engine_with_pieces(count: usize) -> (Engine, Vec<PieceId>) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for i in 0..count {
            let x = i as f64 * 300.0;
            engine
                .apply(Command::AddPiece {
                    points: vec![
                        Point::new(x, 0.0),
                        Point::new(x + 200.0, 0.0),
                        Point::new(x + 200.0, 400.0),
                        Point::new(x, 400.0),
                    ],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        let ids = engine.pieces().map(|p| p.id()).collect();
        (engine, ids)
    }

    fn project(snapshot: &Snapshot) -> &crate::ProjectSnapshot {
        snapshot.project.as_ref().unwrap()
    }

    fn add_image(engine: &mut Engine, usage: ImageUsage, pieces: Vec<PieceId>) -> Snapshot {
        engine
            .apply(Command::AddImage {
                name: "Flowers".into(),
                bytes: ImageBytes::new(png(1024, 512, 100)),
                usage,
                pieces,
            })
            .unwrap()
    }

    #[test]
    fn an_upload_becomes_a_print_on_pieces_in_one_step() {
        let (mut engine, pieces) = engine_with_pieces(2);
        let snapshot = add_image(&mut engine, ImageUsage::Print, pieces.clone());
        let project = project(&snapshot);
        assert_eq!(snapshot.undo.as_deref(), Some("undo.addPrint"));
        assert_eq!(project.images.len(), 1);
        let image = &project.images[0];
        assert_eq!(
            (image.width, image.height, image.format),
            (1024, 512, ImageFormat::Png)
        );
        let print = &project.prints[0];
        assert_eq!(print.name, "Flowers");
        assert_eq!(print.image, image.id);
        // 1024 px at 150 dpi: 173 mm; its height keeps the image's proportions.
        assert_eq!(print.repeat, 173.0);
        assert_eq!(print.repeat_height, 86.5);
        assert_eq!(print.pieces, pieces);
        assert!(project.pieces.iter().all(|p| p.print == Some(print.id)));
        assert_eq!(image.prints, vec![print.id]);
        // One undo step takes both away.
        let snapshot = engine.apply(Command::Undo).unwrap();
        assert!(project_empty(&snapshot));
    }

    fn project_empty(snapshot: &Snapshot) -> bool {
        let project = project(snapshot);
        project.images.is_empty() && project.prints.is_empty()
    }

    #[test]
    fn a_print_has_a_repeat_an_angle_and_an_offset() {
        let (mut engine, pieces) = engine_with_pieces(1);
        let snapshot = add_image(&mut engine, ImageUsage::Print, pieces.clone());
        let print = project(&snapshot).prints[0].id;
        let edit = |repeat: f64, angle: f64, x: f64| Command::EditPrint {
            print,
            name: "Flowers".into(),
            repeat,
            angle,
            offset: Point::new(x, 0.0),
        };
        let snapshot = engine.apply(edit(250.0, 270.0, 10.0)).unwrap();
        let p = &project(&snapshot).prints[0];
        assert_eq!((p.repeat, p.angle, p.offset.x), (250.0, -90.0, 10.0));
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changePrint"));
        // The same values: no step.
        let revision = snapshot.revision;
        assert_eq!(
            engine.apply(edit(250.0, -90.0, 10.0)).unwrap().revision,
            revision
        );
        for (bad, value) in [
            (edit(2.0, 0.0, 0.0), PrintValue::Repeat),
            (edit(100.0, f64::NAN, 0.0), PrintValue::Angle),
            (edit(100.0, 0.0, 5000.0), PrintValue::Offset),
        ] {
            assert_eq!(
                engine.apply(bad).unwrap_err(),
                CommandError::PrintValueNotValid(value)
            );
        }
        let snapshot = engine
            .apply(Command::EditPrint {
                print,
                name: "Roses".into(),
                repeat: 250.0,
                angle: -90.0,
                offset: Point::new(10.0, 0.0),
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.renamePrint"));
        // Off the piece, then deleted.
        let snapshot = engine
            .apply(Command::SetPiecePrint {
                pieces: pieces.clone(),
                print: None,
            })
            .unwrap();
        assert_eq!(project(&snapshot).pieces[0].print, None);
        assert_eq!(snapshot.undo.as_deref(), Some("undo.setPrint"));
        engine
            .apply(Command::SetPiecePrint {
                pieces: pieces.clone(),
                print: Some(print),
            })
            .unwrap();
        let snapshot = engine.apply(Command::DeletePrint { print }).unwrap();
        assert_eq!(project(&snapshot).pieces[0].print, None);
        assert!(project(&snapshot).prints.is_empty());
        assert_eq!(project(&snapshot).images.len(), 1, "the image stays");
        assert_eq!(
            engine.apply(Command::DeletePrint { print }).unwrap_err(),
            CommandError::PrintNotFound(print)
        );
    }

    #[test]
    fn a_logo_keeps_its_place_from_the_top_middle_of_its_piece() {
        let (mut engine, pieces) = engine_with_pieces(2);
        let snapshot = add_image(&mut engine, ImageUsage::Logo, vec![pieces[0]]);
        assert_eq!(snapshot.undo.as_deref(), Some("undo.addLogo"));
        let logo = &project(&snapshot).logos[0];
        // 200 × 400 mm: 80 mm wide (0.4 × 200), 100 mm below the top, in the middle.
        assert_eq!(
            (logo.piece, logo.x, logo.y, logo.width),
            (pieces[0], 0.0, 100.0, 80.0)
        );
        assert_eq!(logo.height, 40.0);
        let id = logo.id;
        let snapshot = engine
            .apply(Command::SetLogo {
                logo: id,
                x: 30.0,
                y: 60.0,
                width: 50.0,
                angle: 15.0,
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changeLogo"));
        // A change of the piece (the hem moves down) keeps the logo's numbers: its place from the
        // top middle.
        let hem: Vec<_> = engine.pieces().next().unwrap().outline()[2..]
            .iter()
            .map(|s| s.start)
            .collect();
        let snapshot = engine
            .apply(Command::MovePoints {
                points: hem,
                delta: Point::new(0.0, 100.0),
            })
            .unwrap();
        let logo = &project(&snapshot).logos[0];
        assert_eq!(
            (logo.x, logo.y, logo.width, logo.angle),
            (30.0, 60.0, 50.0, 15.0)
        );
        assert_eq!(
            engine
                .apply(Command::SetLogo {
                    logo: id,
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    angle: 0.0
                })
                .unwrap_err(),
            CommandError::PrintValueNotValid(PrintValue::LogoWidth)
        );
        // A deleted piece takes its logos.
        let snapshot = engine
            .apply(Command::DeletePieces {
                pieces: vec![pieces[0]],
            })
            .unwrap();
        assert!(project(&snapshot).logos.is_empty());
        let snapshot = engine.apply(Command::Undo).unwrap();
        assert_eq!(project(&snapshot).logos.len(), 1);
        let snapshot = engine
            .apply(Command::DeleteLogos { logos: vec![id] })
            .unwrap();
        assert!(project(&snapshot).logos.is_empty());
        assert_eq!(snapshot.undo.as_deref(), Some("undo.deleteLogo"));
    }

    #[test]
    fn a_deleted_image_takes_its_prints_and_logos() {
        let (mut engine, pieces) = engine_with_pieces(1);
        let snapshot = add_image(&mut engine, ImageUsage::Print, pieces.clone());
        let image = project(&snapshot).images[0].id;
        engine
            .apply(Command::AddLogo {
                image,
                pieces: pieces.clone(),
            })
            .unwrap();
        let snapshot = engine.apply(Command::DeleteImage { image }).unwrap();
        let p = project(&snapshot);
        assert!(p.images.is_empty() && p.prints.is_empty() && p.logos.is_empty());
        assert_eq!(p.pieces[0].print, None);
        assert_eq!(snapshot.undo.as_deref(), Some("undo.deleteImage"));
    }

    #[test]
    fn images_over_the_limits_are_refused() {
        let (mut engine, _) = engine_with_pieces(1);
        let add = |bytes: Vec<u8>| Command::AddImage {
            name: "Big".into(),
            bytes: ImageBytes::new(bytes),
            usage: ImageUsage::None,
            pieces: vec![],
        };
        assert_eq!(
            engine.apply(add(b"GIF89a....".to_vec())).unwrap_err(),
            CommandError::ImageNotValid(ImageError::NotValid)
        );
        let error = engine.apply(add(png(8000, 10, 0))).unwrap_err();
        assert_eq!(error.message().key, "error.imageTooManyPixels");
        let large = png(64, 64, crate::image::MAX_IMAGE_BYTES);
        let error = engine.apply(add(large)).unwrap_err();
        assert_eq!(error.message().key, "error.imageTooLarge");
        // Four images of 4 MiB less a little fill the project; the fifth is refused.
        for _ in 0..4 {
            engine
                .apply(add(png(64, 64, crate::image::MAX_IMAGE_BYTES - 100)))
                .unwrap();
        }
        let error = engine.apply(add(png(64, 64, 1000))).unwrap_err();
        let message = error.message();
        assert_eq!(message.key, "error.imagesFull");
        assert_eq!(
            message.values.get("max"),
            Some(&crate::message::Value::Number(16.0))
        );
    }

    /// A version 15 file (v2 ticket 11): an image, a print on the front, a logo on the pocket,
    /// two colorways (the second active).
    const VERSION_15: &str = r#"{
  "format": "toile",
  "version": 15,
  "nextId": 16,
  "project": {
    "name": "Pocket",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 300.0, "y": 0.0 },
          "4": { "x": 300.0, "y": 400.0 },
          "5": { "x": 0.0, "y": 400.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "print": 12
      },
      {
        "id": 6,
        "name": "Pocket",
        "points": {
          "7": { "x": 400.0, "y": 0.0 },
          "8": { "x": 520.0, "y": 0.0 },
          "9": { "x": 520.0, "y": 140.0 },
          "10": { "x": 400.0, "y": 140.0 }
        },
        "outline": [
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } },
          { "start": 9, "curve": { "type": "line" } },
          { "start": 10, "curve": { "type": "line" } }
        ]
      }
    ],
    "images": [
      { "id": 11, "name": "Dots", "format": "png", "width": 4, "height": 2, "data": "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAYAAAAAAAAA" }
    ],
    "prints": [
      { "id": 12, "name": "Dots", "image": 11, "repeat": 120.0, "angle": 45.0, "offset": { "x": 10.0, "y": -5.0 } }
    ],
    "logos": [
      { "id": 13, "piece": 6, "image": 11, "x": 0.0, "y": 30.0, "width": 40.0, "angle": 0.0 }
    ],
    "colorways": [
      { "id": 14, "name": "Plain", "pieces": [{ "piece": 1 }, { "piece": 6 }] },
      { "id": 15, "name": "Dots", "pieces": [{ "piece": 1, "print": 12 }, { "piece": 6 }] }
    ],
    "colorway": 15
  }
}"#;

    #[test]
    fn the_version_15_file_opens_with_its_images_prints_logos_and_colorways() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_15.as_bytes()).unwrap();
        let p = project(&snapshot);
        assert_eq!(p.images[0].bytes, 33);
        assert_eq!(p.image_bytes, 33);
        assert_eq!((p.images[0].width, p.images[0].height), (4, 2));
        assert_eq!(p.prints[0].repeat_height, 60.0);
        assert_eq!(p.prints[0].pieces, [PieceId(1)]);
        assert_eq!(p.logos[0].height, 20.0);
        assert_eq!(p.pieces[0].print, Some(PrintId(12)));
        assert!(p.colorways[1].active);
        // Saved again: the same data, base64 too.
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        let fixture: serde_json::Value = serde_json::from_str(VERSION_15).unwrap();
        assert_eq!(file["version"], serde_json::json!(crate::FILE_VERSION));
        for key in ["images", "prints", "logos", "colorways", "colorway"] {
            assert_eq!(file["project"][key], fixture["project"][key], "{key}");
        }
        assert_eq!(file["project"]["pieces"][0]["print"], serde_json::json!(12));
        assert!(file["project"]["pieces"][1].get("print").is_none());
        // The plain colorway takes the print off.
        let snapshot = engine
            .apply(Command::SetColorway {
                colorway: crate::ColorwayId(14),
            })
            .unwrap();
        assert_eq!(project(&snapshot).pieces[0].print, None);
        // Damaged data: an image that is not what its header says, a print of no image, a logo of
        // no piece, an active colorway that is not there, an angle that is not a number.
        for (from, to) in [
            (r#""width": 4, "height": 2"#, r#""width": 5, "height": 2"#),
            (r#""format": "png""#, r#""format": "jpeg""#),
            ("iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAYAAAAAAAAA", "R0lGODlh"),
            (
                "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAYAAAAAAAAA",
                "not base64!",
            ),
            (r#""image": 11, "repeat""#, r#""image": 99, "repeat""#),
            (r#""piece": 6, "image""#, r#""piece": 99, "image""#),
            (r#""colorway": 15"#, r#""colorway": 99"#),
            (r#""repeat": 120.0"#, r#""repeat": 1.0"#),
            (
                r#""print": 12
      },"#,
                r#""print": 99
      },"#,
            ),
            (r#""id": 13,"#, r#""id": 12,"#),
        ] {
            let text = VERSION_15.replace(from, to);
            assert_ne!(text, VERSION_15, "{from}");
            assert!(
                matches!(
                    Engine::new().load(text.as_bytes()),
                    Err(crate::LoadError::Damaged(_))
                ),
                "{to}"
            );
        }
    }

    /// An older file (version 13, or 14 of v2 ticket 01) opens with no images, prints, logos or
    /// colorways, and is saved as version 15 without them.
    #[test]
    fn an_older_file_opens_with_no_images_prints_logos_or_colorways() {
        let start = VERSION_15.find("\n    \"images\"").unwrap();
        let end = VERSION_15.find("\n  }\n}").unwrap();
        for version in [13, 14] {
            let old = format!("{}{}", &VERSION_15[..start - 1], &VERSION_15[end..])
                .replace(",\n        \"print\": 12", "")
                .replace(r#""version": 15"#, &format!(r#""version": {version}"#));
            assert!(!old.contains("print") && !old.contains("image"), "{old}");
            let mut engine = Engine::new();
            let snapshot = engine.load(old.as_bytes()).unwrap();
            let p = project(&snapshot);
            assert!(p.images.is_empty() && p.prints.is_empty() && p.logos.is_empty());
            assert!(p.colorways.is_empty());
            assert_eq!(p.image_bytes, 0);
            assert!(p.pieces.iter().all(|piece| piece.print.is_none()));
            let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
            assert_eq!(file["version"], serde_json::json!(crate::FILE_VERSION));
            for key in ["images", "prints", "logos", "colorways", "colorway"] {
                assert!(file["project"].get(key).is_none(), "{key}");
            }
        }
    }

    #[test]
    fn add_image_takes_base64_in_json() {
        let command: Command = serde_json::from_value(serde_json::json!({
            "type": "addImage",
            "name": "Dots",
            "bytes": "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAYAAAAAAAAA",
            "usage": "print",
            "pieces": [1]
        }))
        .unwrap();
        assert_eq!(
            command,
            Command::AddImage {
                name: "Dots".into(),
                bytes: ImageBytes::new(png(4, 2, 0)),
                usage: ImageUsage::Print,
                pieces: vec![PieceId(1)],
            }
        );
        let command: Command = serde_json::from_value(serde_json::json!({
            "type": "editPrint", "print": 3, "name": "A", "repeat": 100.0, "angle": 0.0,
            "offset": { "x": 0.0, "y": 0.0 }
        }))
        .unwrap();
        assert!(matches!(command, Command::EditPrint { .. }));
    }

    #[test]
    fn a_logo_drag_is_one_step() {
        let (mut engine, pieces) = engine_with_pieces(1);
        let snapshot = add_image(&mut engine, ImageUsage::Logo, pieces);
        let logo = project(&snapshot).logos[0].id;
        engine.apply(Command::BeginGesture).unwrap();
        for x in [10.0, 20.0, 30.0] {
            engine
                .apply(Command::SetLogo {
                    logo,
                    x,
                    y: 100.0,
                    width: 80.0,
                    angle: 0.0,
                })
                .unwrap();
        }
        let snapshot = engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changeLogo"));
        let snapshot = engine.apply(Command::Undo).unwrap();
        assert_eq!(project(&snapshot).logos[0].x, 0.0);
        assert_eq!(snapshot.undo.as_deref(), Some("undo.addLogo"));
    }

    #[test]
    fn every_value_key_is_listed() {
        for value in [
            PrintValue::Repeat,
            PrintValue::Angle,
            PrintValue::Offset,
            PrintValue::LogoWidth,
            PrintValue::LogoPosition,
        ] {
            assert!(VALUE_KEYS.contains(&value.key()));
        }
    }

    #[test]
    fn an_angle_turns_into_one_turn() {
        assert_eq!(turn_angle(190.0), Some(-170.0));
        assert_eq!(turn_angle(-180.0), Some(180.0));
        assert_eq!(turn_angle(540.0), Some(180.0));
        assert_eq!(turn_angle(f64::INFINITY), None);
    }
}
