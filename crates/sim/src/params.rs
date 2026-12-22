//! The time stepping of the solver: the same numbers for the CPU reference and the GPU.

use glam::Vec3;

/// How one frame is simulated. A frame always advances `frame_time` seconds of simulated time
/// (fixed step): on a slow device the cloth moves in slow motion, it never explodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimParams {
    /// Simulated seconds per frame.
    pub frame_time: f32,
    /// Implicit Euler steps per frame (h = frame_time / substeps).
    pub substeps: u32,
    /// Vertex Block Descent iterations per step (each one visits every colour once).
    pub iterations: u32,
    /// m/s².
    pub gravity: Vec3,
    /// Air drag, 1/s: the velocity loses `air_damping × h` of itself each step.
    pub air_damping: f32,
    /// The most the air drag is while a drag holds the cloth, 1/s ([`SimParams::damping`]).
    pub drag_damping: f32,
}

impl SimParams {
    /// The interactive budget: 60 frames per simulated second, 6 steps of 6 iterations (36
    /// sweeps; more steps of fewer sweeps converge better for stiff cloth than the reverse, down
    /// to about 30 steps, where f32 positions near 1.6 m lose the h² g of a step). Air drag
    /// 2/s is a damping of the motion, not air: the same in every direction, it gives a terminal
    /// speed of g / 2 ≈ 5 m/s, where a 140 g/m² sheet falls face-on at about 1.4 m/s
    /// (½ ρ_air C_d v² = its weight, C_d ≈ 1.2) and edge-on much faster. It changes only the
    /// motion, not the shape at rest (the lab tests, `tests/lab.rs`, check the shape at rest).
    /// The app's cloth is damped more: [`SimParams::LIVE`].
    pub const INTERACTIVE: SimParams = SimParams {
        frame_time: 1.0 / 60.0,
        substeps: 6,
        iterations: 6,
        gravity: Vec3::new(0.0, -9.81, 0.0),
        air_damping: 2.0,
        drag_damping: 2.0,
    };

    /// The app's cloth (v2 ticket 19): [`SimParams::INTERACTIVE`] with an air drag of 4/s, so the
    /// garment swings less after a change and rests sooner. Friction holds a garment where it stops,
    /// so its folds are not the very same as at 2/s (README). While a drag holds
    /// the cloth it is 2/s, so the cloth follows the pointer as freely as before. More (6 and up)
    /// made the slow slide of a skirt take longer, or the rest rule stop it on the way.
    pub const LIVE: SimParams = SimParams {
        air_damping: 4.0,
        ..SimParams::INTERACTIVE
    };

    /// The step length, s.
    pub fn step(&self) -> f32 {
        self.frame_time / self.substeps.max(1) as f32
    }

    /// The air drag of a step, 1/s: `air_damping`, but at most `drag_damping` while a drag holds
    /// the cloth (`held`). Both solvers use this.
    pub fn damping(&self, held: bool) -> f32 {
        if held {
            self.air_damping.min(self.drag_damping)
        } else {
            self.air_damping
        }
    }

    /// How much of its velocity a vertex keeps over one step: 1 − [`SimParams::damping`] h.
    pub fn keep(&self, held: bool) -> f32 {
        (1.0 - self.damping(held) * self.step()).max(0.0)
    }
}

/// When the cloth is at rest: the mass-weighted RMS speed and the fastest vertex stay under these
/// for [`REST_TIME`] (the unconverged sweeps leave a floor of 1–2 mm/s on single vertices).
pub const REST_RMS_SPEED: f32 = 0.003;
pub const REST_MAX_SPEED: f32 = 0.015;
/// Seconds of simulated time.
pub const REST_TIME: f32 = 0.5;

/// True if a cloth moving like this is at rest (one reading; the caller checks it over time).
pub fn is_calm(rms_speed: f32, max_speed: f32) -> bool {
    rms_speed < REST_RMS_SPEED && max_speed < REST_MAX_SPEED
}

impl Default for SimParams {
    fn default() -> Self {
        Self::INTERACTIVE
    }
}
