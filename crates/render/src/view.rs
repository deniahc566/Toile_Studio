//! The 2D view: which part of the pattern plane the canvas shows. Pure math, no GPU.
//!
//! Three spaces:
//! - pattern millimetres (x right, y down), the engine's units;
//! - CSS pixels from the top-left corner of the canvas: pointer events and layout;
//! - device pixels of the canvas backing store: what the GPU draws.
//!
//! The view keeps the millimetre point at the center of the canvas and the zoom (CSS px per mm).
//! It is UI state: it is not a command and not in the undo history.

use toile_engine::geometry::{Point, Rect};

/// CSS pixels per millimetre at zoom 1 ("100 %"): 96 CSS px per inch, so a pattern shows at its
/// real size on a screen with standard CSS pixels.
pub const CSS_PX_PER_MM: f64 = 96.0 / 25.4;
/// The smallest zoom (2 %): 3 m of pattern in about 230 CSS px.
pub const MIN_ZOOM: f64 = 0.02;
/// The largest zoom (6400 %): 1 mm is about 240 CSS px.
pub const MAX_ZOOM: f64 = 64.0;
/// The space around the pattern after "Zoom to fit", in CSS px (ticket 62: 16, was 24, so the
/// pattern fills more of a narrow iPad pane).
pub const FIT_PADDING: f64 = 16.0;

/// A position in CSS pixels from the top-left corner of the canvas.
pub type CssPoint = [f64; 2];

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// The pattern point at the center of the canvas, in mm.
    center: Point,
    /// CSS pixels per millimetre.
    scale: f64,
    /// The canvas content box, in CSS pixels.
    size: [f64; 2],
    /// The canvas backing store, in device pixels.
    pixels: [u32; 2],
}

impl Default for View {
    fn default() -> Self {
        Self::new()
    }
}

impl View {
    /// Zoom 100 %, the pattern origin at the center, no size yet.
    pub fn new() -> Self {
        Self {
            center: Point::default(),
            scale: CSS_PX_PER_MM,
            size: [0.0, 0.0],
            pixels: [0, 0],
        }
    }

    /// 1.0 is 100 %: the pattern shows at its real size in CSS units.
    pub fn zoom(&self) -> f64 {
        self.scale / CSS_PX_PER_MM
    }

    /// CSS pixels per millimetre.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn center(&self) -> Point {
        self.center
    }

    /// The canvas content box, in CSS pixels.
    pub fn size(&self) -> [f64; 2] {
        self.size
    }

    /// The canvas backing store, in device pixels.
    pub fn pixels(&self) -> [u32; 2] {
        self.pixels
    }

    /// False until the canvas has an area (for example, while its pane is hidden).
    pub fn has_area(&self) -> bool {
        self.size[0] > 0.0 && self.size[1] > 0.0 && self.pixels[0] > 0 && self.pixels[1] > 0
    }

    /// Device pixels per CSS pixel, on each axis. Usually both are `devicePixelRatio`; they are
    /// smaller if the backing store was clamped to the GPU's largest texture.
    pub fn pixel_ratio(&self) -> [f64; 2] {
        if !self.has_area() {
            return [1.0, 1.0];
        }
        [
            f64::from(self.pixels[0]) / self.size[0],
            f64::from(self.pixels[1]) / self.size[1],
        ]
    }

    /// Device pixels per millimetre, on each axis.
    pub fn device_scale(&self) -> [f64; 2] {
        let ratio = self.pixel_ratio();
        [self.scale * ratio[0], self.scale * ratio[1]]
    }

    /// Sets the canvas size. The pattern point at the center stays at the center, and the zoom
    /// does not change.
    pub fn set_size(&mut self, size: [f64; 2], pixels: [u32; 2]) {
        let valid = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
        self.size = [valid(size[0]), valid(size[1])];
        self.pixels = pixels;
    }

    /// Where `center` is drawn, in device pixels: the middle of the canvas, snapped down to a
    /// whole device pixel (ticket 62). So the lines fall on the same part of a pixel whether the
    /// canvas is an odd or an even number of pixels wide, and a line on a whole millimetre stays
    /// as sharp.
    pub fn origin(&self) -> [f64; 2] {
        [
            (f64::from(self.pixels[0]) * 0.5).floor(),
            (f64::from(self.pixels[1]) * 0.5).floor(),
        ]
    }

    /// The CSS position of a pattern point.
    pub fn to_css(&self, mm: Point) -> CssPoint {
        let center = self.css_center();
        [
            (mm.x - self.center.x) * self.scale + center[0],
            (mm.y - self.center.y) * self.scale + center[1],
        ]
    }

    /// The pattern point at a CSS position.
    pub fn to_mm(&self, css: CssPoint) -> Point {
        let center = self.css_center();
        Point::new(
            self.center.x + (css[0] - center[0]) / self.scale,
            self.center.y + (css[1] - center[1]) / self.scale,
        )
    }

    /// Moves the pattern with the pointer: `delta` is the pointer movement in CSS pixels.
    pub fn pan_by(&mut self, delta: CssPoint) {
        if delta.iter().all(|d| d.is_finite()) {
            self.center.x -= delta[0] / self.scale;
            self.center.y -= delta[1] / self.scale;
        }
    }

    /// Multiplies the zoom by `factor` (within the limits). The pattern point under `anchor`
    /// stays under it.
    pub fn zoom_at(&mut self, anchor: CssPoint, factor: f64) {
        if factor.is_finite() && factor > 0.0 {
            self.set_zoom_at(anchor, self.zoom() * factor);
        }
    }

    /// Sets the zoom (within the limits). The pattern point under `anchor` stays under it.
    pub fn set_zoom_at(&mut self, anchor: CssPoint, zoom: f64) {
        if !zoom.is_finite() || !anchor.iter().all(|v| v.is_finite()) {
            return;
        }
        let fixed = self.to_mm(anchor);
        self.scale = zoom.clamp(MIN_ZOOM, MAX_ZOOM) * CSS_PX_PER_MM;
        let moved = self.to_mm(anchor);
        self.center.x += fixed.x - moved.x;
        self.center.y += fixed.y - moved.y;
    }

    /// The CSS position of the center of the canvas (where `center` is drawn: [`View::origin`]).
    pub fn css_center(&self) -> CssPoint {
        if !self.has_area() {
            return [self.size[0] * 0.5, self.size[1] * 0.5];
        }
        let [x, y] = self.origin();
        let ratio = self.pixel_ratio();
        [x / ratio[0], y / ratio[1]]
    }

    /// Shows all of `bounds`, as large as possible, at the center of the canvas, with
    /// [`FIT_PADDING`] around it. `None` (no pattern) shows the origin at 100 %.
    pub fn fit(&mut self, bounds: Option<Rect>) {
        let Some(bounds) = bounds else {
            self.center = Point::default();
            self.scale = CSS_PX_PER_MM;
            return;
        };
        self.center = bounds.center();
        // A small canvas gets less padding, so the pattern is never smaller than half of it.
        let available = |size: f64| (size - 2.0 * FIT_PADDING).max(size * 0.5);
        let fit_x = available(self.size[0]) / bounds.width();
        let fit_y = available(self.size[1]) / bounds.height();
        let scale = fit_x.min(fit_y);
        if scale.is_finite() && scale > 0.0 {
            self.scale = (scale / CSS_PX_PER_MM).clamp(MIN_ZOOM, MAX_ZOOM) * CSS_PX_PER_MM;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9 * (1.0 + a.abs().max(b.abs()))
    }

    fn assert_point(actual: Point, expected: Point) {
        assert!(
            close(actual.x, expected.x) && close(actual.y, expected.y),
            "{actual:?} != {expected:?}"
        );
    }

    fn view(size: [f64; 2], ratio: f64) -> View {
        let mut view = View::new();
        view.set_size(size, [(size[0] * ratio) as u32, (size[1] * ratio) as u32]);
        view
    }

    #[test]
    fn the_center_is_on_a_whole_device_pixel_at_odd_and_even_widths() {
        // 479.5 x 301 CSS px at ratio 2: 959 x 602 device px. The middle, 479.5 device px, snaps to
        // 479; an even canvas is not moved.
        for (size, ratio, origin) in [
            ([479.5, 301.0], 2.0, [479.0, 301.0]),
            ([480.0, 300.0], 2.0, [480.0, 300.0]),
            ([479.0, 301.0], 1.0, [239.0, 150.0]),
        ] {
            let mut view = view(size, ratio);
            view.pan_by([12.25, -3.5]);
            assert_eq!(view.origin(), origin);
            let center = view.css_center();
            assert!(close(center[0] * ratio, origin[0]) && close(center[1] * ratio, origin[1]));
            // The pattern point at the center is drawn there, and a round trip gives it back.
            assert_point(view.to_mm(center), view.center());
            let point = Point::new(-120.5, 333.25);
            assert_point(view.to_mm(view.to_css(point)), point);
        }
    }

    #[test]
    fn zoom_one_is_real_size_in_css_pixels() {
        let view = view([800.0, 600.0], 2.0);
        assert_eq!(view.zoom(), 1.0);
        // 25.4 mm (one inch) is 96 CSS px, 192 device px at a ratio of 2.
        let a = view.to_css(Point::new(0.0, 0.0));
        let b = view.to_css(Point::new(25.4, 0.0));
        assert!(close(b[0] - a[0], 96.0));
        assert!(close(view.device_scale()[0] * 25.4, 192.0));
        assert_eq!(view.pixel_ratio(), [2.0, 2.0]);
    }

    #[test]
    fn mm_and_css_convert_both_ways() {
        let mut view = view([640.0, 480.0], 1.0);
        view.zoom_at([10.0, 20.0], 3.7);
        view.pan_by([-55.5, 12.25]);
        for mm in [
            Point::new(0.0, 0.0),
            Point::new(-120.5, 333.25),
            Point::new(1e4, -1e4),
        ] {
            assert_point(view.to_mm(view.to_css(mm)), mm);
        }
        // The center of the canvas shows the center point.
        assert_point(view.to_mm(view.css_center()), view.center());
    }

    #[test]
    fn y_goes_down_as_on_the_screen() {
        let view = view([100.0, 100.0], 1.0);
        assert!(view.to_css(Point::new(0.0, 10.0))[1] > view.to_css(Point::new(0.0, 0.0))[1]);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let mut view = view([800.0, 600.0], 1.5);
        view.pan_by([30.0, -40.0]);
        let pointer = [123.0, 456.0];
        let before = view.to_mm(pointer);
        view.zoom_at(pointer, 2.5);
        assert!(close(view.zoom(), 2.5));
        assert_point(view.to_mm(pointer), before);
        view.zoom_at(pointer, 0.1);
        assert_point(view.to_mm(pointer), before);
    }

    #[test]
    fn zoom_stays_within_the_limits() {
        let mut view = view([800.0, 600.0], 1.0);
        let pointer = [700.0, 100.0];
        let before = view.to_mm(pointer);
        view.zoom_at(pointer, 1e9);
        assert_eq!(view.zoom(), MAX_ZOOM);
        assert_point(view.to_mm(pointer), before);
        view.zoom_at(pointer, 1e-9);
        assert_eq!(view.zoom(), MIN_ZOOM);
        assert_point(view.to_mm(pointer), before);
        // Not a number, zero and negative factors change nothing.
        let same = view.clone();
        for factor in [f64::NAN, 0.0, -2.0, f64::INFINITY] {
            view.zoom_at(pointer, factor);
        }
        assert_eq!(view, same);
    }

    #[test]
    fn pan_moves_the_pattern_with_the_pointer() {
        let mut view = view([800.0, 600.0], 2.0);
        view.set_zoom_at(view.css_center(), 2.0);
        let mm = Point::new(50.0, 50.0);
        let before = view.to_css(mm);
        view.pan_by([15.0, -7.5]);
        let after = view.to_css(mm);
        assert!(close(after[0] - before[0], 15.0) && close(after[1] - before[1], -7.5));
    }

    #[test]
    fn fit_shows_the_bounds_at_the_center_with_padding() {
        let mut view = view([800.0, 600.0], 2.0);
        let bounds = Rect {
            min: Point::new(0.0, 80.0),
            max: Point::new(215.0, 450.0),
        };
        view.fit(Some(bounds));
        // The height limits the zoom: 370 mm in 600 - 2 × 16 CSS px.
        assert!(close(view.scale(), (600.0 - 2.0 * FIT_PADDING) / 370.0));
        let top_left = view.to_css(bounds.min);
        let bottom_right = view.to_css(bounds.max);
        assert!(close(top_left[1], FIT_PADDING) && close(bottom_right[1], 600.0 - FIT_PADDING));
        assert!(
            close(top_left[0] + bottom_right[0], 800.0),
            "centered horizontally"
        );

        // A wide shape: the width limits the zoom.
        let wide = Rect {
            min: Point::new(-1000.0, 0.0),
            max: Point::new(1000.0, 10.0),
        };
        view.fit(Some(wide));
        assert!(close(view.scale(), (800.0 - 2.0 * FIT_PADDING) / 2000.0));
    }

    #[test]
    fn fit_on_a_small_canvas_and_without_a_pattern() {
        let mut view = view([40.0, 40.0], 1.0);
        let bounds = Rect {
            min: Point::new(0.0, 0.0),
            max: Point::new(100.0, 100.0),
        };
        view.fit(Some(bounds));
        assert!(
            close(view.scale(), 0.2),
            "half of the canvas: {}",
            view.scale()
        );

        view.fit(None);
        assert_eq!((view.zoom(), view.center()), (1.0, Point::default()));

        // A point or a huge shape stays within the zoom limits.
        view.fit(Some(Rect::at(Point::new(5.0, 5.0))));
        assert_eq!(view.zoom(), 1.0, "no change for a shape without an area");
        view.fit(Some(Rect {
            min: Point::new(0.0, 0.0),
            max: Point::new(1e9, 1e9),
        }));
        assert_eq!(view.zoom(), MIN_ZOOM);
    }

    #[test]
    fn a_resize_keeps_the_center_and_the_zoom() {
        let mut view = view([800.0, 600.0], 1.0);
        view.zoom_at([100.0, 100.0], 3.0);
        let (center, zoom) = (view.center(), view.zoom());
        view.set_size([400.0, 900.0], [800, 1800]);
        assert_eq!((view.center(), view.zoom()), (center, zoom));
        assert_eq!(view.pixel_ratio(), [2.0, 2.0]);
        assert_point(view.to_mm(view.css_center()), center);
    }

    #[test]
    fn a_canvas_without_area() {
        let mut view = view([0.0, 300.0], 2.0);
        assert!(!view.has_area());
        assert_eq!(view.pixel_ratio(), [1.0, 1.0]);
        view.set_size([f64::NAN, -5.0], [0, 0]);
        assert_eq!(view.size(), [0.0, 0.0]);
    }

    #[test]
    fn a_clamped_backing_store_has_a_smaller_ratio() {
        let view = view([10000.0, 1000.0], 2.0);
        let mut clamped = view.clone();
        clamped.set_size(view.size(), [8192, 2000]);
        assert_eq!(clamped.pixel_ratio(), [0.8192, 2.0]);
    }
}
