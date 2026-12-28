//! The CPU reference of the solver: the same algorithm, the same element order and the same
//! colour order as `solver.wgsl`, in f32. Native tests check the physics with it; the browser test
//! runs it in wasm next to the GPU and compares the positions.
//!
//! One step of Vertex Block Descent (Chen et al. 2024), step length h:
//! 1. predict: the inertia target `y = x + h v + h² g`; the iterations start at
//!    `x + h v + s h² g`, `s` the vertex's [`ClothSetup::gravity_start`]; a vertex that touches
//!    the body or the floor (within its contact distance + [`crate::body::CONTACT_RANGE`]) starts
//!    from that motion without its part into the body and with friction taken from its part along
//!    the surface ([`crate::energy::contact_start`]);
//! 2. `iterations` times, colour by colour: each vertex of the colour minimises the implicit Euler
//!    energy `m / (2h²) |x − y|² + E(x)` over its own position with one Newton step on its 3 × 3
//!    block (the others fixed): `x += H⁻¹ f` (gather: it reads its elements and their vertices).
//!    With the body (ticket 15), `E` has the contact term of the vertex
//!    ([`crate::energy::add_contact`]: penalty and friction), and the step is kept out of the
//!    body ([`crate::energy::keep_out`]);
//! 3. update: `v = (x − x_prev) / h`, and the energy check (ticket 42,
//!    [`crate::energy::limit_energy`]): the change of the cloth's energy over the step (kinetic,
//!    gravity, elastic, drag; each slot adds up what it owns) is carried; when the energy has
//!    gone more than a slack above the lowest it has had, the kinetic energy pays for it, from
//!    the step's change of velocity if that is enough, else from every velocity. The sweeps of a
//!    step are not converged, and an unconverged step can add energy (a stiff flap swinging
//!    about a line of hinges, a fold that closes fast);
//! 4. sew (ticket 16): the stiffness of each seam spring that is still open and does not close
//!    fast rises ([`crate::energy::sew_stiffness`]); the next step uses it. In the iterations a
//!    spring's block has its damper too (ticket 31, [`crate::energy::spring_force`]), from the
//!    gap at the start of the step.
//!
//! A drag (tickets 17 and 34, [`Drag`]) adds the spring of each held vertex to its block
//! ([`crate::drag::DragPoint::force`]: `k (target − x)` up to the drag's reach, then that force).
//!
//! The cloth collides with itself and its other pieces (ticket 46, [`crate::collide`]): where a
//! frame starts each slot finds its contacts for the frame's steps ([`ClothContacts::detect`]);
//! in step 1 a slot whose nearest contact touches starts as on the body; in step 2 each
//! iteration starts with a snapshot of the positions, and a slot adds its contacts to its block
//! after its elements ([`crate::collide::add_cloth_contacts`]; the slots of its own colour from
//! the snapshot); after step 3 each slot measures its nearest contact for the next step.
//!
//! The start point matters because with an interactive budget the sweeps are far from converged
//! (the membrane is hundreds of times stiffer than the inertia term of one step): the vertices
//! move together mostly as the start point says. With gravity in it (`s = 1`), a free piece falls
//! right in any direction, but a piece that hangs from pins jitters and stretches (the sweeps
//! cannot carry the support from the pins in time); without (`s = 0`), a hanging piece comes to
//! rest in one or two seconds with edges within 1–2.5 % of their length, but a free piece falling
//! edge-on (in its own plane) falls far too slowly. The paper's adaptive share (from the last
//! step's acceleration) pumped energy into a hanging piece here: it pushes a vertex on the way
//! down and never on the way up. So `s` is data: 0 for supported vertices, 1 for free ones (see
//! [`crate::ClothPiece::placed`]).
//!
//! On the body (ticket 15) `s` stays the piece's: the body's support comes through the contact
//! term in the iterations, as the pins' does through the membrane. Starting the vertices that
//! touch the body with all of the step's gravity (as if the body carried them at once), while
//! their neighbours start without, made a pinned piece on the body tremble at about 1 cm/s and
//! never come to rest. What decides sliding is the start point (stiff membranes do not move far
//! in their plane in the sweeps), so friction acts there as well as in the iterations: a free
//! piece on a slope slides as `g (sin θ − μ cos θ)` and stops where `tan θ < μ` (`tests/body.rs`).

use std::sync::Arc;

use glam::{Mat3, Vec3};

use crate::body::{CONTACT_RANGE, FRICTION_SPEED};
use crate::collide::{ClothContacts, Collision, add_cloth_contacts};
use crate::drag::Drag;
use crate::energy::{
    Limit, add_contact, contact_start, energy_slack, hinge_energy, hinge_force, keep_out,
    limit_energy, membrane_energy, membrane_force, sew_stiffness, solve3, spring_energy,
    spring_force, spring_gap,
};
use crate::gpu::Motion;
use crate::params::{Marks, REST_MAX_SPEED, SimParams};
use crate::remesh::ClothState;
use crate::setup::{ClothSetup, KIND_HINGE, KIND_SPRING, KIND_TRIANGLE, Spring, split_entry};
use crate::sew::seam_ramp;
use crate::stage::{self, STAGE_FRAMES};

/// The partial sums of the energy check (ticket 42): the threads of `limit_energy`'s one
/// workgroup on the GPU.
const LANES: usize = crate::gpu::MOTION_WORKGROUP as usize;

/// The cloth state on the CPU.
#[derive(Debug, Clone)]
pub struct CpuSolver {
    setup: ClothSetup,
    params: SimParams,
    /// Positions, metres (slot order).
    pub x: Vec<Vec3>,
    /// Velocities, m/s.
    pub v: Vec<Vec3>,
    previous: Vec<Vec3>,
    inertia: Vec<Vec3>,
    /// The seam springs with their stiffness now and their last gap (state, see
    /// [`crate::energy::sew_stiffness`]).
    springs: Vec<Spring>,
    frames: u64,
    /// The marks of the rest rule (v2 ticket 19).
    marks: Marks,
    drag: Option<Drag>,
    /// The energy check (ticket 42, [`limit_energy`]): how far the cloth's energy is above the
    /// lowest it has had, and the slack, J.
    excess: f32,
    slack: f32,
    /// The cloth's contacts with itself in the step and the broad phase's data (ticket 46, made
    /// with the solver), if it collides with itself.
    contacts: Option<ClothContacts>,
    /// The frames before the upper layers are laid (v2 ticket 47, [`crate::stage`]); 0 once they
    /// are, and for a cloth without a stage.
    stage: u32,
}

impl CpuSolver {
    pub fn new(setup: ClothSetup, params: SimParams) -> Self {
        let collision = setup.collide.then(|| Collision::new(&setup)).flatten();
        Self::start(setup, params, collision.map(Arc::new))
    }

    /// The solver at the setup's first positions, with the broad phase's data made already.
    fn start(setup: ClothSetup, params: SimParams, collision: Option<Arc<Collision>>) -> Self {
        let stage = match &collision {
            Some(c) if setup.body.is_some() && !c.stage_points.is_empty() => STAGE_FRAMES,
            _ => 0,
        };
        Self {
            stage,
            contacts: collision.map(|c| ClothContacts::new(&setup, c)),
            x: setup.positions.clone(),
            v: vec![Vec3::ZERO; setup.vertex_count()],
            previous: setup.positions.clone(),
            inertia: setup.positions.clone(),
            springs: setup.springs.clone(),
            marks: Marks::new(&setup.positions),
            slack: energy_slack(&setup.masses),
            setup,
            params,
            frames: 0,
            drag: None,
            excess: 0.0,
        }
    }

    /// Starts from `state` instead of the first positions (ticket 19: the state of the cloth
    /// before a re-mesh, [`crate::carry_state`]). A state that does not fit the setup is ignored.
    /// Frames count from 0 again; Reset still goes back to the first positions.
    pub fn set_state(&mut self, state: &ClothState) {
        if !state.fits(&self.setup) {
            return;
        }
        self.x.clone_from(&state.positions);
        self.v.clone_from(&state.velocities);
        self.previous.clone_from(&state.positions);
        self.inertia.clone_from(&state.positions);
        self.springs.clone_from(&state.springs);
        self.marks = Marks::new(&state.positions);
        self.frames = 0;
        self.excess = 0.0;
        // A cloth that goes on from a drape has its layers where they are.
        self.stage = 0;
    }

    /// True until the upper layers are laid on their pieces (v2 ticket 47): the cloth is not at
    /// rest before that.
    pub fn staging(&self) -> bool {
        self.stage > 0
    }

    /// The state now (positions, velocities, seams).
    pub fn state(&self) -> ClothState {
        ClothState {
            positions: self.x.clone(),
            velocities: self.v.clone(),
            springs: self.springs.clone(),
        }
    }

    /// The seam springs with their stiffness now.
    pub fn springs(&self) -> &[Spring] {
        &self.springs
    }

    pub fn setup(&self) -> &ClothSetup {
        &self.setup
    }

    pub fn params(&self) -> &SimParams {
        &self.params
    }

    /// Frames simulated since the start (or the last reset).
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// A reading of the cloth's motion for the rest rule ([`crate::gpu::RestWatch`]). It sets the
    /// marks that the cloth has left again, so each reading goes to the watch.
    pub fn motion(&mut self) -> Motion {
        let moved = self.marks.measure(&self.x);
        Motion {
            frame: self.frames,
            rms_speed: self.rms_speed(),
            max_speed: self.max_speed(),
            moved: if self.staging() { [f32::MAX; 2] } else { moved },
        }
    }

    /// Back to the first positions, at rest (a drag stays).
    pub fn reset(&mut self) {
        let drag = self.drag.take();
        let collision = self.contacts.take().map(|c| c.collision);
        *self = Self::start(self.setup.clone(), self.params, collision);
        self.drag = drag;
    }

    /// Pulls the held vertices toward their targets (tickets 17 and 34), or lets the cloth go
    /// (`None`). The drag is made safe first ([`Drag::for_setup`]); returns the drag the solver
    /// uses.
    pub fn set_drag(&mut self, drag: Option<Drag>) -> Option<&Drag> {
        self.drag = drag.and_then(|d| d.for_setup(&self.setup));
        self.drag.as_ref()
    }

    /// The drag that the solver uses now.
    pub fn drag(&self) -> Option<&Drag> {
        self.drag.as_ref()
    }

    /// The cloth's contacts with itself in the last step (ticket 46), if it collides with itself.
    pub fn contacts(&self) -> Option<&ClothContacts> {
        self.contacts.as_ref()
    }

    /// Simulates one frame (`params.substeps` steps). The cloth's contacts with itself are found
    /// where the frame starts (ticket 46, [`ClothContacts::detect`]).
    pub fn frame(&mut self) {
        self.find_contacts();
        for _ in 0..self.params.substeps.max(1) {
            self.step(self.params.step());
        }
        self.frames += 1;
        if self.stage > 0 {
            self.stage -= 1;
            if self.stage == 0 {
                self.lay();
            }
        }
    }

    /// Lays the upper layers of the staged drape on their pieces (v2 ticket 47), and zeroes every
    /// velocity. Each pass takes the positions before it, and there is one pass for each layer of
    /// a chain ([`Collision::lays`]): so a third layer is laid on where the second is laid.
    /// `lay_stage` in `solver.wgsl`.
    fn lay(&mut self) {
        let (Some(contacts), Some(body)) = (&self.contacts, &self.setup.body) else {
            return;
        };
        for _ in 0..contacts.collision.lays() {
            let before = self.x.clone();
            for &[slot, a, b, c, wb, wc, lift, _] in &contacts.collision.stage_points {
                let corners = [a, b, c].map(|s| before[s as usize]);
                let weights = [wb, wc].map(f32::from_bits);
                let out = |q| body.obstacle(q).truncate();
                self.x[slot as usize] = stage::lay_at(corners, weights, f32::from_bits(lift), out);
            }
        }
        self.v.fill(Vec3::ZERO);
    }

    /// Puts pinned slots at other places, as [`crate::gpu::GpuCloth::move_slots`] does.
    pub fn move_slots(&mut self, moves: &[(u32, Vec3)]) {
        for &(slot, p) in moves {
            if self.setup.pinned.get(slot as usize) == Some(&true) {
                self.x[slot as usize] = p;
            }
        }
    }

    /// Finds the cloth's contacts with itself for the next frame ([`ClothContacts::detect`]).
    /// Nothing if the cloth does not collide with itself.
    fn find_contacts(&mut self) {
        if let Some(contacts) = &mut self.contacts {
            contacts.staging = self.stage > 0;
            contacts.detect(&self.setup, &self.x, &self.v, self.params.frame_time);
        }
    }

    /// One implicit Euler step of length `h`.
    #[allow(clippy::needless_range_loop)] // the same loop as the shader's, slot by slot
    pub fn step(&mut self, h: f32) {
        let gravity = self.params.gravity * (h * h);
        let share = &self.setup.gravity_start;
        let keep = (1.0 - self.params.air_damping * h).max(0.0);
        // 1. Predict.
        for i in 0..self.x.len() {
            let x = self.x[i];
            self.previous[i] = x;
            if self.setup.pinned[i] {
                self.inertia[i] = x;
                continue;
            }
            let start = x + self.v[i] * (keep * h);
            self.inertia[i] = start + gravity;
            let mut first = start + gravity * share[i];
            // A vertex on the body or the floor (ticket 15): see `contact_start`.
            if let Some(body) = &self.setup.body {
                let obstacle = body.obstacle(x);
                let contact = &self.setup.contacts[i];
                if obstacle.w < contact.distance + CONTACT_RANGE {
                    first = x + contact_start(first - x, gravity, obstacle, contact);
                }
            }
            // A vertex on the cloth (ticket 46): the same, against its nearest contact.
            if let Some(contacts) = &self.contacts {
                first = x + contacts
                    .list(i)
                    .start(first - x, gravity, &self.setup.contacts);
            }
            self.x[i] = first;
        }
        // 2. Block descent, colour by colour (no two vertices of a colour share an element, so
        //    the order inside a colour does not matter).
        let ramp = seam_ramp(&self.params);
        for _ in 0..self.params.iterations {
            // The positions before each colour's dispatch, for the cloth's contacts (ticket 46).
            if let Some(contacts) = &mut self.contacts {
                contacts.snapshot.copy_from_slice(&self.x);
            }
            for c in 0..self.setup.colors.len() {
                let colour = self.setup.colors[c].clone();
                for i in colour.clone() {
                    let i = i as usize;
                    if let Some(x) = self.solve_vertex(i, h, ramp, colour.clone()) {
                        self.x[i] = x;
                    }
                }
            }
        }
        // 3. Velocities, and no gain of energy (ticket 42): each slot adds up the change of the
        //    energy it owns over the step and its kinetic energy terms, in the GPU's order
        //    (`limit_energy` in the shader: LANES partial sums, the first from the excess so far,
        //    then a tree); if the cloth's energy went more than the slack above the lowest it has
        //    had, the kinetic energy pays for it (`limit_energy`).
        let keep_h = keep * h;
        let mut change = [0.0f32; LANES];
        change[0] = self.excess;
        let mut sums = [[0.0f32; LANES]; 3];
        for i in 0..self.x.len() {
            let (v, start, own) = self.slot_energy(i, h, keep_h, gravity);
            self.v[i] = v;
            // The velocity the step started from (the inertia target is not needed any more).
            self.inertia[i] = start;
            let m = self.setup.masses[i];
            let d = v - start;
            let lane = i % LANES;
            change[lane] += own;
            sums[0][lane] += 0.5 * m * start.dot(start);
            sums[1][lane] += m * start.dot(d);
            sums[2][lane] += 0.5 * m * d.dot(d);
        }
        let mut stride = LANES / 2;
        while stride > 0 {
            for t in 0..stride {
                change[t] += change[t + stride];
                for sum in &mut sums {
                    sum[t] += sum[t + stride];
                }
            }
            stride /= 2;
        }
        let (limit, excess) =
            limit_energy(change[0], [sums[0][0], sums[1][0], sums[2][0]], self.slack);
        self.excess = excess;
        match limit {
            Limit::Keep => {}
            Limit::Change(s) => {
                for (v, start) in self.v.iter_mut().zip(&self.inertia) {
                    *v = *start + (*v - *start) * s;
                }
            }
            Limit::All(s) => {
                for v in &mut self.v {
                    *v *= s;
                }
            }
        }
        // The distance of each slot's nearest contact, for the next step's start (ticket 46).
        if let Some(contacts) = &mut self.contacts {
            contacts.measure_first(&self.x);
        }
        // 4. Seams (ticket 16): an open seam that does not close fast gets stiffer.
        for spring in &mut self.springs {
            let gap = spring_gap(spring, [0, 1, 2].map(|c| self.x[spring.v[c] as usize]));
            let [k, open] = sew_stiffness(spring.stiffness, gap, ramp);
            spring.stiffness[0] = k;
            spring.stiffness[2] = open;
        }
    }

    /// The velocity of slot `i` after a step, the velocity the step started from (after the
    /// air's drag), and the change over the step of the energy the slot owns, J (ticket 42;
    /// `update` in the shader). It owns its kinetic and gravity energy (from its motion:
    /// `m / h² (½ (|d|² − |d₀|²) − g h² · d)`, `d` its step and `d₀` the one its velocity at the
    /// start of the step makes), its drag springs, and the elements whose first corner it is
    /// (triangles, hinges, seams at their stiffness now). The contact with the body is not
    /// counted: what the penalty gives back is taken off like a gain (the cloth does not
    /// bounce).
    fn slot_energy(&self, i: usize, h: f32, keep_h: f32, gravity: Vec3) -> (Vec3, Vec3, f32) {
        let (x, p) = (&self.x, &self.previous);
        let (v, start, mut change) = if self.setup.pinned[i] {
            (Vec3::ZERO, Vec3::ZERO, 0.0)
        } else {
            let k = self.setup.masses[i] / (h * h);
            let d = x[i] - p[i];
            let old = self.v[i] * keep_h;
            (
                d / h,
                old / h,
                k * (0.5 * (d.dot(d) - old.dot(old)) - gravity.dot(d)),
            )
        };
        if let Some(drag) = &self.drag {
            for point in &drag.points {
                if point.slot as usize == i {
                    change += point.energy(x[i], drag.reach) - point.energy(p[i], drag.reach);
                }
            }
        }
        for &e in self.setup.entries(i) {
            let (kind, corner, element) = split_entry(e);
            if corner != 0 {
                continue;
            }
            if kind == KIND_TRIANGLE {
                let t = &self.setup.triangles[element as usize];
                let at = |x: &[Vec3]| [0, 1, 2].map(|c| x[t.v[c] as usize]);
                change += membrane_energy(t, at(x)) - membrane_energy(t, at(p));
            } else if kind == KIND_HINGE {
                let hinge = &self.setup.hinges[element as usize];
                let at = |x: &[Vec3]| hinge.v.map(|v| x[v as usize]);
                change += hinge_energy(hinge, at(x)) - hinge_energy(hinge, at(p));
            } else if kind == KIND_SPRING {
                let spring = &self.springs[element as usize];
                let at = |x: &[Vec3]| [0, 1, 2].map(|c| x[spring.v[c] as usize]);
                change += spring_energy(spring, at(x)) - spring_energy(spring, at(p));
            }
        }
        (v, start, change)
    }

    /// The new position of vertex `i`: one Newton step on its block. `None`: it does not move.
    /// `ramp` is [`seam_ramp`] (the seams' damper), `colour` the slots of `i`'s colour.
    fn solve_vertex(
        &self,
        i: usize,
        h: f32,
        ramp: [f32; 4],
        colour: std::ops::Range<u32>,
    ) -> Option<Vec3> {
        if self.setup.pinned[i] {
            return None;
        }
        let x = &self.x;
        let xi = x[i];
        let k_inertia = self.setup.masses[i] / (h * h);
        let mut force = (self.inertia[i] - xi) * k_inertia;
        let mut hessian = Mat3::from_diagonal(Vec3::splat(k_inertia));
        // The drag (tickets 17 and 34): the spring of each held vertex (`DragPoint::force`).
        if let Some(drag) = &self.drag {
            for point in &drag.points {
                if point.slot as usize == i {
                    let (pull, k) = point.force(xi, drag.reach);
                    force += pull;
                    hessian += Mat3::from_diagonal(Vec3::splat(k));
                }
            }
        }
        for &e in self.setup.entries(i) {
            let (kind, corner, element) = split_entry(e);
            if kind == KIND_TRIANGLE {
                let t = &self.setup.triangles[element as usize];
                let corners = [x[t.v[0] as usize], x[t.v[1] as usize], x[t.v[2] as usize]];
                let (gradient, block) = membrane_force(t, corner, corners);
                force -= gradient;
                hessian += block;
            } else if kind == KIND_HINGE {
                let hinge = &self.setup.hinges[element as usize];
                let corners = hinge.v.map(|v| x[v as usize]);
                let (gradient, block) = hinge_force(hinge, corner, corners);
                force -= gradient;
                hessian += block;
            } else if kind == KIND_SPRING {
                let spring = &self.springs[element as usize];
                let gap = spring_gap(spring, [0, 1, 2].map(|c| x[spring.v[c] as usize]));
                let before = spring_gap(
                    spring,
                    [0, 1, 2].map(|c| self.previous[spring.v[c] as usize]),
                );
                let (gradient, block) = spring_force(spring, corner, gap, before, ramp);
                force -= gradient;
                hessian += block;
            }
        }
        // The cloth's contacts with itself (ticket 46), after the elements.
        if let Some(contacts) = &self.contacts {
            let list = contacts.list(i).contacts;
            if !list.is_empty() {
                (force, hessian) = add_cloth_contacts(
                    force,
                    hessian,
                    xi,
                    list,
                    x,
                    &contacts.snapshot,
                    &self.previous,
                    &self.setup.contacts,
                    colour,
                    FRICTION_SPEED * h,
                );
            }
        }
        // The body and the floor (ticket 15), after the elements.
        let Some(body) = &self.setup.body else {
            return solve3(hessian, force).map(|dx| xi + dx);
        };
        let obstacle = body.obstacle(xi);
        let contact = &self.setup.contacts[i];
        (force, hessian) = add_contact(
            force,
            hessian,
            xi,
            self.previous[i],
            obstacle,
            contact,
            FRICTION_SPEED * h,
        );
        solve3(hessian, force).map(|dx| xi + keep_out(dx, obstacle, contact))
    }

    /// ½ Σ m |v|², J.
    pub fn kinetic_energy(&self) -> f32 {
        self.v
            .iter()
            .zip(&self.setup.masses)
            .map(|(v, m)| 0.5 * m * v.length_squared())
            .sum()
    }

    /// The mass-weighted RMS speed, m/s.
    pub fn rms_speed(&self) -> f32 {
        let mass: f32 = self.setup.masses.iter().sum();
        if mass > 0.0 {
            (2.0 * self.kinetic_energy() / mass).sqrt()
        } else {
            0.0
        }
    }

    /// The fastest vertex, m/s; while the drape is staged ([`CpuSolver::staging`]), at least
    /// [`REST_MAX_SPEED`], so that no rest rule takes the cloth before its layers are laid.
    pub fn max_speed(&self) -> f32 {
        let fastest = self.v.iter().map(|v| v.length()).fold(0.0, f32::max);
        if self.staging() {
            fastest.max(REST_MAX_SPEED)
        } else {
            fastest
        }
    }

    /// The elastic energy (membrane, bending and seams at their stiffness now), J.
    pub fn elastic_energy(&self) -> f32 {
        let x = &self.x;
        let membrane: f32 = self
            .setup
            .triangles
            .iter()
            .map(|t| membrane_energy(t, [0, 1, 2].map(|c| x[t.v[c] as usize])))
            .sum();
        let bending: f32 = self
            .setup
            .hinges
            .iter()
            .map(|h| hinge_energy(h, h.v.map(|v| x[v as usize])))
            .sum();
        let seams: f32 = self
            .springs
            .iter()
            .map(|s| spring_energy(s, [0, 1, 2].map(|c| x[s.v[c] as usize])))
            .sum();
        membrane + bending + seams
    }

    /// The largest seam gap (the distance between two sewn points), metres; 0 without seams.
    pub fn max_seam_gap(&self) -> f32 {
        crate::sew::seam_gaps(&self.setup, &self.x).fold(0.0, f32::max)
    }

    /// The potential energy of gravity, J (zero at the origin).
    pub fn gravity_energy(&self) -> f32 {
        let g = self.params.gravity;
        self.x
            .iter()
            .zip(&self.setup.masses)
            .map(|(x, m)| -m * g.dot(*x))
            .sum()
    }
}
