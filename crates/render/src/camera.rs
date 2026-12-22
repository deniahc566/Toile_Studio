//! The 3D camera: a turntable orbit around a target point. Pure math, no GPU.
//!
//! World space is the glTF one: metres, y up, right-handed. The avatar stands on the floor
//! (y = 0) and faces +z; its left side is +x.
//!
//! The camera looks at `target` from `distance` metres away. `yaw` turns it around the vertical
//! axis through the target (0: in front of the avatar, at +z; π/2: at the avatar's left, +x) and
//! `pitch` lifts it (positive: above the target). It is UI state, like the 2D view: not a
//! command and not in the undo history.
//!
//! The projection is a perspective with reversed depth and no far plane: depth 1 at the near
//! plane, 0 at infinity. Clear depth to 0 and test with `Greater`.

use glam::{DMat4, DVec2, DVec3, Mat4};

/// The vertical field of view (about a 70 mm lens on full frame): little perspective distortion,
/// so a garment reads true.
pub const FOV_Y: f64 = 28.0 * std::f64::consts::PI / 180.0;
/// The closest the camera comes to the target, metres.
pub const MIN_DISTANCE: f64 = 0.3;
/// The farthest the camera goes from the target, metres.
pub const MAX_DISTANCE: f64 = 20.0;
/// The steepest view from above or below, radians (85°): the camera never turns over the top.
pub const MAX_PITCH: f64 = 85.0 * std::f64::consts::PI / 180.0;
/// The target stays within this distance of the origin (x and z) and this height range, so the
/// scene cannot be lost.
pub const TARGET_REACH: f64 = 10.0;
pub const TARGET_HEIGHT: [f64; 2] = [-2.0, 4.0];
/// Radians of orbit per CSS pixel of pointer movement.
pub const ORBIT_SPEED: f64 = 0.008;
/// The pitch of "Reset camera": a little from above, so the floor shows.
pub const HOME_PITCH: f64 = 6.0 * std::f64::consts::PI / 180.0;
/// The space around the scene after "Reset camera", as a fraction of the canvas.
pub const FIT_MARGIN: f64 = 0.08;

/// The near plane, metres: close enough for the closest camera, far enough for depth precision.
fn near_plane(distance: f64) -> f64 {
    (distance * 0.05).clamp(0.01, 0.1)
}

/// A CSS pixel position from the top-left corner of the canvas.
pub type CssPoint = [f64; 2];

/// The four standard views. The names are the avatar's sides: "Left view" shows its left side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewPreset {
    Front,
    Back,
    Left,
    Right,
}

impl ViewPreset {
    /// The camera yaw of the view.
    pub fn yaw(self) -> f64 {
        use std::f64::consts::{FRAC_PI_2, PI};
        match self {
            ViewPreset::Front => 0.0,
            ViewPreset::Back => PI,
            ViewPreset::Left => FRAC_PI_2,
            ViewPreset::Right => -FRAC_PI_2,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "front" => ViewPreset::Front,
            "back" => ViewPreset::Back,
            "left" => ViewPreset::Left,
            "right" => ViewPreset::Right,
            _ => return None,
        })
    }
}

/// What "Reset camera" frames: a box in world space (usually the avatar).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub min: DVec3,
    pub max: DVec3,
}

impl Default for Frame {
    /// A 1.75 m person at the origin, before the avatar loads.
    fn default() -> Self {
        Self {
            min: DVec3::new(-0.65, 0.0, -0.2),
            max: DVec3::new(0.65, 1.75, 0.2),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrbitCamera {
    target: DVec3,
    yaw: f64,
    pitch: f64,
    distance: f64,
    /// The canvas content box, CSS px.
    size: [f64; 2],
    /// The canvas backing store, device px.
    pixels: [u32; 2],
    /// What "Reset camera" shows.
    home: Frame,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self::new()
    }
}

impl OrbitCamera {
    /// The home view of the default frame, no size yet.
    pub fn new() -> Self {
        let mut camera = Self {
            target: DVec3::ZERO,
            yaw: 0.0,
            pitch: HOME_PITCH,
            distance: 4.0,
            size: [0.0, 0.0],
            pixels: [0, 0],
            home: Frame::default(),
        };
        camera.reset();
        camera
    }

    pub fn target(&self) -> DVec3 {
        self.target
    }

    /// Radians, in (-π, π].
    pub fn yaw(&self) -> f64 {
        self.yaw
    }

    /// Radians, within ±[`MAX_PITCH`].
    pub fn pitch(&self) -> f64 {
        self.pitch
    }

    /// Metres from the target.
    pub fn distance(&self) -> f64 {
        self.distance
    }

    pub fn size(&self) -> [f64; 2] {
        self.size
    }

    pub fn pixels(&self) -> [u32; 2] {
        self.pixels
    }

    /// False until the canvas has an area (for example, while its pane or tab is hidden).
    pub fn has_area(&self) -> bool {
        self.size[0] > 0.0 && self.size[1] > 0.0 && self.pixels[0] > 0 && self.pixels[1] > 0
    }

    /// Sets the canvas size. The camera does not move; the picture keeps its vertical extent.
    pub fn set_size(&mut self, size: [f64; 2], pixels: [u32; 2]) {
        let valid = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
        self.size = [valid(size[0]), valid(size[1])];
        self.pixels = pixels;
    }

    /// Device pixels per CSS pixel (vertical).
    pub fn pixel_ratio(&self) -> f64 {
        if self.has_area() {
            f64::from(self.pixels[1]) / self.size[1]
        } else {
            1.0
        }
    }

    fn aspect(&self) -> f64 {
        if self.has_area() {
            self.size[0] / self.size[1]
        } else {
            1.0
        }
    }

    /// The unit vector from the target to the camera.
    pub fn backward(&self) -> DVec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        DVec3::new(cp * sy, sp, cp * cy)
    }

    /// The camera position.
    pub fn eye(&self) -> DVec3 {
        self.target + self.backward() * self.distance
    }

    /// The screen axes in world space: right and up (unit vectors).
    pub fn basis(&self) -> (DVec3, DVec3) {
        let forward = -self.backward();
        let right = DVec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let up = right.cross(forward);
        (right, up)
    }

    /// World metres per CSS pixel on the plane through the target, facing the camera.
    pub fn metres_per_css_px(&self) -> f64 {
        let height = if self.has_area() { self.size[1] } else { 1.0 };
        2.0 * self.distance * (FOV_Y * 0.5).tan() / height
    }

    pub fn view_matrix(&self) -> DMat4 {
        DMat4::look_at_rh(self.eye(), self.target, DVec3::Y)
    }

    /// Reversed depth, infinite far plane, WebGPU clip space (depth 0 to 1).
    pub fn projection_matrix(&self) -> DMat4 {
        DMat4::perspective_infinite_reverse_rh(FOV_Y, self.aspect(), near_plane(self.distance))
    }

    pub fn view_projection(&self) -> DMat4 {
        self.projection_matrix() * self.view_matrix()
    }

    /// The same, in f32 for the GPU. The view is computed in f64 first, so a far target does
    /// not shake.
    pub fn view_projection_f32(&self) -> Mat4 {
        self.view_projection().as_mat4()
    }

    /// The CSS position of a world point and its depth (1 at the near plane, toward 0 far away),
    /// or `None` if the point is behind the camera.
    pub fn project(&self, world: DVec3) -> Option<(CssPoint, f64)> {
        let clip = self.view_projection() * world.extend(1.0);
        if clip.w <= 1e-9 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some((
            [
                (ndc.x + 1.0) * 0.5 * self.size[0],
                (1.0 - ndc.y) * 0.5 * self.size[1],
            ],
            ndc.z,
        ))
    }

    /// The ray from the camera through a CSS position: origin (the eye) and unit direction.
    /// For picking (cloth drag, arrangement points).
    pub fn ray(&self, css: CssPoint) -> (DVec3, DVec3) {
        let offset = self.css_offset(css);
        let (right, up) = self.basis();
        let scale = self.metres_per_css_px();
        let through = self.target + (right * offset.x + up * offset.y) * scale;
        let eye = self.eye();
        (eye, (through - eye).normalize())
    }

    /// The CSS position relative to the canvas center, y up.
    fn css_offset(&self, css: CssPoint) -> DVec2 {
        DVec2::new(css[0] - self.size[0] * 0.5, self.size[1] * 0.5 - css[1])
    }

    /// Turns the camera around the target by a pointer movement in CSS px: right turns the
    /// avatar to the right (the camera goes left), down shows it more from above.
    pub fn orbit_by(&mut self, dx: f64, dy: f64) {
        if !(dx.is_finite() && dy.is_finite()) {
            return;
        }
        self.yaw = wrap_angle(self.yaw - dx * ORBIT_SPEED);
        self.pitch = (self.pitch + dy * ORBIT_SPEED).clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// Moves the scene with the pointer (in the view plane through the target): the point under
    /// the pointer stays under it.
    pub fn pan_by(&mut self, dx: f64, dy: f64) {
        if !(dx.is_finite() && dy.is_finite()) {
            return;
        }
        let (right, up) = self.basis();
        let scale = self.metres_per_css_px();
        self.set_target(self.target - right * (dx * scale) + up * (dy * scale));
    }

    /// Moves the camera toward the target (`factor` > 1) or away from it, within the limits.
    /// The point under `anchor` (CSS px) on the plane through the target stays under it.
    pub fn zoom_at(&mut self, anchor: CssPoint, factor: f64) {
        if !(factor.is_finite() && factor > 0.0 && anchor.iter().all(|v| v.is_finite())) {
            return;
        }
        let before = self.metres_per_css_px();
        self.distance = (self.distance / factor).clamp(MIN_DISTANCE, MAX_DISTANCE);
        let after = self.metres_per_css_px();
        let offset = self.css_offset(anchor);
        let (right, up) = self.basis();
        self.set_target(self.target + (right * offset.x + up * offset.y) * (before - after));
    }

    /// Looks at the target from one side, level. Keeps the target and the distance.
    pub fn set_view(&mut self, preset: ViewPreset) {
        self.yaw = preset.yaw();
        self.pitch = 0.0;
    }

    /// Looks at `target` from `distance` metres, turned by `yaw` and `pitch` radians (a still of
    /// v2 ticket 10).
    pub fn look_from(&mut self, target: DVec3, yaw: f64, pitch: f64, distance: f64) {
        if !(yaw.is_finite() && pitch.is_finite() && distance.is_finite()) {
            return;
        }
        self.set_target(target);
        self.yaw = wrap_angle(yaw);
        self.pitch = pitch.clamp(-MAX_PITCH, MAX_PITCH);
        self.distance = distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
    }

    /// What "Reset camera" shows: the box of the avatar.
    pub fn home(&self) -> Frame {
        self.home
    }

    /// Sets what "Reset camera" shows (the avatar bounds).
    pub fn set_home(&mut self, home: Frame) {
        if home.min.is_finite() && home.max.is_finite() && home.min.cmple(home.max).all() {
            self.home = home;
        }
    }

    /// The front of the home frame, a little from above, as large as the canvas allows with a
    /// margin.
    pub fn reset(&mut self) {
        let Frame { min, max } = self.home;
        self.target = (min + max) * 0.5;
        self.yaw = 0.0;
        self.pitch = HOME_PITCH;
        // Fit the box's bounding sphere's vertical and horizontal extents seen from the front.
        let half = (max - min) * 0.5;
        let tan_y = (FOV_Y * 0.5).tan() * (1.0 - 2.0 * FIT_MARGIN);
        let tan_x = tan_y * self.aspect();
        let fit_y = half.y / tan_y;
        let fit_x = half.x / tan_x;
        // Plus the half depth: the near face of the box is closer than the target.
        let distance = fit_x.max(fit_y) + half.z;
        self.distance = distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
    }

    fn set_target(&mut self, target: DVec3) {
        if !target.is_finite() {
            return;
        }
        let horizontal = DVec2::new(target.x, target.z);
        let length = horizontal.length();
        let horizontal = if length > TARGET_REACH {
            horizontal * (TARGET_REACH / length)
        } else {
            horizontal
        };
        self.target = DVec3::new(
            horizontal.x,
            target.y.clamp(TARGET_HEIGHT[0], TARGET_HEIGHT[1]),
            horizontal.y,
        );
    }
}

/// An angle in (-π, π].
fn wrap_angle(angle: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    let wrapped = (angle + PI).rem_euclid(TAU) - PI;
    if wrapped <= -PI {
        wrapped + TAU
    } else {
        wrapped
    }
}

/// The light that the shader uses: a key light from the upper left behind the camera, so the
/// avatar reads well from every side. World space, unit vector toward the light.
pub fn key_light(camera: &OrbitCamera) -> DVec3 {
    let (right, up) = camera.basis();
    (camera.backward() * 0.75 + up * 0.55 - right * 0.45).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    fn camera(size: [f64; 2], ratio: f64) -> OrbitCamera {
        let mut camera = OrbitCamera::new();
        camera.set_size(size, [(size[0] * ratio) as u32, (size[1] * ratio) as u32]);
        camera.reset();
        camera
    }

    fn close(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    fn assert_vec(actual: DVec3, expected: DVec3, tolerance: f64) {
        assert!(
            (actual - expected).abs().max_element() <= tolerance,
            "{actual} != {expected}"
        );
    }

    #[test]
    fn the_home_view_shows_the_avatar_from_the_front_with_a_margin() {
        let camera = camera([600.0, 800.0], 2.0);
        assert_eq!(camera.yaw(), 0.0);
        assert_eq!(camera.pitch(), HOME_PITCH);
        assert_vec(camera.target(), DVec3::new(0.0, 0.875, 0.0), 1e-12);
        // The camera is in front (+z) and a little above.
        let eye = camera.eye();
        assert!(eye.z > 3.0 && eye.y > camera.target().y, "{eye}");
        // Head and feet are on the canvas, near the top and bottom (within the margin).
        let frame = Frame::default();
        let (head, _) = camera.project(DVec3::new(0.0, frame.max.y, 0.0)).unwrap();
        let (feet, _) = camera.project(DVec3::new(0.0, 0.0, 0.0)).unwrap();
        assert!(head[1] > 0.0 && feet[1] < 800.0, "{head:?} {feet:?}");
        let height = feet[1] - head[1];
        assert!(height > 800.0 * 0.75 && height < 800.0, "{height}");
        // The hands fit the width too.
        for x in [frame.min.x, frame.max.x] {
            let (hand, _) = camera.project(DVec3::new(x, 1.0, 0.0)).unwrap();
            assert!(hand[0] > 0.0 && hand[0] < 600.0, "{hand:?}");
        }
    }

    #[test]
    fn a_narrow_canvas_moves_the_camera_back_to_fit_the_width() {
        let wide = camera([1200.0, 800.0], 1.0);
        let narrow = camera([300.0, 800.0], 1.0);
        assert!(narrow.distance() > wide.distance() * 1.5);
        let (hand, _) = narrow.project(DVec3::new(0.65, 1.0, 0.0)).unwrap();
        assert!(hand[0] < 300.0 && hand[0] > 250.0, "{hand:?}");
    }

    #[test]
    fn project_and_ray_agree() {
        let mut camera = camera([640.0, 480.0], 1.5);
        camera.orbit_by(123.0, -45.0);
        camera.pan_by(30.0, 20.0);
        camera.zoom_at([100.0, 50.0], 1.7);
        for point in [
            DVec3::new(0.1, 1.2, 0.05),
            DVec3::new(-0.4, 0.3, -0.2),
            camera.target(),
        ] {
            let (css, depth) = camera.project(point).unwrap();
            assert!(depth > 0.0 && depth < 1.0);
            let (origin, direction) = camera.ray(css);
            // The point is on the ray.
            let along = (point - origin).dot(direction);
            assert_vec(origin + direction * along, point, 1e-9);
        }
        // The target is at the center of the canvas.
        let (center, _) = camera.project(camera.target()).unwrap();
        assert!(close(center[0], 320.0, 1e-9) && close(center[1], 240.0, 1e-9));
        // Points behind the camera do not project.
        let behind = camera.eye() + camera.backward();
        assert_eq!(camera.project(behind), None);
    }

    #[test]
    fn reversed_depth_is_larger_for_closer_points() {
        let camera = camera([500.0, 500.0], 1.0);
        let near = camera.project(DVec3::new(0.0, 1.0, 0.2)).unwrap().1;
        let far = camera.project(DVec3::new(0.0, 1.0, -0.2)).unwrap().1;
        assert!(near > far && far > 0.0, "{near} {far}");
    }

    #[test]
    fn orbit_turns_around_the_target_at_the_same_distance() {
        let mut camera = camera([800.0, 600.0], 1.0);
        let target = camera.target();
        let distance = camera.distance();
        // Drag right: the camera goes to the avatar's right side (-x): the avatar turns right.
        camera.orbit_by(100.0, 0.0);
        assert!(camera.eye().x < 0.0);
        assert!(close(camera.yaw(), -100.0 * ORBIT_SPEED, 1e-12));
        // Drag down: the camera goes up.
        let before = camera.eye().y;
        camera.orbit_by(0.0, 50.0);
        assert!(camera.eye().y > before);
        assert_eq!(camera.target(), target);
        assert!(close(camera.eye().distance(target), distance, 1e-9));
    }

    #[test]
    fn pitch_stops_before_the_pole_and_yaw_wraps() {
        let mut camera = camera([800.0, 600.0], 1.0);
        camera.orbit_by(0.0, 1e6);
        assert_eq!(camera.pitch(), MAX_PITCH);
        camera.orbit_by(0.0, -1e7);
        assert_eq!(camera.pitch(), -MAX_PITCH);
        for _ in 0..100 {
            camera.orbit_by(97.0, 0.0);
            assert!(camera.yaw() > -PI && camera.yaw() <= PI);
        }
        // Not-a-number input changes nothing.
        let same = camera.clone();
        camera.orbit_by(f64::NAN, 1.0);
        camera.pan_by(1.0, f64::INFINITY);
        camera.zoom_at([f64::NAN, 0.0], 2.0);
        assert_eq!(camera, same);
        assert!(close(wrap_angle(3.0 * PI), PI, 1e-12));
        assert!(close(wrap_angle(-PI), PI, 1e-12));
    }

    #[test]
    fn pan_moves_the_scene_with_the_pointer() {
        let mut camera = camera([800.0, 600.0], 2.0);
        camera.orbit_by(70.0, 30.0);
        let old_target = camera.target();
        let (before, _) = camera.project(old_target).unwrap();
        camera.pan_by(40.0, -25.0);
        // The new target is at the center; the old one moved with the pointer.
        let (center, _) = camera.project(camera.target()).unwrap();
        assert!(close(center[0], before[0], 1e-9) && close(center[1], before[1], 1e-9));
        let (moved, _) = camera.project(old_target).unwrap();
        assert!(close(moved[0] - before[0], 40.0, 1e-6), "{moved:?}");
        assert!(close(moved[1] - before[1], -25.0, 1e-6), "{moved:?}");
    }

    #[test]
    fn the_target_stays_near_the_scene() {
        let mut camera = camera([800.0, 600.0], 1.0);
        for _ in 0..1000 {
            camera.pan_by(1e4, 1e4);
        }
        let target = camera.target();
        assert!(DVec2::new(target.x, target.z).length() <= TARGET_REACH + 1e-9);
        assert!(target.y >= TARGET_HEIGHT[0] && target.y <= TARGET_HEIGHT[1]);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer_within_the_limits() {
        let mut camera = camera([800.0, 600.0], 1.0);
        camera.orbit_by(-60.0, 20.0);
        let anchor = [620.0, 150.0];
        // The point under the anchor on the plane through the target.
        let on_plane = |c: &OrbitCamera| {
            let (origin, direction) = c.ray(anchor);
            let normal = c.backward();
            let t = (c.target() - origin).dot(normal) / direction.dot(normal);
            origin + direction * t
        };
        let before = on_plane(&camera);
        camera.zoom_at(anchor, 1.5);
        assert_vec(on_plane(&camera), before, 1e-9);
        camera.zoom_at(anchor, 1e9);
        assert_eq!(camera.distance(), MIN_DISTANCE);
        camera.zoom_at(anchor, 1e-9);
        assert_eq!(camera.distance(), MAX_DISTANCE);
        // Factors that are not positive do nothing.
        let same = camera.clone();
        camera.zoom_at(anchor, 0.0);
        camera.zoom_at(anchor, -1.0);
        assert_eq!(camera, same);
    }

    #[test]
    fn view_presets_look_at_the_named_side_and_keep_the_framing() {
        let mut camera = camera([800.0, 600.0], 1.0);
        camera.orbit_by(80.0, -40.0);
        camera.pan_by(10.0, 10.0);
        camera.zoom_at([400.0, 300.0], 1.3);
        let (target, distance) = (camera.target(), camera.distance());
        for (preset, side) in [
            (ViewPreset::Front, DVec3::Z),
            (ViewPreset::Back, -DVec3::Z),
            (ViewPreset::Left, DVec3::X),
            (ViewPreset::Right, -DVec3::X),
        ] {
            camera.set_view(preset);
            assert_eq!(camera.pitch(), 0.0);
            assert_vec(camera.backward(), side, 1e-12);
            assert_eq!(camera.target(), target);
            assert_eq!(camera.distance(), distance);
            // Level: up is world up.
            assert_vec(camera.basis().1, DVec3::Y, 1e-12);
        }
        assert_eq!(ViewPreset::from_name("left"), Some(ViewPreset::Left));
        assert_eq!(ViewPreset::from_name("top"), None);
        assert!(close(ViewPreset::Left.yaw(), FRAC_PI_2, 0.0));
    }

    #[test]
    fn reset_restores_the_home_view() {
        let mut camera = camera([800.0, 600.0], 1.0);
        let home = camera.clone();
        camera.orbit_by(300.0, 100.0);
        camera.pan_by(-50.0, 70.0);
        camera.zoom_at([10.0, 10.0], 3.0);
        assert_ne!(camera, home);
        camera.reset();
        assert_eq!(camera, home);
        // A new home frame (a taller avatar) moves the camera back.
        camera.set_home(Frame {
            min: DVec3::new(-0.5, 0.0, -0.2),
            max: DVec3::new(0.5, 2.0, 0.2),
        });
        camera.reset();
        assert!(camera.distance() > home.distance());
        assert_vec(camera.target(), DVec3::new(0.0, 1.0, 0.0), 1e-12);
    }

    #[test]
    fn the_key_light_comes_from_above_and_from_the_camera_side() {
        let mut camera = camera([800.0, 600.0], 1.0);
        for _ in 0..8 {
            camera.orbit_by(100.0, 0.0);
            let light = key_light(&camera);
            assert!(close(light.length(), 1.0, 1e-12));
            assert!(light.y > 0.3);
            assert!(light.dot(camera.backward()) > 0.5);
        }
    }
}
