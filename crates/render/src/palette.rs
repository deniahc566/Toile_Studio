//! The colors and stroke widths of the 2D pattern view, from the design tokens.
//! See design-system/project/components/PatternCanvas: pieces have no fill (the grid shows
//! through), outlines are `canvas-outline` at `stroke-outline`.

use toile_tokens::{Rgba, Theme, dark, light, stroke};

/// A kind of line on the canvas. The value is its index in [`Palette::strokes`] and in the
/// shader's style table. Later tickets add seam allowance, internal lines, selection, seams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum StrokeStyle {
    /// A piece outline.
    Outline = 0,
}

/// The number of entries in the style table (the shader has the same number).
pub const STYLE_COUNT: usize = 16;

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
        strokes[StrokeStyle::Outline as usize] = Stroke {
            color: $theme::CANVAS_OUTLINE,
            width: stroke::OUTLINE,
        };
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
    }
}
