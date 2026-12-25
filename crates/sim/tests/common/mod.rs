//! What the drape tests share.

use toile_sim::{CpuSolver, REST_TIME, is_calm};

/// Simulates until the app's rest rule holds (calm for `REST_TIME`), at most `limit` frames. The
/// frame it rested at.
pub fn settle(solver: &mut CpuSolver, limit: usize) -> Option<usize> {
    let rest_frames = (REST_TIME / solver.params().frame_time).round() as usize;
    let mut calm_from = None;
    for frame in 1..=limit {
        solver.frame();
        if is_calm(solver.rms_speed(), solver.max_speed()) {
            let from = *calm_from.get_or_insert(frame);
            if frame + 1 - from >= rest_frames {
                return Some(frame);
            }
        } else {
            calm_from = None;
        }
    }
    None
}
