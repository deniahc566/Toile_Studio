//! The millimetre grid: which line spacing to draw at a zoom. Pure math; the shader draws it.
//!
//! The grid has lines every 10^n mm. The minor step is the smallest power of ten (1 mm or more)
//! whose lines are at least [`FADE_START`] CSS px apart; lines at 10 × and 100 × the minor step
//! are major. Near [`FADE_START`] the minor lines fade, and the 10 × lines change from the
//! minor to the major color at the same rate, so zooming never makes the grid jump.
//! At 100 % the minor step is 10 mm and the major step is 100 mm (the design system's grid).

/// Below this spacing (CSS px) a grid level is not drawn.
pub const FADE_START: f64 = 6.0;
/// From this spacing (CSS px) a grid level is fully drawn.
pub const FADE_END: f64 = 12.0;
/// The largest minor step is 10^MAX_LEVEL mm (100 m).
const MAX_LEVEL: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLevels {
    /// The distance between minor lines, in mm (a power of ten, 1 mm or more).
    pub minor_step: f64,
    /// 0 to 1: how much the minor lines show. The 10 × lines mix from the minor to the major
    /// color with the same value.
    pub minor_alpha: f64,
}

/// The grid levels for a zoom of `css_px_per_mm` CSS pixels per millimetre.
pub fn grid_levels(css_px_per_mm: f64) -> GridLevels {
    let mut level = 0;
    while level < MAX_LEVEL && 10f64.powi(level) * css_px_per_mm < FADE_START {
        level += 1;
    }
    let minor_step = 10f64.powi(level);
    GridLevels {
        minor_step,
        minor_alpha: smoothstep(FADE_START, FADE_END, minor_step * css_px_per_mm),
    }
}

/// The grid snap step at a zoom of `css_px_per_mm`, in mm: the minor grid step, so points snap to
/// the finest grid lines that the canvas shows.
pub fn snap_step(css_px_per_mm: f64) -> f64 {
    grid_levels(css_px_per_mm).minor_step
}

/// The width of a grid line in device pixels: one CSS pixel, rounded to whole device pixels
/// so that lines are sharp.
pub fn grid_line_width(pixel_ratio: f64) -> f64 {
    pixel_ratio.round().max(1.0)
}

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::CSS_PX_PER_MM;

    #[test]
    fn at_100_percent_minor_is_10_mm_and_fully_shown() {
        let levels = grid_levels(CSS_PX_PER_MM);
        assert_eq!(levels.minor_step, 10.0);
        assert_eq!(levels.minor_alpha, 1.0);
    }

    #[test]
    fn zoomed_in_the_grid_shows_millimetres() {
        assert_eq!(
            grid_levels(20.0),
            GridLevels {
                minor_step: 1.0,
                minor_alpha: 1.0
            }
        );
        let fading = grid_levels(8.0);
        assert_eq!(fading.minor_step, 1.0);
        assert!(fading.minor_alpha > 0.0 && fading.minor_alpha < 1.0);
    }

    #[test]
    fn zoomed_out_the_steps_get_larger() {
        assert_eq!(grid_levels(0.5).minor_step, 100.0);
        assert_eq!(grid_levels(0.05).minor_step, 1000.0);
        assert_eq!(grid_levels(1e-9).minor_step, 1e5, "the largest step");
    }

    #[test]
    fn the_grid_changes_continuously_with_the_zoom() {
        // Where the minor step changes, the old minor lines are invisible and the new minor
        // lines (the old 10 × lines) are fully shown in the minor color.
        let just_below = grid_levels(FADE_START - 1e-9);
        let at = grid_levels(FADE_START);
        assert_eq!(just_below.minor_step, 10.0);
        assert_eq!(at.minor_step, 1.0);
        assert!(at.minor_alpha < 1e-6);
        assert_eq!(just_below.minor_alpha, 1.0);
    }

    #[test]
    fn grid_lines_are_whole_device_pixels() {
        assert_eq!(grid_line_width(1.0), 1.0);
        assert_eq!(grid_line_width(1.25), 1.0);
        assert_eq!(grid_line_width(2.0), 2.0);
        assert_eq!(grid_line_width(3.0), 3.0);
        assert_eq!(grid_line_width(0.5), 1.0);
    }

    #[test]
    fn points_snap_to_the_minor_grid_step() {
        assert_eq!(snap_step(CSS_PX_PER_MM), 10.0, "100 %: 10 mm");
        assert_eq!(snap_step(CSS_PX_PER_MM * 8.0), 1.0, "800 %: 1 mm");
        assert_eq!(snap_step(0.5), 100.0);
    }
}
