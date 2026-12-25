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
}

impl SimParams {
    /// The interactive budget: 60 frames per simulated second, 6 steps of 6 iterations (36
    /// sweeps; more steps of fewer sweeps converge better for stiff cloth than the reverse, down
    /// to about 30 steps, where f32 positions near 1.6 m lose the h² g of a step). Air drag
    /// 2/s is a damping of the motion, not air: the same in every direction, it gives a terminal
    /// speed of g / 2 ≈ 5 m/s, where a 140 g/m² sheet falls face-on at about 1.4 m/s
    /// (½ ρ_air C_d v² = its weight, C_d ≈ 1.2) and edge-on much faster. It changes only the
    /// motion, not the shape at rest (the lab tests, `tests/lab.rs`, check the shape at rest).
    pub const INTERACTIVE: SimParams = SimParams {
        frame_time: 1.0 / 60.0,
        substeps: 6,
        iterations: 6,
        gravity: Vec3::new(0.0, -9.81, 0.0),
        air_damping: 2.0,
    };

    /// The step length, s.
    pub fn step(&self) -> f32 {
        self.frame_time / self.substeps.max(1) as f32
    }
}

/// When the cloth is at rest: the mass-weighted RMS speed and the fastest vertex stay under these
/// for [`REST_TIME`] (the unconverged sweeps leave a floor of 1–2 mm/s on single vertices).
pub const REST_RMS_SPEED: f32 = 0.003;
pub const REST_MAX_SPEED: f32 = 0.015;
/// Seconds of simulated time.
pub const REST_TIME: f32 = 0.5;

/// The rest rule also looks at how far the cloth goes, not only at how fast it is (v2 ticket 19):
/// each rule keeps a mark, the positions at one reading, and sets it again when a vertex is this
/// far from it (m). The time since the mark was set is how long the cloth has stayed this still.
///
/// A vertex that only trembles stays near its mark, however fast it is; a fold that slides leaves
/// it, however slow. The cloth is at rest when no vertex has left the first mark's reach for its
/// time, whatever the speeds; or when it has been calm ([`is_calm`]) for [`REST_TIME`] and has
/// not left the second, wider reach for its longer time.
pub const STILL_REACH: [f32; 2] = [0.004, 0.012];
/// The time of each rule of [`STILL_REACH`], seconds of simulated time.
pub const STILL_TIME: [f32; 2] = [REST_TIME, 1.0];

/// The marks of [`STILL_REACH`] for positions on the CPU (the GPU keeps its own, `solver.wgsl`
/// `measure_motion`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    at: [Vec<Vec3>; 2],
}

impl Marks {
    /// Both marks at `x`.
    pub fn new(x: &[Vec3]) -> Self {
        Self {
            at: [x.to_vec(), x.to_vec()],
        }
    }

    /// How far the farthest vertex of `x` is from each mark, m. A mark that is left (its
    /// [`STILL_REACH`] or farther) is set again at `x`.
    pub fn measure(&mut self, x: &[Vec3]) -> [f32; 2] {
        let mut moved = [0.0; 2];
        for ((mark, far), reach) in self.at.iter_mut().zip(&mut moved).zip(STILL_REACH) {
            *far = mark
                .iter()
                .zip(x)
                .map(|(a, b)| a.distance_squared(*b))
                .fold(0.0, f32::max)
                .sqrt();
            if *far >= reach {
                mark.copy_from_slice(x);
            }
        }
        moved
    }
}

/// True if a cloth moving like this is at rest (one reading; the caller checks it over time).
pub fn is_calm(rms_speed: f32, max_speed: f32) -> bool {
    rms_speed < REST_RMS_SPEED && max_speed < REST_MAX_SPEED
}

impl Default for SimParams {
    fn default() -> Self {
        Self::INTERACTIVE
    }
}
