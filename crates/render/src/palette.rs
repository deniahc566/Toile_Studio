//! The colors and stroke widths of the 2D pattern view, from the design tokens.
//! See design-system/project/components/PatternCanvas: pieces have no fill (the grid shows
//! through), outlines are `canvas-outline` at `stroke-outline`, the selection is
//! `selection-line` at `stroke-selection`, handles are squares filled with `canvas-bg`.

use toile_tokens::{Rgba, Theme, dark, light, stroke};

/// A kind of line or mark on the canvas. The value is its index in [`Palette::strokes`] and in
/// the shader's style table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum StrokeStyle {
    /// A piece outline, and the placed lines of the outline that the user draws now.
    Outline = 0,
    /// The outline of a selected piece.
    Selection = 1,
    /// The "rubber band" of the Draw tool: from the last point to the pointer.
    Draft = 2,
    /// A point handle (a square marker): its border color and outer size.
    Handle = 3,
    /// The inside of a handle.
    HandleFill = 4,
    /// The first point when a click there closes the outline: a larger handle.
    Target = 5,
    TargetFill = 6,
    /// A point of a selected piece (Select tool): a square with a `selection-line` border,
    /// filled with [`StrokeStyle::HandleFill`].
    PointHandle = 7,
    /// A selected point: a full `selection-line` square.
    PointSelected = 8,
    /// The line from a point to its curve handle.
    HandleLine = 9,
    /// A curve handle (control point): a round marker with a `selection-line` border.
    CurveHandle = 10,
    CurveHandleFill = 11,
    /// The marquee rectangle of the Select tool.
    Marquee = 12,
    /// An internal line (ticket 08): `canvas-internal` at `stroke-detail`.
    InternalLine = 13,
    /// A notch (ticket 08): `canvas-notch` at `stroke-outline`, a T into the piece.
    Notch = 14,
    /// The grainline (ticket 08): a double arrow in `axis-warp` at `stroke-outline`.
    Grainline = 15,
    /// The short cross mark of the grainline, in `axis-weft` at `stroke-outline`.
    GrainWeft = 16,
    /// An edge of a piece's triangle mesh (ticket 11, Show mesh): thin and dim, under the outlines.
    Mesh = 17,
    /// The cutting line of a piece with a seam allowance (ticket 07): `canvas-outline` at
    /// [`ALLOWANCE_OPACITY`], `stroke-detail`, dashed 4 3 px on the CPU (`toile-web`'s
    /// `pattern_allowance.rs`).
    Allowance = 18,
    /// The fold line of a folded piece (ticket 09): `canvas-internal` at `stroke-detail`, dashed
    /// 8 3 2 3 px on the CPU (`toile-web`'s `pattern_fold.rs`). Ticket 09 uses 22 to 25.
    FoldLine = 22,
    /// A line of the drafting step that "How it is drafted" shows (v2 ticket 14):
    /// `selection-line`, twice as wide as a selection.
    HighlightLine = 26,
    /// A point of that step: a full `selection-line` square of [`HIGHLIGHT_POINT_SIZE`].
    HighlightPoint = 27,
    // The preview of a pattern change (v2 ticket 29).
    /// A cut line: `selection-line`, thin.
    PreviewLine = 28,
    /// A new outline: `selection-line`, as wide as the outline.
    PreviewOutline = 29,
    /// The light fill of a new piece: `selection-line` at [`PREVIEW_FILL_OPACITY`].
    PreviewFill = 30,
    /// Over an outline as it is now, which makes it pale: the canvas background, wide.
    PreviewVeil = 31,
    // Seams (ticket 10): one style per color pair `seam-1` … `seam-8`, from 32. Ticket 08 uses
    // 13 to 16, ticket 11 uses 17, ticket 07 uses 18 (19 to 21 kept for it), ticket 09 uses 22
    // to 25, v2 ticket 14 uses 26 and 27, v2 ticket 29 uses 28 to 31.
    /// A seam band: [`SEAM_BAND_WIDTH`] px at [`SEAM_BAND_OPACITY`], drawn inside the edge (flag
    /// `SHIFT`). See [`SEAM_BANDS`].
    SeamBand1 = 32,
    SeamBand2 = 33,
    SeamBand3 = 34,
    SeamBand4 = 35,
    SeamBand5 = 36,
    SeamBand6 = 37,
    SeamBand7 = 38,
    SeamBand8 = 39,
    /// A seam direction arrow (flags `MARKER | ARROW`), [`SEAM_ARROW_SIZE`] px, solid. See
    /// [`SEAM_MARKS`].
    SeamMark1 = 40,
    SeamMark2 = 41,
    SeamMark3 = 42,
    SeamMark4 = 43,
    SeamMark5 = 44,
    SeamMark6 = 45,
    SeamMark7 = 46,
    SeamMark8 = 47,
}

/// The band style of each seam color pair: `SEAM_BANDS[color]` is `seam-{color + 1}`.
pub const SEAM_BANDS: [StrokeStyle; 8] = [
    StrokeStyle::SeamBand1,
    StrokeStyle::SeamBand2,
    StrokeStyle::SeamBand3,
    StrokeStyle::SeamBand4,
    StrokeStyle::SeamBand5,
    StrokeStyle::SeamBand6,
    StrokeStyle::SeamBand7,
    StrokeStyle::SeamBand8,
];

/// The arrow style of each seam color pair.
pub const SEAM_MARKS: [StrokeStyle; 8] = [
    StrokeStyle::SeamMark1,
    StrokeStyle::SeamMark2,
    StrokeStyle::SeamMark3,
    StrokeStyle::SeamMark4,
    StrokeStyle::SeamMark5,
    StrokeStyle::SeamMark6,
    StrokeStyle::SeamMark7,
    StrokeStyle::SeamMark8,
];

/// The width of a seam band, in CSS px (design system: "a 6 px band at 35 % inside the edge").
pub const SEAM_BAND_WIDTH: f32 = 6.0;
pub const SEAM_BAND_OPACITY: f32 = 0.35;
/// The length of a seam direction arrow, in CSS px.
pub const SEAM_ARROW_SIZE: f32 = 11.0;

/// The side of a point handle, in CSS px. With the outline width as its border.
pub const HANDLE_SIZE: f32 = 7.0;
/// The side of the handle of the first point when a click closes the outline, in CSS px.
pub const TARGET_SIZE: f32 = 13.0;
/// The side of a highlighted point (v2 ticket 14), in CSS px.
pub const HIGHLIGHT_POINT_SIZE: f32 = 11.0;
/// The opacity of the Draw tool's rubber band (like the seam allowance: outline at 60 %).
pub const DRAFT_OPACITY: f32 = 0.6;
/// The opacity of the seam allowance's cutting line (design system: outline at 60 %).
pub const ALLOWANCE_OPACITY: f32 = 0.6;
/// The opacity of the fill of a new piece in the preview of a pattern change.
pub const PREVIEW_FILL_OPACITY: f32 = 0.12;
/// How much of an outline as it is now the preview covers.
pub const PREVIEW_VEIL_OPACITY: f32 = 0.6;
/// The diameter of a curve handle, in CSS px.
pub const CURVE_HANDLE_SIZE: f32 = 7.0;

/// The number of entries in the style table (the shader has the same number).
pub const STYLE_COUNT: usize = 48;

/// The color and width of one [`StrokeStyle`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    /// Linear sRGB, straight alpha.
    pub color: Rgba,
    /// CSS pixels, at every zoom.
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Rgba,
    pub grid: Rgba,
    pub grid_major: Rgba,
    pub strokes: [Stroke; STYLE_COUNT],
}

macro_rules! palette {
    ($theme:ident) => {{
        let mut strokes = [Stroke {
            color: [0.0; 4],
            width: 0.0,
        }; STYLE_COUNT];
        let outline = $theme::CANVAS_OUTLINE;
        let mut set = |style: StrokeStyle, color: Rgba, width: f32| {
            strokes[style as usize] = Stroke { color, width };
        };
        set(StrokeStyle::Outline, outline, stroke::OUTLINE);
        set(
            StrokeStyle::Selection,
            $theme::SELECTION_LINE,
            stroke::SELECTION,
        );
        let [r, g, b, a] = outline;
        set(
            StrokeStyle::Draft,
            [r, g, b, a * DRAFT_OPACITY],
            stroke::DETAIL,
        );
        let accent = $theme::SELECTION_LINE;
        set(StrokeStyle::PreviewLine, accent, stroke::DETAIL);
        set(StrokeStyle::PreviewOutline, accent, stroke::OUTLINE);
        let faded = |[r, g, b, a]: Rgba, by: f32| [r, g, b, a * by];
        let fill = faded(accent, PREVIEW_FILL_OPACITY);
        set(StrokeStyle::PreviewFill, fill, 1.0);
        let veil = faded($theme::CANVAS_BG, PREVIEW_VEIL_OPACITY);
        set(StrokeStyle::PreviewVeil, veil, stroke::SELECTION + 2.0);
        set(StrokeStyle::Handle, outline, HANDLE_SIZE);
        set(
            StrokeStyle::HandleFill,
            $theme::CANVAS_BG,
            HANDLE_SIZE - 2.0 * stroke::OUTLINE,
        );
        set(StrokeStyle::Target, outline, TARGET_SIZE);
        set(
            StrokeStyle::TargetFill,
            $theme::CANVAS_BG,
            TARGET_SIZE - 2.0 * stroke::OUTLINE,
        );
        let selection = $theme::SELECTION_LINE;
        set(StrokeStyle::PointHandle, selection, HANDLE_SIZE);
        set(StrokeStyle::PointSelected, selection, HANDLE_SIZE);
        set(StrokeStyle::HandleLine, selection, stroke::DETAIL);
        set(StrokeStyle::CurveHandle, selection, CURVE_HANDLE_SIZE);
        set(
            StrokeStyle::CurveHandleFill,
            $theme::CANVAS_BG,
            CURVE_HANDLE_SIZE - 2.0 * stroke::OUTLINE,
        );
        set(StrokeStyle::Marquee, selection, stroke::DETAIL);
        set(
            StrokeStyle::HighlightLine,
            selection,
            2.0 * stroke::SELECTION,
        );
        set(StrokeStyle::HighlightPoint, selection, HIGHLIGHT_POINT_SIZE);
        let seams = [
            $theme::SEAM_1,
            $theme::SEAM_2,
            $theme::SEAM_3,
            $theme::SEAM_4,
            $theme::SEAM_5,
            $theme::SEAM_6,
            $theme::SEAM_7,
            $theme::SEAM_8,
        ];
        for (index, [r, g, b, a]) in seams.into_iter().enumerate() {
            set(
                SEAM_BANDS[index],
                [r, g, b, a * SEAM_BAND_OPACITY],
                SEAM_BAND_WIDTH,
            );
            set(SEAM_MARKS[index], [r, g, b, a], SEAM_ARROW_SIZE);
        }
        set(
            StrokeStyle::InternalLine,
            $theme::CANVAS_INTERNAL,
            stroke::DETAIL,
        );
        set(StrokeStyle::Notch, $theme::CANVAS_NOTCH, stroke::OUTLINE);
        set(StrokeStyle::Grainline, $theme::AXIS_WARP, stroke::OUTLINE);
        set(StrokeStyle::GrainWeft, $theme::AXIS_WEFT, stroke::OUTLINE);
        set(StrokeStyle::Mesh, $theme::CANVAS_MESH, stroke::DETAIL);
        set(
            StrokeStyle::Allowance,
            [r, g, b, a * ALLOWANCE_OPACITY],
            stroke::DETAIL,
        );
        set(
            StrokeStyle::FoldLine,
            $theme::CANVAS_INTERNAL,
            stroke::DETAIL,
        );
        Palette {
            background: $theme::CANVAS_BG,
            grid: $theme::CANVAS_GRID,
            grid_major: $theme::CANVAS_GRID_MAJOR,
            strokes,
        }
    }};
}

impl Palette {
    pub fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Dark => palette!(dark),
            Theme::Light => palette!(light),
        }
    }

    pub fn stroke(&self, style: StrokeStyle) -> Stroke {
        self.strokes[style as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_themes_use_their_canvas_tokens() {
        let dark = Palette::for_theme(Theme::Dark);
        let light = Palette::for_theme(Theme::Light);
        assert_eq!(dark.background, toile_tokens::dark::CANVAS_BG);
        assert_eq!(light.background, toile_tokens::light::CANVAS_BG);
        assert_eq!(light.grid_major, toile_tokens::light::CANVAS_GRID_MAJOR);
        assert_eq!(
            dark.stroke(StrokeStyle::Outline),
            Stroke {
                color: toile_tokens::dark::CANVAS_OUTLINE,
                width: 1.5
            }
        );
        assert_ne!(dark, light);
        assert_eq!(
            light.stroke(StrokeStyle::Selection),
            Stroke {
                color: toile_tokens::light::SELECTION_LINE,
                width: 2.0
            }
        );
        let draft = dark.stroke(StrokeStyle::Draft);
        assert_eq!(draft.color[3], 0.6);
        assert_eq!(draft.width, toile_tokens::stroke::DETAIL);
        // The seam allowance (ticket 07): the outline at 60 %, thin.
        let [r, g, b, a] = light.stroke(StrokeStyle::Outline).color;
        assert_eq!(
            light.stroke(StrokeStyle::Allowance),
            Stroke {
                color: [r, g, b, a * 0.6],
                width: toile_tokens::stroke::DETAIL
            }
        );
        assert_eq!(dark.stroke(StrokeStyle::HandleFill).color, dark.background);
        assert_eq!(dark.stroke(StrokeStyle::HandleFill).width, 4.0);
        // The Select tool's marks are in the selection color.
        for style in [
            StrokeStyle::PointHandle,
            StrokeStyle::PointSelected,
            StrokeStyle::HandleLine,
            StrokeStyle::CurveHandle,
            StrokeStyle::Marquee,
            StrokeStyle::HighlightLine,
            StrokeStyle::HighlightPoint,
        ] {
            assert_eq!(
                light.stroke(style).color,
                toile_tokens::light::SELECTION_LINE
            );
        }
        assert_eq!(
            light.stroke(StrokeStyle::CurveHandleFill).color,
            light.background
        );
        assert!((StrokeStyle::Mesh as usize) < StrokeStyle::SeamBand1 as usize);
        let mesh = dark.stroke(StrokeStyle::Mesh);
        assert_eq!(mesh.color, toile_tokens::dark::CANVAS_MESH);
        assert_eq!(mesh.width, toile_tokens::stroke::DETAIL);
    }

    #[test]
    fn seams_use_their_color_pairs() {
        let light = Palette::for_theme(Theme::Light);
        let dark = Palette::for_theme(Theme::Dark);
        let [r, g, b, _] = toile_tokens::light::SEAM_3;
        assert_eq!(
            light.stroke(SEAM_BANDS[2]),
            Stroke {
                color: [r, g, b, 0.35],
                width: 6.0
            }
        );
        assert_eq!(
            light.stroke(SEAM_MARKS[2]).color,
            toile_tokens::light::SEAM_3
        );
        assert_eq!(dark.stroke(SEAM_MARKS[7]).color, toile_tokens::dark::SEAM_8);
        assert_eq!(dark.stroke(SEAM_MARKS[0]).width, SEAM_ARROW_SIZE);
        assert_eq!(StrokeStyle::SeamMark8 as usize, STYLE_COUNT - 1);
        for (index, style) in SEAM_BANDS.iter().chain(&SEAM_MARKS).enumerate() {
            assert_eq!(*style as usize, 32 + index);
        }
    }

    #[test]
    fn internal_lines_notches_and_grainlines_use_their_tokens() {
        for (palette, internal, notch, warp, weft) in [
            (
                Palette::for_theme(Theme::Dark),
                toile_tokens::dark::CANVAS_INTERNAL,
                toile_tokens::dark::CANVAS_NOTCH,
                toile_tokens::dark::AXIS_WARP,
                toile_tokens::dark::AXIS_WEFT,
            ),
            (
                Palette::for_theme(Theme::Light),
                toile_tokens::light::CANVAS_INTERNAL,
                toile_tokens::light::CANVAS_NOTCH,
                toile_tokens::light::AXIS_WARP,
                toile_tokens::light::AXIS_WEFT,
            ),
        ] {
            let stroke = |color, width| Stroke { color, width };
            assert_eq!(
                palette.stroke(StrokeStyle::InternalLine),
                stroke(internal, toile_tokens::stroke::DETAIL)
            );
            assert_eq!(
                palette.stroke(StrokeStyle::Notch),
                stroke(notch, toile_tokens::stroke::OUTLINE)
            );
            assert_eq!(
                palette.stroke(StrokeStyle::Grainline),
                stroke(warp, toile_tokens::stroke::OUTLINE)
            );
            assert_eq!(
                palette.stroke(StrokeStyle::GrainWeft),
                stroke(weft, toile_tokens::stroke::OUTLINE)
            );
        }
        assert!((StrokeStyle::GrainWeft as usize) < StrokeStyle::SeamBand1 as usize);
    }

    #[test]
    fn the_fold_line_uses_the_internal_line_color() {
        for (palette, internal) in [
            (
                Palette::for_theme(Theme::Dark),
                toile_tokens::dark::CANVAS_INTERNAL,
            ),
            (
                Palette::for_theme(Theme::Light),
                toile_tokens::light::CANVAS_INTERNAL,
            ),
        ] {
            assert_eq!(
                palette.stroke(StrokeStyle::FoldLine),
                Stroke {
                    color: internal,
                    width: toile_tokens::stroke::DETAIL
                }
            );
        }
        assert_eq!(StrokeStyle::FoldLine as usize, 22);
    }
}
