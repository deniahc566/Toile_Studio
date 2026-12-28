// The cloth solver on the GPU (ticket 13): Vertex Block Descent, one dispatch per colour.
// Keep it equal to the CPU reference (cpu.rs, energy.rs): the same operations in the same order,
// so the two agree to rounding. Keep the structs equal to their Rust twins in gpu.rs and
// setup.rs (a native test compares the sizes).
//
// Every buffer is declared once here; each entry point's bind group layout (gpu.rs) has only the
// bindings it uses. Storage buffers per entry point (WebGPU's default limit is 8 per stage):
// predict 5, solve 8, element_energy 6, update 5, limit 3, sew 2, normals 4, motion 5; the cloth's
// contacts with itself (ticket 46): patch_bounds 5, patch_pairs 2, find_contacts 6, snapshot 2.
// The body's field is a texture (ticket 15).

struct Params {
    // xyz: the gravity drop of one step, g h² (m); w: h (s).
    gravity: vec4<f32>,
    // The slot count.
    count: u32,
    // How much of its velocity a vertex keeps over one step, times h: (1 − air drag h) h.
    keep_h: f32,
    // The seam spring count (ticket 16).
    springs: u32,
    // The triangle count (ticket 42: `element_energy`).
    triangles: u32,
    // The seams' numbers (sew.rs `seam_ramp`): the growth of one step, the closed gap (m), the
    // closing speed in one step (m), the damping per metre of gap 1 / (SEAM_TOP_SPEED h) (1/m).
    seam: vec4<f32>,
    // The hinge count (ticket 42: `element_energy`).
    hinges: u32,
    // The patches of the cloth's contacts with itself (ticket 46, collide.rs; 0: it does not
    // collide with itself).
    patches: u32,
    // The largest reach of a contact (collide.rs `Collision::reach`), m.
    reach: f32,
    // A frame's length, s (the closing of the cloth's contacts in a frame, ticket 46).
    frame: f32,
    // Where the parts of `shape` start after the slots' words (collide.rs `Collision::starts`),
    // and the words of a row of the patches' links.
    seams_at: u32,
    flags_at: u32,
    patches_at: u32,
    patch_slots_at: u32,
    patch_triangles_at: u32,
    links_at: u32,
    regions_at: u32,
    link_row: u32,
    // Where the parts of `collisions` start after the lists, vec4 (gpu.rs `CollisionsLayout`).
    snapshot_at: u32,
    bounds_at: u32,
    candidates_at: u32,
    boxes_at: u32,
    // The staged drape (v2 ticket 47, collide.rs): its pairs and its points, and where they are
    // in `shape`; 0 for a cloth without one.
    stage_pairs: u32,
    stage_pairs_at: u32,
    stage_points: u32,
    stage_points_at: u32,
}

// The slots of one colour (one per colour, at a dynamic offset).
struct Range {
    start: u32,
    count: u32,
    _pad0: u32,
    _pad1: u32,
}

// The moving state of one slot.
struct Slot {
    // xyz: m/s; w: from `update` to `limit_energy`, the change of the energy the slot owns over
    // the step (J).
    velocity: vec4<f32>,
    // xyz: the position at the start of the step.
    previous: vec4<f32>,
    // xyz: the inertia target y of the step (from `update` to `limit_energy`, the velocity the
    // step started from, ticket 42); w: m / h², or −1 for a pinned slot.
    inertia: vec4<f32>,
}

// The fixed data of one slot: x mass (kg), y the share of gravity in the start point, z 1 if
// pinned, w unused.
alias Vertex = vec4<f32>;

struct Triangle {
    v: vec4<u32>,
    dm_inv: vec4<f32>,
    stiffness: vec4<f32>,
}

// A bending hinge (ticket 32, setup.rs `Hinge`): w.xyz the weights of the first three corners
// (the fourth is minus their sum), w.w 1 / S².
struct Hinge {
    v: vec4<u32>,
    w: vec4<f32>,
}

// A seam spring (ticket 16, setup.rs `Spring`): the gap is Σ w_j x_j over its three slots (the
// third has weight 0 when the spring has two corners).
struct Spring {
    // xyz: the slots; w: the corner count (2 or 3).
    v: vec4<u32>,
    w: vec4<f32>,
    // x: the stiffness now (N/m), y: the full stiffness, z: the gap after the last step (m).
    stiffness: vec4<f32>,
}

// motion[0], one reading of the cloth's motion: x Σ m |v|², y Σ m, z max |v|², w the slot count.
// motion[2] (v2 ticket 19, params.rs `Marks`): x and y the largest squared distance from the two
// marks (m²).
// motion[1], the energy check (ticket 42, `limit_energy`): x how far the cloth's energy is above
// the lowest it has had (J), y the slack (energy.rs `energy_slack`, J).
alias Motion = vec4<f32>;

// A held vertex (ticket 34, drag.rs `DragPoint`): goal xyz its target (m), w its spring (N/m).
// (`target` is a reserved word in WGSL.)
struct DragPoint {
    goal: vec4<f32>,
    slot: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

// The drag (tickets 17 and 34, drag.rs `Drag`): the first `count` points are held (0: no drag);
// a spring's force grows up to `reach` (m) from its target, then stays.
struct Drag {
    count: u32,
    reach: f32,
    _pad0: u32,
    _pad1: u32,
    points: array<DragPoint, MAX_DRAG_POINTS>,
}

// The avatar and the floor (ticket 15, body.rs).
struct Body {
    // xyz: the position of grid node (0, 0, 0), m; w: 1 / the grid step.
    origin: vec4<f32>,
    // xyz: the nodes along x, y and z; w: 1 if the cloth collides, else 0.
    size: vec4<u32>,
    // x: the floor height (m); y: the static friction range of a step, FRICTION_SPEED h (m);
    // z: CONTACT_RANGE (m); w: HARD_SHARE.
    contact: vec4<f32>,
}

// How one slot touches the body (setup.rs `Contact`).
struct Contact {
    // m.
    distance: f32,
    friction: f32,
    // N/m.
    stiffness: f32,
    // Its side of a contact with the cloth (ticket 46), m.
    radius: f32,
}

const KIND_TRIANGLE: u32 = 0u;
const KIND_HINGE: u32 = 1u;
const KIND_SPRING: u32 = 2u;
const ELEMENT_MASK: u32 = 0x0fffffffu;
const WORKGROUP: u32 = 64u;
const MOTION_WORKGROUP: u32 = 256u;
// drag.rs `MAX_POINTS`: the most vertices a drag holds.
const MAX_DRAG_POINTS: u32 = 64u;
// energy.rs `FOLD_CAP`: the largest sin²(θ / 2) a hinge's energy follows exactly.
const FOLD_CAP: f32 = 0.99;
// energy.rs `HARDENING` (v2 ticket 37).
const HARDENING: f32 = 4.0;
// energy.rs `AREA_FLOOR`: the share of its rest area below which a triangle's area term starts
// (ticket 42).
const AREA_FLOOR: f32 = 0.7;
// energy.rs `ENERGY_SHARE`: the most of its kinetic energy a cloth gives to the energy check in
// one step (ticket 42).
const ENERGY_SHARE: f32 = 0.2;
// The distance outside the body's grid (body.rs `FAR`).
const FAR: f32 = 1.0e9;
// The cloth's contacts with itself (ticket 46): collide.rs `MAX_CONTACTS`, `LIST`,
// `MAX_CANDIDATES`, `CANDIDATES`, `BOUNDS`, `REACH`, `REST_SLACK`, `SEAM_SLACK`, `ON_BODY`,
// `PARALLEL`, `EDGE_END`, `TINY`, `CORNER_BITS`, `NEAR_SEAMS`, `NO_SEAM`, `EDGE_SHARE`.
const MAX_CONTACTS: u32 = 16u;
const LIST: u32 = 49u;
const MAX_CANDIDATES: u32 = 28u;
const CANDIDATES: u32 = 8u;
const BOUNDS: u32 = 4u;
const REACH: f32 = 2.0;
const REST_SLACK: f32 = 0.5;
const SEAM_SLACK: f32 = 1.0;
const ON_BODY: f32 = 0.5;
const PARALLEL: f32 = 0.01;
const EDGE_END: f32 = 0.05;
const TINY: f32 = 1.0e-12;
const CORNER_BITS: u32 = 3u;
const NEAR_SEAMS: u32 = 4u;
const NO_SEAM: u32 = 0xffffffffu;
const EDGE_SHARE: f32 = 0.25;
// The cloth collides with itself (ticket 46): `predict`, `solve` and `update` run the code of the
// cloth's contacts. gpu.rs `ClothPipelines` makes them twice, with true and false: without it,
// the contact code was in the pipelines of a cloth that does not collide, and SwiftShader ran it.
override COLLIDE: bool = true;
// The cloth has creases or layer contacts (v2 ticket 23): `solve` and `element_energy` run their
// code (fold.rs). False by default: a cloth without them runs the same kernels as before.
override FOLDS: bool = false;
// The staged drape (v2 ticket 47): `find_contacts` of the frames before the upper layers are
// laid, with no contacts between the two pieces of a pair.
override STAGING: bool = false;
// fold.rs `REACH`: beyond this many radians from the fold angle a crease's force stops growing.
const FOLD_REACH: f32 = 0.5;
// fold.rs `SLIDE`: how far beside its point a layer contact still acts, m.
const FOLD_SLIDE: f32 = 0.015;
// fold.rs `SLIDE_BETWEEN`, `AREA_BETWEEN` and `BETWEEN`: a contact of a piece's free edge.
const FOLD_SLIDE_BETWEEN: f32 = 0.025;
const FOLD_AREA_BETWEEN: f32 = 3.0;
const FOLD_BETWEEN: f32 = 2.0;
// fold.rs `HOLD` and `HOLD_REACH`: the soft pull that keeps pressed layers together.
const FOLD_HOLD: f32 = 5.0e-5;
const FOLD_HOLD_REACH: f32 = 0.003;
const HALF_PI: f32 = 1.5707963267948966;
const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<uniform> range: Range;
// vec4 per slot (w = 1): also the vertex buffer the 3D view draws.
@group(0) @binding(2) var<storage, read_write> positions: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> slots: array<Slot>;
@group(0) @binding(4) var<storage, read> vertices: array<Vertex>;
// slot count + 1 offsets into this array, then the entries (setup.rs).
@group(0) @binding(5) var<storage, read> adjacency: array<u32>;
@group(0) @binding(6) var<storage, read> triangles: array<Triangle>;
@group(0) @binding(7) var<storage, read> hinges: array<Hinge>;
// vec4 per slot (w = 0): the normal vertex buffer of the 3D view.
@group(0) @binding(8) var<storage, read_write> normals: array<vec4<f32>>;
@group(0) @binding(9) var<storage, read_write> motion: array<Motion>;
@group(0) @binding(10) var<uniform> body: Body;
// The signed distance at the grid nodes (r16float; read with textureLoad, no sampler).
@group(0) @binding(11) var field: texture_3d<f32>;
@group(0) @binding(12) var<storage, read> contacts: array<Contact>;
// The seam springs (ticket 16): `solve` reads them, `sew` raises the stiffness of the open ones.
@group(0) @binding(13) var<storage, read_write> springs: array<Spring>;
// The change of each element's energy over a step (ticket 42): the seam springs, then the
// triangles, then the hinges. `element_energy` writes it, `update` adds up what each slot owns.
@group(0) @binding(14) var<storage, read_write> changes: array<f32>;
// The cloth's contacts with itself in a frame (ticket 46, collide.rs): per slot its list (LIST
// vec4: the count, then 3 per contact: its slots, its weights, its normal and the slot's corner),
// then the positions at the start of the iteration (a vec4 per slot), then per patch its bounds
// (BOUNDS vec4: the box's corners with the spread, the cone's axis and cosine, the mean
// velocity), then per patch the patches it may touch (CANDIDATES vec4: the count, then 4 per
// vec4), then per triangle its box (2 vec4). The parts start at `params.snapshot_at` and after.
@group(0) @binding(15) var<storage, read_write> collisions: array<vec4<u32>>;
// Written by the CPU when the pointer moves (gpu.rs `set_drag`).
@group(0) @binding(16) var<uniform> drag: Drag;
// The broad phase's data that does not change (collide.rs `Collision::words`): per slot 4 words
// (where it lies in the pattern, a turned part mirrored over its fold; its piece, layer, pin and patch; its piece's mean edge), per slot its NEAR_SEAMS seams (3 words
// each: the seam, the rest distance to it, the position along it), per triangle its flags, per
// patch 6 words (its slots, triangles and region), the patches' slots, their triangles, the links
// of the patches and the patches' regions. The parts start at `params.seams_at` and after.
@group(0) @binding(17) var<storage, read> shape: array<u32>;

// ---------------------------------------------------------------------------------------------
// The body (ticket 15): the field, the floor, the contact (body.rs, energy.rs).

fn node(i: u32, j: u32, k: u32) -> f32 {
    return textureLoad(field, vec3<u32>(i, j, k), 0).x;
}

// body.rs `Body::sample`: xyz the gradient, w the signed distance (trilinear).
fn body_distance(p: vec3<f32>) -> vec4<f32> {
    let inv_cell = body.origin.w;
    let g = (p - body.origin.xyz) * inv_cell;
    let n = body.size.xyz;
    let last = vec3<f32>(n - vec3<u32>(1u));
    let inside = g.x >= 0.0 && g.y >= 0.0 && g.z >= 0.0 && g.x <= last.x && g.y <= last.y && g.z <= last.z;
    if !inside {
        return vec4<f32>(0.0, 0.0, 0.0, FAR);
    }
    let i = min(u32(floor(g.x)), n.x - 2u);
    let j = min(u32(floor(g.y)), n.y - 2u);
    let k = min(u32(floor(g.z)), n.z - 2u);
    let t = g - vec3<f32>(f32(i), f32(j), f32(k));
    let c000 = node(i, j, k);
    let c100 = node(i + 1u, j, k);
    let c010 = node(i, j + 1u, k);
    let c110 = node(i + 1u, j + 1u, k);
    let c001 = node(i, j, k + 1u);
    let c101 = node(i + 1u, j, k + 1u);
    let c011 = node(i, j + 1u, k + 1u);
    let c111 = node(i + 1u, j + 1u, k + 1u);
    let x00 = c000 + (c100 - c000) * t.x;
    let x10 = c010 + (c110 - c010) * t.x;
    let x01 = c001 + (c101 - c001) * t.x;
    let x11 = c011 + (c111 - c011) * t.x;
    let y0 = x00 + (x10 - x00) * t.y;
    let y1 = x01 + (x11 - x01) * t.y;
    let d = y0 + (y1 - y0) * t.z;
    let dx0 = (c100 - c000) + ((c110 - c010) - (c100 - c000)) * t.y;
    let dx1 = (c101 - c001) + ((c111 - c011) - (c101 - c001)) * t.y;
    let dx = dx0 + (dx1 - dx0) * t.z;
    let dy = (x10 - x00) + ((x11 - x01) - (x10 - x00)) * t.z;
    let dz = y1 - y0;
    return vec4<f32>(dx * inv_cell, dy * inv_cell, dz * inv_cell, d);
}

// body.rs `Body::obstacle`: the body or the floor, whichever is nearer: xyz the unit normal, w
// the signed distance.
fn obstacle(p: vec3<f32>) -> vec4<f32> {
    let field = body_distance(p);
    let floor = p.y - body.contact.x;
    if floor < field.w {
        return vec4<f32>(0.0, 1.0, 0.0, floor);
    }
    let g = field.xyz;
    let gg = dot(g, g);
    if !(gg > 1.0e-12) {
        return vec4<f32>(0.0, 0.0, 0.0, FAR);
    }
    return vec4<f32>(g / sqrt(gg), field.w);
}

// energy.rs `contact_start`.
fn contact_start(motion: vec3<f32>, gravity: vec3<f32>, o: vec4<f32>, c: Contact) -> vec3<f32> {
    let n = o.xyz;
    let normal = dot(n, motion);
    let along = motion - n * normal;
    let load = max(-dot(gravity, n), 0.0);
    let budget = c.friction * load;
    let slip = sqrt(dot(along, along));
    var keep = 0.0;
    if slip > budget {
        keep = 1.0 - budget / slip;
    }
    return n * max(normal, 0.0) + along * keep;
}

// A vertex's Newton equation: H dx = force.
struct Equation {
    force: vec3<f32>,
    hessian: mat3x3<f32>,
}

// energy.rs `solve3` (the same as the end of `solve`): xyz the solution, w 0 if H is singular.
fn solve3(hessian: mat3x3<f32>, force: vec3<f32>) -> vec4<f32> {
    let a00 = hessian[0].x;
    let a10 = hessian[0].y;
    let a20 = hessian[0].z;
    let a01 = hessian[1].x;
    let a11 = hessian[1].y;
    let a21 = hessian[1].z;
    let a02 = hessian[2].x;
    let a12 = hessian[2].y;
    let a22 = hessian[2].z;
    let c00 = a11 * a22 - a12 * a21;
    let c01 = a02 * a21 - a01 * a22;
    let c02 = a01 * a12 - a02 * a11;
    let c10 = a12 * a20 - a10 * a22;
    let c11 = a00 * a22 - a02 * a20;
    let c12 = a02 * a10 - a00 * a12;
    let c20 = a10 * a21 - a11 * a20;
    let c21 = a01 * a20 - a00 * a21;
    let c22 = a00 * a11 - a01 * a10;
    let det = a00 * c00 + a01 * c10 + a02 * c20;
    if !(det > 1.0e-30) {
        return vec4<f32>(0.0);
    }
    let inv = 1.0 / det;
    return vec4<f32>(
        (c00 * force.x + c01 * force.y + c02 * force.z) * inv,
        (c10 * force.x + c11 * force.y + c12 * force.z) * inv,
        (c20 * force.x + c21 * force.y + c22 * force.z) * inv,
        1.0,
    );
}

// energy.rs `add_contact`.
fn add_contact(force: vec3<f32>, hessian: mat3x3<f32>, x: vec3<f32>, previous: vec3<f32>, o: vec4<f32>, c: Contact, epsilon: f32) -> Equation {
    var out = Equation(force, hessian);
    let depth = c.distance - o.w;
    let n = o.xyz;
    if !(depth > 0.0) {
        // Outside: the penalty counts only if the step without it ends inside (NaN: never).
        let free = solve3(hessian, force);
        if !(depth <= 0.0) || free.w == 0.0 || !(dot(n, free.xyz) < depth) {
            return out;
        }
    }
    let k = c.stiffness;
    out.force = force + n * (k * depth);
    out.hessian = hessian + outer(n, n * k);
    let step = solve3(out.hessian, out.force);
    if step.w == 0.0 {
        return out;
    }
    let lambda = k * max(depth - dot(n, step.xyz), 0.0);
    let f = friction(x - previous, n, c.friction, lambda, epsilon);
    out.force = out.force - f.u * f.c;
    out.hessian = out.hessian + tangent_block(n, f.c);
    return out;
}

// energy.rs `friction`: the tangential motion u and the factor c (the force is −c u).
struct Friction {
    u: vec3<f32>,
    c: f32,
}

fn friction(d: vec3<f32>, n: vec3<f32>, mu: f32, lambda: f32, epsilon: f32) -> Friction {
    let u = d - n * dot(n, d);
    let slip = sqrt(dot(u, u));
    var weight: f32;
    if slip < epsilon {
        weight = (2.0 - slip / epsilon) / epsilon;
    } else {
        weight = 1.0 / slip;
    }
    return Friction(u, mu * lambda * weight);
}

// energy.rs `tangent_block`.
fn tangent_block(n: vec3<f32>, c: f32) -> mat3x3<f32> {
    return diagonal(c) - outer(n, n * c);
}

// energy.rs `keep_out`.
fn keep_out(step: vec3<f32>, o: vec4<f32>, c: Contact) -> vec3<f32> {
    let n = o.xyz;
    let least = body.contact.w * c.distance - o.w;
    let normal = dot(n, step);
    if normal < least {
        return step + n * (least - normal);
    }
    return step;
}

// collide.rs `pair`: the numbers of a cloth contact between slots a and b (ticket 46): radius
// the contact distance (the sum), the smaller stiffness, the mean friction.
fn contact_pair(a: u32, b: u32) -> Contact {
    let ca = contacts[a];
    let cb = contacts[b];
    return Contact(0.0, 0.5 * (ca.friction + cb.friction), min(ca.stiffness, cb.stiffness), ca.radius + cb.radius);
}

// collide.rs `ClothContact::gap`: Σ wⱼ xⱼ.
fn weighted(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>, w: vec4<f32>) -> vec3<f32> {
    return a * w.x + b * w.y + c * w.z + d * w.w;
}

// ---------------------------------------------------------------------------------------------
// 1. Predict: the inertia target and the start point of the iterations (cpu.rs, step 1).

@compute @workgroup_size(WORKGROUP)
fn predict(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    let x = positions[i].xyz;
    let vertex = vertices[i];
    slots[i].previous = vec4<f32>(x, 0.0);
    if vertex.z != 0.0 {
        slots[i].inertia = vec4<f32>(x, -1.0);
        return;
    }
    let h = params.gravity.w;
    let gravity = params.gravity.xyz;
    let start = x + slots[i].velocity.xyz * params.keep_h;
    slots[i].inertia = vec4<f32>(start + gravity, vertex.x / (h * h));
    var first = start + gravity * vertex.y;
    // A vertex on the body or the floor (ticket 15): energy.rs `contact_start`.
    if body.size.w != 0u {
        let o = obstacle(x);
        let c = contacts[i];
        if o.w < c.distance + body.contact.z {
            first = x + contact_start(first - x, gravity, o, c);
        }
    }
    // A vertex on the cloth (ticket 46): the same, against its nearest contact (collide.rs
    // `ContactList::start`).
    if COLLIDE {
        let base = i * LIST;
        let head = collisions[base];
        if head.x > 0u {
            let cv = collisions[base + 1u];
            let cw = bitcast<vec4<f32>>(collisions[base + 2u]);
            let cn = collisions[base + 3u];
            let pair = contact_pair(cv.x, cv.z);
            if bitcast<f32>(head.y) < pair.radius + body.contact.z {
                var n = bitcast<vec3<f32>>(cn.xyz);
                if cw[cn.w] < 0.0 {
                    n = -n;
                }
                first = x + contact_start(first - x, gravity, vec4<f32>(n, 0.0), pair);
            }
        }
    }
    positions[i] = vec4<f32>(first, 1.0);
}

// ---------------------------------------------------------------------------------------------
// 2. Solve: one Newton step on each vertex of one colour (cpu.rs `solve_vertex`).

fn outer(a: vec3<f32>, b: vec3<f32>) -> mat3x3<f32> {
    return mat3x3<f32>(a * b.x, a * b.y, a * b.z);
}

fn diagonal(d: f32) -> mat3x3<f32> {
    return mat3x3<f32>(vec3<f32>(d, 0.0, 0.0), vec3<f32>(0.0, d, 0.0), vec3<f32>(0.0, 0.0, d));
}

struct Block {
    gradient: vec3<f32>,
    hessian: mat3x3<f32>,
}

// Folds (v2 ticket 23; fold.rs): a hinge with w.w < 0 is a crease (w.z == 0: the edge x0 x1 and
// the opposite vertices x2 x3; w.x the fold angle, w.y the stiffness) or a layer contact (the
// vertex x0 over the triangle x1 x2 x3; w.xy the triangle's weights, w.z the side times the least
// distance, -w.w the stiffness).

// fold.rs `angle`: atan2(s, c) by a polynomial.
fn fold_angle_of(s: f32, c: f32) -> f32 {
    let a = abs(s);
    let b = abs(c);
    let large = max(a, b);
    if !(large > 0.0) {
        return 0.0;
    }
    let z = min(a, b) / large;
    let z2 = z * z;
    var r = z
        * (0.999866
            + z2 * (-0.3302995 + z2 * (0.180141 + z2 * (-0.085133 + z2 * 0.0208351))));
    if a > b {
        r = HALF_PI - r;
    }
    if c < 0.0 {
        r = PI - r;
    }
    if s < 0.0 {
        r = -r;
    }
    return r;
}

// fold.rs `fold_angle` and `crease_error`.
fn crease_error(rest: f32, x0: vec3<f32>, x1: vec3<f32>, x2: vec3<f32>, x3: vec3<f32>) -> f32 {
    let e = x1 - x0;
    let len = sqrt(dot(e, e));
    var phi = 0.0;
    if len > 1.0e-9 {
        let n0 = cross3(e, x2 - x0);
        let n1 = cross3(x3 - x0, e);
        phi = fold_angle_of(-dot(cross3(n0, n1), e) / len, dot(n0, n1));
    }
    if rest > 0.0 && phi < -HALF_PI {
        phi += TAU;
    }
    if rest < 0.0 && phi > HALF_PI {
        phi -= TAU;
    }
    return phi - rest;
}

// fold.rs `Depth`: the triangle's normal toward the vertex's side, the depth (negative: farther),
// the part of the vertex from its point that lies along the plane, and twice the triangle's area
// (0: the vertex is not over its point).
struct Depth {
    normal: vec3<f32>,
    depth: f32,
    beside: vec3<f32>,
    area: f32,
}

// fold.rs `weights`.
fn layer_weights(hinge: Hinge) -> vec2<f32> {
    var first = hinge.w.x;
    if first >= FOLD_BETWEEN - 0.5 {
        first -= FOLD_BETWEEN;
    }
    return vec2<f32>(first, hinge.w.y);
}

// fold.rs `contact_depth`.
fn contact_depth(hinge: Hinge, x0: vec3<f32>, x1: vec3<f32>, x2: vec3<f32>, x3: vec3<f32>) -> Depth {
    var out: Depth;
    var n = cross3(x2 - x1, x3 - x1);
    let area = sqrt(dot(n, n));
    if !(area > 1.0e-12) {
        return out;
    }
    n = n * (1.0 / area);
    let w = layer_weights(hinge);
    let q = x1 + (x2 - x1) * w.x + (x3 - x1) * w.y;
    var side = 1.0;
    if hinge.w.z < 0.0 {
        side = -1.0;
    }
    let apart = x0 - q;
    let along = dot(n, apart);
    let beside = apart - n * along;
    var slide = FOLD_SLIDE;
    var wide = 1.0;
    if hinge.w.x >= FOLD_BETWEEN - 0.5 {
        slide = FOLD_SLIDE_BETWEEN;
        wide = FOLD_AREA_BETWEEN;
    }
    if dot(beside, beside) > min(slide * slide, area * wide) {
        return out;
    }
    let depth = abs(hinge.w.z) - along * side;
    return Depth(n * side, depth, beside, area);
}

// fold.rs `contact_law`: x the stiffness, y how far the force grows, z the depth within that.
fn contact_law(hinge: Hinge, depth: f32) -> vec3<f32> {
    var k = -hinge.w.w * FOLD_HOLD;
    var reach = FOLD_HOLD_REACH;
    if depth > 0.0 {
        k = -hinge.w.w;
        reach = 2.0 * abs(hinge.w.z);
    }
    return vec3<f32>(k, reach, clamp(depth, -reach, reach));
}

// fold.rs `energy`.
fn fold_energy(hinge: Hinge, x0: vec3<f32>, x1: vec3<f32>, x2: vec3<f32>, x3: vec3<f32>) -> f32 {
    var k = 0.0;
    var error = 0.0;
    var reach = 0.0;
    if hinge.w.z == 0.0 {
        k = hinge.w.y;
        error = abs(crease_error(hinge.w.x, x0, x1, x2, x3));
        reach = FOLD_REACH;
    } else {
        let c = contact_depth(hinge, x0, x1, x2, x3);
        if !(c.area > 0.0) {
            return 0.0;
        }
        let law = contact_law(hinge, c.depth);
        k = law.x;
        error = abs(c.depth);
        reach = law.y;
    }
    if error <= reach {
        return 0.5 * k * error * error;
    }
    return k * reach * (error - 0.5 * reach);
}

// fold.rs `force`.
fn fold_block(hinge: Hinge, corner: u32) -> Block {
    var out: Block;
    let x0 = positions[hinge.v.x].xyz;
    let x1 = positions[hinge.v.y].xyz;
    let x2 = positions[hinge.v.z].xyz;
    let x3 = positions[hinge.v.w].xyz;
    if hinge.w.z != 0.0 {
        let c = contact_depth(hinge, x0, x1, x2, x3);
        if !(c.area > 0.0) {
            return out;
        }
        let law = contact_law(hinge, c.depth);
        let k = law.x;
        // fold.rs `contact_slopes`.
        var side = 1.0;
        if hinge.w.z < 0.0 {
            side = -1.0;
        }
        let t = c.beside * (side / c.area);
        let s0 = c.normal;
        let w = layer_weights(hinge);
        let s1 = cross3(x2 - x3, t) - c.normal * (1.0 - w.x - w.y);
        let s2 = cross3(x3 - x1, t) - c.normal * w.x;
        let s3 = cross3(x1 - x2, t) - c.normal * w.y;
        let sizes = vec4<f32>(sqrt(dot(s0, s0)), sqrt(dot(s1, s1)), sqrt(dot(s2, s2)), sqrt(dot(s3, s3)));
        var g = s3;
        var size = sizes.w;
        if corner == 0u {
            g = s0;
            size = sizes.x;
        } else if corner == 1u {
            g = s1;
            size = sizes.y;
        } else if corner == 2u {
            g = s2;
            size = sizes.z;
        }
        if !(size > 0.0) {
            return out;
        }
        out.gradient = g * -(k * law.z);
        let sum = sizes.x + sizes.y + sizes.z + sizes.w;
        out.hessian = outer(g, g * (k * sum / size));
        return out;
    }
    let e = x1 - x0;
    let len = sqrt(dot(e, e));
    let n0 = cross3(e, x2 - x0);
    let n1 = cross3(x3 - x0, e);
    let nn0 = dot(n0, n0);
    let nn1 = dot(n1, n1);
    if !(len > 1.0e-9 && nn0 > 1.0e-20 && nn1 > 1.0e-20) {
        return out;
    }
    let a = n0 * (1.0 / nn0);
    let b = n1 * (1.0 / nn1);
    var g = b * len;
    if corner == 0u {
        g = a * (dot(x2 - x1, e) / len) + b * (dot(x3 - x1, e) / len);
    } else if corner == 1u {
        g = a * (-dot(x2 - x0, e) / len) + b * (-dot(x3 - x0, e) / len);
    } else if corner == 2u {
        g = a * len;
    }
    let k = hinge.w.y;
    let error = clamp(crease_error(hinge.w.x, x0, x1, x2, x3), -FOLD_REACH, FOLD_REACH);
    out.gradient = g * (k * error);
    out.hessian = outer(g, g * k);
    return out;
}

// drag.rs `DragPoint::force`: xyz the spring's force on the vertex at x, w the stiffness of its
// block.
fn drag_spring(point: DragPoint, x: vec3<f32>) -> vec4<f32> {
    let d = point.goal.xyz - x;
    let s = sqrt(dot(d, d));
    var k = point.goal.w;
    if s > drag.reach {
        k *= drag.reach / s;
    }
    return vec4<f32>(d * k, k);
}

// energy.rs `membrane_force`.
fn membrane(t: Triangle, corner: u32, x0: vec3<f32>, x1: vec3<f32>, x2: vec3<f32>) -> Block {
    let a = t.dm_inv.x;
    let b = t.dm_inv.y;
    let c = t.dm_inv.z;
    let d = t.dm_inv.w;
    let e1 = x1 - x0;
    let e2 = x2 - x0;
    let fw = e1 * a + e2 * c;
    let ff = e1 * b + e2 * d;
    var g0 = c;
    var g1 = d;
    if corner == 0u {
        g0 = -(a + c);
        g1 = -(b + d);
    } else if corner == 1u {
        g0 = a;
        g1 = b;
    }
    let kw = t.stiffness.x;
    let kf = t.stiffness.y;
    let ks = t.stiffness.z;
    let ww = dot(fw, fw);
    let wf = dot(fw, ff);
    let fff = dot(ff, ff);
    var s00 = kw * (0.5 * (ww - 1.0));
    var s11 = kf * (0.5 * (fff - 1.0));
    // Past the stretch limit (v2 ticket 37).
    let lock = t.stiffness.w;
    var cw = kw;
    var cf = kf;
    if lock > 0.0 {
        let w = max(0.5 * (ww - 1.0) - lock, 0.0);
        let f = max(0.5 * (fff - 1.0) - lock, 0.0);
        s00 += kw * HARDENING * w * w / lock;
        s11 += kf * HARDENING * f * f / lock;
        cw += 2.0 * kw * HARDENING * w / lock;
        cf += 2.0 * kf * HARDENING * f / lock;
    }
    let s01 = ks * wf;
    let stress = max(s00 * g0 * g0 + 2.0 * s01 * g0 * g1 + s11 * g1 * g1, 0.0);
    // The area term (ticket 42; energy.rs `membrane_force`), folded into the StVK sums.
    var t00 = s00;
    var t01 = s01;
    var t11 = s11;
    var block = mat3x3<f32>();
    let jj = ww * fff - wf * wf;
    if jj < AREA_FLOOR * AREA_FLOOR && jj > 0.0 {
        let j = sqrt(jj);
        let k = min(kw, kf);
        let floor = AREA_FLOOR * AREA_FLOOR;
        let area = k * (1.0 - floor / jj) / j;
        t00 += area * fff;
        t01 -= area * wf;
        t11 += area * ww;
        let r = fw * (g0 * fff - g1 * wf) + ff * (g1 * ww - g0 * wf);
        block = outer(r, r * (2.0 * k * floor / (jj * jj * j)));
    }
    var out: Block;
    out.gradient = fw * (t00 * g0 + t01 * g1) + ff * (t01 * g0 + t11 * g1);
    let q = fw * g1 + ff * g0;
    out.hessian = outer(fw, fw * (cw * g0 * g0)) + outer(ff, ff * (cf * g1 * g1)) + outer(q, q * ks)
        + diagonal(stress) + block;
    return out;
}

// A slot of a contact in `solve` (ticket 46): the solved slot at `xi`, a slot of its colour from
// the snapshot at the start of the iteration (it moves in this dispatch), any other as it is.
fn contact_slot(s: u32, k: u32, corner: u32, xi: vec3<f32>) -> vec3<f32> {
    if k == corner {
        return xi;
    }
    if s >= range.start && s < range.start + range.count {
        return bitcast<vec3<f32>>(collisions[params.snapshot_at + s].xyz);
    }
    return positions[s].xyz;
}

@compute @workgroup_size(WORKGROUP)
fn solve(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= range.count {
        return;
    }
    let i = range.start + id.x;
    let inertia = slots[i].inertia;
    let k = inertia.w;
    if k < 0.0 {
        return;
    }
    let xi = positions[i].xyz;
    var force = (inertia.xyz - xi) * k;
    var hessian = diagonal(k);
    // The drag (tickets 17 and 34, cpu.rs): the spring of each held vertex.
    for (var p = 0u; p < drag.count; p++) {
        if drag.points[p].slot == i {
            let spring = drag_spring(drag.points[p], xi);
            force += spring.xyz;
            hessian += diagonal(spring.w);
        }
    }
    let first = adjacency[i];
    let last = adjacency[i + 1u];
    for (var e = first; e < last; e++) {
        let entry = adjacency[e];
        let kind = entry >> 30u;
        let corner = (entry >> 28u) & 3u;
        let element = entry & ELEMENT_MASK;
        if kind == KIND_TRIANGLE {
            let t = triangles[element];
            let block = membrane(t, corner, positions[t.v.x].xyz, positions[t.v.y].xyz, positions[t.v.z].xyz);
            force -= block.gradient;
            hessian += block.hessian;
        } else if kind == KIND_HINGE {
            // Bending (ticket 32): energy.rs `hinge_force`, ½ S² tan²(θ / 2).
            let hinge = hinges[element];
            if FOLDS && hinge.w.w < 0.0 {
                let block = fold_block(hinge, corner);
                force -= block.gradient;
                hessian += block.hessian;
                continue;
            }
            let x3 = positions[hinge.v.w].xyz;
            let s = (positions[hinge.v.x].xyz - x3) * hinge.w.x + (positions[hinge.v.y].xyz - x3) * hinge.w.y
                + (positions[hinge.v.z].xyz - x3) * hinge.w.z;
            var w = -(hinge.w.x + hinge.w.y + hinge.w.z);
            if corner < 3u {
                w = hinge.w[corner];
            }
            let q = dot(s, s) * hinge.w.w;
            let r = 1.0 / (1.0 - min(q, FOLD_CAP));
            let g = r * r;
            // No second term beyond the cap (the energy is quadratic there).
            let curve = select(0.0, 4.0 * r * g * hinge.w.w, q <= FOLD_CAP);
            let ws = s * w;
            force -= ws * g;
            hessian += diagonal(w * w * g) + outer(ws, ws * curve);
        } else if kind == KIND_SPRING {
            // A seam (ticket 16) and its damper (ticket 31): energy.rs `spring_force`.
            let spring = springs[element];
            let gap = spring_gap(spring);
            let before = spring_gap_before(spring);
            let w = spring.w[corner];
            let k = spring.stiffness.x;
            let d = k * sqrt(dot(before, before)) * params.seam.w;
            let pull = gap * k + (gap - before) * d;
            force -= pull * w;
            hessian += diagonal((k + d) * w * w);
        }
    }
    // The cloth's contacts with itself (ticket 46), after the elements: collide.rs
    // `add_cloth_contacts`.
    if COLLIDE {
        let base = i * LIST;
        let found = collisions[base].x;
        if found > 0u {
            let free = solve3(hessian, force);
            let epsilon = body.contact.y;
            for (var m = 0u; m < found; m++) {
                let cv = collisions[base + 1u + 3u * m];
                let cw = bitcast<vec4<f32>>(collisions[base + 2u + 3u * m]);
                let cn = collisions[base + 3u + 3u * m];
                let n = bitcast<vec3<f32>>(cn.xyz);
                let corner = cn.w;
                let wi = cw[corner];
                let gap = weighted(contact_slot(cv.x, 0u, corner, xi), contact_slot(cv.y, 1u, corner, xi),
                    contact_slot(cv.z, 2u, corner, xi), contact_slot(cv.w, 3u, corner, xi), cw);
                let d = dot(n, gap);
                let pair = contact_pair(cv.x, cv.z);
                let r = pair.radius;
                var ahead = d;
                if free.w != 0.0 {
                    ahead = d + dot(n, free.xyz) * wi;
                }
                if !(d < r || ahead < r) {
                    continue;
                }
                // The slots of the contact in this dispatch each close their share of the gap.
                var moving = 0u;
                for (var k = 0u; k < 4u; k++) {
                    if cw[k] != 0.0 && cv[k] >= range.start && cv[k] < range.start + range.count {
                        moving += 1u;
                    }
                }
                let share = 1.0 / f32(max(moving, 1u));
                // collide.rs `EDGE_SHARE`.
                var kc = pair.stiffness;
                if cw.x != 1.0 {
                    kc = pair.stiffness * EDGE_SHARE;
                }
                let depth = r - d;
                force += n * (kc * depth * wi * share);
                hessian += outer(n, n * (kc * wi * wi));
                let lambda = kc * min(max(depth, 0.0), r);
                let mu = pair.friction;
                if !(lambda > 0.0 && mu > 0.0) {
                    continue;
                }
                let before = weighted(slots[cv.x].previous.xyz, slots[cv.y].previous.xyz, slots[cv.z].previous.xyz,
                    slots[cv.w].previous.xyz, cw);
                let f = friction(gap - before, n, mu, lambda, epsilon);
                force -= f.u * (f.c * wi * share);
                hessian += tangent_block(n, f.c * wi * wi);
            }
        }
    }
    // The body and the floor (ticket 15), after the elements.
    var o = vec4<f32>(0.0, 0.0, 0.0, FAR);
    if body.size.w != 0u {
        o = obstacle(xi);
        let equation = add_contact(force, hessian, xi, slots[i].previous.xyz, o, contacts[i], body.contact.y);
        force = equation.force;
        hessian = equation.hessian;
    }
    // energy.rs `solve3`: the adjugate over the determinant.
    let a00 = hessian[0].x;
    let a10 = hessian[0].y;
    let a20 = hessian[0].z;
    let a01 = hessian[1].x;
    let a11 = hessian[1].y;
    let a21 = hessian[1].z;
    let a02 = hessian[2].x;
    let a12 = hessian[2].y;
    let a22 = hessian[2].z;
    let c00 = a11 * a22 - a12 * a21;
    let c01 = a02 * a21 - a01 * a22;
    let c02 = a01 * a12 - a02 * a11;
    let c10 = a12 * a20 - a10 * a22;
    let c11 = a00 * a22 - a02 * a20;
    let c12 = a02 * a10 - a00 * a12;
    let c20 = a10 * a21 - a11 * a20;
    let c21 = a01 * a20 - a00 * a21;
    let c22 = a00 * a11 - a01 * a10;
    let det = a00 * c00 + a01 * c10 + a02 * c20;
    if !(det > 1.0e-30) {
        return;
    }
    let inv = 1.0 / det;
    var dx = vec3<f32>(
        (c00 * force.x + c01 * force.y + c02 * force.z) * inv,
        (c10 * force.x + c11 * force.y + c12 * force.z) * inv,
        (c20 * force.x + c21 * force.y + c22 * force.z) * inv,
    );
    if body.size.w != 0u {
        dx = keep_out(dx, o, contacts[i]);
    }
    positions[i] = vec4<f32>(xi + dx, 1.0);
}

// ---------------------------------------------------------------------------------------------
// 3. Update: the velocities, and the change of the energy each slot owns over the step (ticket
// 42; cpu.rs, step 3: `slot_energy`). First `element_energy`, one thread per element: the
// change of its energy, so that `update` only adds up the elements a slot owns (computed in
// `update`, each lane of a SIMD group ran the energies of every kind for every entry).

// energy.rs `membrane_energy`.
fn membrane_energy(t: Triangle, x0: vec3<f32>, x1: vec3<f32>, x2: vec3<f32>) -> f32 {
    let e1 = x1 - x0;
    let e2 = x2 - x0;
    let fw = e1 * t.dm_inv.x + e2 * t.dm_inv.z;
    let ff = e1 * t.dm_inv.y + e2 * t.dm_inv.w;
    let ww = dot(fw, fw);
    let wf = dot(fw, ff);
    let fff = dot(ff, ff);
    let e00 = 0.5 * (ww - 1.0);
    let e11 = 0.5 * (fff - 1.0);
    let e01 = 0.5 * wf;
    let kw = t.stiffness.x;
    let kf = t.stiffness.y;
    var stvk = 0.5 * kw * e00 * e00 + 0.5 * kf * e11 * e11 + 2.0 * t.stiffness.z * e01 * e01;
    let lock = t.stiffness.w;
    if lock > 0.0 {
        let w = max(e00 - lock, 0.0);
        let f = max(e11 - lock, 0.0);
        stvk += HARDENING * (kw * w * w * w + kf * f * f * f) / (3.0 * lock);
    }
    let jj = ww * fff - wf * wf;
    if jj < AREA_FLOOR * AREA_FLOOR && jj > 0.0 {
        let j = sqrt(jj);
        let gap = AREA_FLOOR - j;
        return stvk + min(kw, kf) * gap * gap / j;
    }
    return stvk;
}

// energy.rs `hinge_energy`.
fn hinge_energy(hinge: Hinge, x0: vec3<f32>, x1: vec3<f32>, x2: vec3<f32>, x3: vec3<f32>) -> f32 {
    let s = (x0 - x3) * hinge.w.x + (x1 - x3) * hinge.w.y + (x2 - x3) * hinge.w.z;
    let ss = dot(s, s);
    let q = ss * hinge.w.w;
    if q <= FOLD_CAP {
        return 0.5 * ss / (1.0 - q);
    }
    let r = 1.0 / (1.0 - FOLD_CAP);
    return 0.5 * (ss * r * r - FOLD_CAP * r * (r - 1.0) / hinge.w.w);
}

// drag.rs `DragPoint::energy`.
fn drag_energy(point: DragPoint, x: vec3<f32>) -> f32 {
    let d = x - point.goal.xyz;
    let s = sqrt(dot(d, d));
    if s > drag.reach {
        return point.goal.w * drag.reach * (s - 0.5 * drag.reach);
    }
    return 0.5 * point.goal.w * s * s;
}

// The change of the energy of one element over the step (the same operations as in cpu.rs
// `slot_energy`): element `e` is spring e, then triangle e − springs, then hinge
// e − springs − triangles.
@compute @workgroup_size(WORKGROUP)
fn element_energy(@builtin(global_invocation_id) id: vec3<u32>) {
    let e = id.x;
    if e < params.springs {
        // energy.rs `spring_energy`, at the stiffness now.
        let spring = springs[e];
        let gap = spring_gap(spring);
        let before = spring_gap_before(spring);
        changes[e] = 0.5 * spring.stiffness.x * dot(gap, gap)
            - 0.5 * spring.stiffness.x * dot(before, before);
        return;
    }
    let n = e - params.springs;
    if n < params.triangles {
        let t = triangles[n];
        changes[e] = membrane_energy(t, positions[t.v.x].xyz, positions[t.v.y].xyz,
                positions[t.v.z].xyz)
            - membrane_energy(t, slots[t.v.x].previous.xyz, slots[t.v.y].previous.xyz,
                slots[t.v.z].previous.xyz);
        return;
    }
    let k = n - params.triangles;
    if k < params.hinges {
        let hinge = hinges[k];
        if FOLDS && hinge.w.w < 0.0 {
            changes[e] = fold_energy(hinge, positions[hinge.v.x].xyz, positions[hinge.v.y].xyz,
                    positions[hinge.v.z].xyz, positions[hinge.v.w].xyz)
                - fold_energy(hinge, slots[hinge.v.x].previous.xyz, slots[hinge.v.y].previous.xyz,
                    slots[hinge.v.z].previous.xyz, slots[hinge.v.w].previous.xyz);
            return;
        }
        changes[e] = hinge_energy(hinge, positions[hinge.v.x].xyz, positions[hinge.v.y].xyz,
                positions[hinge.v.z].xyz, positions[hinge.v.w].xyz)
            - hinge_energy(hinge, slots[hinge.v.x].previous.xyz, slots[hinge.v.y].previous.xyz,
                slots[hinge.v.z].previous.xyz, slots[hinge.v.w].previous.xyz);
    }
}

@compute @workgroup_size(WORKGROUP)
fn update(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    let x = positions[i].xyz;
    let p = slots[i].previous.xyz;
    let k = slots[i].inertia.w;
    var v = vec3<f32>(0.0);
    var start = vec3<f32>(0.0);
    var change = 0.0;
    if k >= 0.0 {
        // Kinetic and gravity energy: m / h² (½ (|d|² − |d₀|²) − g h² · d).
        let d = x - p;
        let old = slots[i].velocity.xyz * params.keep_h;
        v = d / params.gravity.w;
        start = old / params.gravity.w;
        change = k * (0.5 * (dot(d, d) - dot(old, old)) - dot(params.gravity.xyz, d));
    }
    for (var n = 0u; n < drag.count; n++) {
        if drag.points[n].slot == i {
            change += drag_energy(drag.points[n], x) - drag_energy(drag.points[n], p);
        }
    }
    // The elements whose first corner the slot is, in the order of its entries.
    let first = adjacency[i];
    let last = adjacency[i + 1u];
    for (var e = first; e < last; e++) {
        let entry = adjacency[e];
        if ((entry >> 28u) & 3u) != 0u {
            continue;
        }
        let kind = entry >> 30u;
        let element = entry & ELEMENT_MASK;
        if kind == KIND_SPRING {
            change += changes[element];
        } else if kind == KIND_TRIANGLE {
            change += changes[params.springs + element];
        } else if kind == KIND_HINGE {
            change += changes[params.springs + params.triangles + element];
        }
    }
    slots[i].velocity = vec4<f32>(v, change);
    slots[i].inertia = vec4<f32>(start, k);
    // The distance of the slot's nearest contact, for the next step's start (ticket 46).
    if COLLIDE {
        measure_first(i);
    }
}

// The energy check (ticket 42; cpu.rs, step 3, and energy.rs `limit_energy`): the excess so far
// and the changes, and the kinetic energy of the velocity the step started from, the cross term
// and that of the step's change of velocity, added up in one workgroup (each thread a strided
// share, the first thread's change from the excess, then a tree, as in `measure_motion`). If the
// excess is more than the slack, the kinetic energy pays for the part above it: from the step's
// change of velocity if that is enough, else from every velocity.

var<workgroup> gain_sum: array<f32, MOTION_WORKGROUP>;
var<workgroup> start_sum: array<f32, MOTION_WORKGROUP>;
var<workgroup> cross_sum: array<f32, MOTION_WORKGROUP>;
var<workgroup> change_sum: array<f32, MOTION_WORKGROUP>;

@compute @workgroup_size(MOTION_WORKGROUP)
fn limit_energy(@builtin(local_invocation_index) t: u32) {
    // Read before the first barrier; only thread 0 writes it, after the last.
    let carried = motion[1];
    var gain = 0.0;
    if t == 0u {
        gain = carried.x;
    }
    var sa = 0.0;
    var sb = 0.0;
    var sc = 0.0;
    for (var i = t; i < params.count; i += MOTION_WORKGROUP) {
        let m = vertices[i].x;
        let a = slots[i].inertia.xyz;
        let v = slots[i].velocity;
        let d = v.xyz - a;
        gain += v.w;
        sa += 0.5 * m * dot(a, a);
        sb += m * dot(a, d);
        sc += 0.5 * m * dot(d, d);
    }
    gain_sum[t] = gain;
    start_sum[t] = sa;
    cross_sum[t] = sb;
    change_sum[t] = sc;
    workgroupBarrier();
    for (var stride = MOTION_WORKGROUP / 2u; stride > 0u; stride /= 2u) {
        if t < stride {
            gain_sum[t] += gain_sum[t + stride];
            start_sum[t] += start_sum[t + stride];
            cross_sum[t] += cross_sum[t + stride];
            change_sum[t] += change_sum[t + stride];
        }
        workgroupBarrier();
    }
    // energy.rs `limit_energy`.
    let excess = max(gain_sum[0], 0.0);
    let over = excess - carried.y;
    let a = start_sum[0];
    let b = cross_sum[0];
    let c = change_sum[0];
    let kinetic = a + b + c;
    var left = excess;
    if over > 0.0 && kinetic > 0.0 {
        let paid = min(over, ENERGY_SHARE * kinetic);
        let goal = kinetic - paid;
        if a <= goal && c > 0.0 {
            // The larger root of A + B s + C s² = goal (`target` is a reserved word in WGSL).
            let d = goal - a;
            let root = sqrt(b * b + 4.0 * c * d);
            var s = 0.0;
            if b < 0.0 {
                s = (root - b) / (2.0 * c);
            } else if b + root > 0.0 {
                s = 2.0 * d / (b + root);
            }
            s = min(s, 1.0);
            for (var i = t; i < params.count; i += MOTION_WORKGROUP) {
                let start = slots[i].inertia.xyz;
                slots[i].velocity = vec4<f32>(start + (slots[i].velocity.xyz - start) * s, 0.0);
            }
            left = excess - paid;
        } else {
            let s = sqrt(goal / kinetic);
            for (var i = t; i < params.count; i += MOTION_WORKGROUP) {
                slots[i].velocity = vec4<f32>(slots[i].velocity.xyz * s, 0.0);
            }
            left = excess - paid;
        }
    }
    if t == 0u {
        motion[1].x = left;
    }
}

// ---------------------------------------------------------------------------------------------
// 4. Sew: the stiffness of each open seam spring that does not close fast rises (ticket 16;
// cpu.rs, step 4).

// energy.rs `spring_gap`.
fn spring_gap(spring: Spring) -> vec3<f32> {
    return positions[spring.v.x].xyz * spring.w.x + positions[spring.v.y].xyz * spring.w.y
        + positions[spring.v.z].xyz * spring.w.z;
}

// The gap at the start of the step (ticket 31: the seams' damper in `solve`).
fn spring_gap_before(spring: Spring) -> vec3<f32> {
    return slots[spring.v.x].previous.xyz * spring.w.x
        + slots[spring.v.y].previous.xyz * spring.w.y
        + slots[spring.v.z].previous.xyz * spring.w.z;
}

// energy.rs `sew_stiffness`: the new stiffness and gap.
fn sew_stiffness(k: vec4<f32>, gap: vec3<f32>, ramp: vec4<f32>) -> vec2<f32> {
    let open = sqrt(dot(gap, gap));
    if open > ramp.y && k.z - open < ramp.z {
        return vec2<f32>(min(k.x * ramp.x, k.y), open);
    }
    return vec2<f32>(k.x, open);
}

@compute @workgroup_size(WORKGROUP)
fn sew(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.springs {
        return;
    }
    let spring = springs[i];
    let next = sew_stiffness(spring.stiffness, spring_gap(spring), params.seam);
    springs[i].stiffness.x = next.x;
    springs[i].stiffness.z = next.y;
}

// ---------------------------------------------------------------------------------------------
// Normals for drawing: the area-weighted sum of the face normals around each vertex (gather).

fn unit_or_z(n: vec3<f32>) -> vec3<f32> {
    let length_squared = dot(n, n);
    if length_squared > 0.0 {
        return n * inverseSqrt(length_squared);
    }
    return vec3<f32>(0.0, 0.0, 1.0);
}

// A unit vector in one f32: octahedral, 12 bits a side, a whole number from 1 to 2^24 (0 is none).
// viewport.wgsl reads it back.
fn pack_normal(n: vec3<f32>) -> f32 {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if n.z < 0.0 {
        p = (1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    }
    let q = floor(clamp(p * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) * 4095.0 + 0.5);
    return q.x * 4096.0 + q.y + 1.0;
}

@compute @workgroup_size(WORKGROUP)
fn vertex_normals(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    var n = vec3<f32>(0.0);
    let first = adjacency[i];
    let last = adjacency[i + 1u];
    // A vertex on a fold line has a normal for each side of it (v2 ticket 23,
    // ClothSetup::crease_normals): the first in xyz, the second packed in w.
    if FOLDS {
        var crease = false;
        for (var e = first; e < last; e++) {
            let entry = adjacency[e];
            if (entry >> 30u) == KIND_HINGE && ((entry >> 28u) & 3u) < 2u {
                let w = hinges[entry & ELEMENT_MASK].w;
                if w.w < 0.0 && w.z == 0.0 {
                    crease = true;
                }
            }
        }
        if crease {
            var side_a = vec3<f32>(0.0);
            var side_b = vec3<f32>(0.0);
            for (var e = first; e < last; e++) {
                let entry = adjacency[e];
                if (entry >> 30u) == KIND_TRIANGLE {
                    let t = triangles[entry & ELEMENT_MASK];
                    let x0 = positions[t.v.x].xyz;
                    let face = cross(positions[t.v.y].xyz - x0, positions[t.v.z].xyz - x0);
                    if ((t.v.w >> ((entry >> 28u) & 3u)) & 1u) == 1u {
                        side_b += face;
                    } else {
                        side_a += face;
                    }
                }
            }
            if dot(side_a, side_a) == 0.0 {
                side_a = side_b;
            }
            if dot(side_b, side_b) == 0.0 {
                side_b = side_a;
            }
            normals[i] = vec4<f32>(unit_or_z(side_a), pack_normal(unit_or_z(side_b)));
            return;
        }
    }
    for (var e = first; e < last; e++) {
        let entry = adjacency[e];
        if (entry >> 30u) == KIND_TRIANGLE {
            let t = triangles[entry & ELEMENT_MASK];
            let x0 = positions[t.v.x].xyz;
            n += cross(positions[t.v.y].xyz - x0, positions[t.v.z].xyz - x0);
        }
    }
    let length_squared = dot(n, n);
    var normal = vec3<f32>(0.0, 0.0, 1.0);
    if length_squared > 0.0 {
        normal = n * inverseSqrt(length_squared);
    }
    normals[i] = vec4<f32>(normal, 0.0);
}

// ---------------------------------------------------------------------------------------------
// Motion: Σ m |v|², Σ m, max |v|² and the farthest from the rest rule's marks in one workgroup
// (read back a few times a second to stop the simulation at rest).

var<workgroup> energy_sum: array<f32, MOTION_WORKGROUP>;
var<workgroup> mass_sum: array<f32, MOTION_WORKGROUP>;
var<workgroup> fastest: array<f32, MOTION_WORKGROUP>;

// The marks of the rest rule (v2 ticket 19, params.rs `STILL_REACH`): two per slot, the near and
// the wide one.
@group(0) @binding(18) var<storage, read_write> marks: array<vec4<f32>>;
const STILL_NEAR: f32 = 0.004;
const STILL_WIDE: f32 = 0.012;

var<workgroup> farthest: array<vec2<f32>, MOTION_WORKGROUP>;
// Which marks the cloth has left.
var<workgroup> left_marks: vec2<u32>;

@compute @workgroup_size(MOTION_WORKGROUP)
fn measure_motion(@builtin(local_invocation_index) t: u32) {
    var e = 0.0;
    var m = 0.0;
    var f = 0.0;
    var d = vec2<f32>(0.0);
    for (var i = t; i < params.count; i += MOTION_WORKGROUP) {
        let mass = vertices[i].x;
        let v = slots[i].velocity.xyz;
        let s = dot(v, v);
        e += mass * s;
        m += mass;
        f = max(f, s);
        let x = positions[i].xyz;
        let a = x - marks[2u * i].xyz;
        let b = x - marks[2u * i + 1u].xyz;
        d = max(d, vec2<f32>(dot(a, a), dot(b, b)));
    }
    farthest[t] = d;
    energy_sum[t] = e;
    mass_sum[t] = m;
    fastest[t] = f;
    workgroupBarrier();
    for (var stride = MOTION_WORKGROUP / 2u; stride > 0u; stride /= 2u) {
        if t < stride {
            energy_sum[t] += energy_sum[t + stride];
            mass_sum[t] += mass_sum[t + stride];
            fastest[t] = max(fastest[t], fastest[t + stride]);
            farthest[t] = max(farthest[t], farthest[t + stride]);
        }
        workgroupBarrier();
    }
    if t == 0u {
        motion[0] = vec4<f32>(energy_sum[0], mass_sum[0], fastest[0], f32(params.count));
        motion[2] = vec4<f32>(farthest[0], 0.0, 0.0);
        left_marks = vec2<u32>(farthest[0] >= vec2<f32>(STILL_NEAR * STILL_NEAR, STILL_WIDE * STILL_WIDE));
    }
    // A mark that is left is set again where the cloth is now.
    let again = workgroupUniformLoad(&left_marks);
    for (var i = t; i < params.count; i += MOTION_WORKGROUP) {
        if again.x != 0u {
            marks[2u * i] = positions[i];
        }
        if again.y != 0u {
            marks[2u * i + 1u] = positions[i];
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The cloth's contacts with itself (ticket 46, collide.rs): the bounds of the patches, the
// patches each may touch, the contacts of each slot (before `predict`, at the positions the step
// starts from), and the snapshot of the positions at the start of each iteration.

// collide.rs `cross3`.
fn cross3(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
}

fn piece_of(s: u32) -> u32 {
    return shape[4u * s + 2u] & 0xfffu;
}

fn layer_of(s: u32) -> u32 {
    return (shape[4u * s + 2u] >> 12u) & 0xfu;
}

fn patch_of(s: u32) -> u32 {
    return shape[4u * s + 2u] >> 17u;
}

// collide.rs `Collision::edge`: the mean edge of the slot's piece, m.
fn edge_of(s: u32) -> f32 {
    return bitcast<f32>(shape[4u * s + 3u]);
}

fn pattern_of(s: u32) -> vec2<f32> {
    return vec2<f32>(bitcast<f32>(shape[4u * s]), bitcast<f32>(shape[4u * s + 1u]));
}

// The e-th seam of slot s (3 words: the seam, its distance, the position along it).
fn seam_at(s: u32, e: u32) -> u32 {
    return params.seams_at + 3u * (NEAR_SEAMS * s + e);
}

fn flags_of(t: u32) -> u32 {
    return shape[params.flags_at + t];
}

// A patch's slots (x..y) and triangles (z..w); its region (the triangles with a corner among its
// slots) is `patch_region_range`.
fn patch_record(p: u32) -> vec4<u32> {
    let b = params.patches_at + 6u * p;
    return vec4<u32>(shape[b], shape[b + 1u], shape[b + 2u], shape[b + 3u]);
}

fn patch_region_range(p: u32) -> vec2<u32> {
    let b = params.patches_at + 6u * p;
    return vec2<u32>(shape[b + 4u], shape[b + 5u]);
}

fn patch_slot(k: u32) -> u32 {
    return shape[params.patch_slots_at + k];
}

fn patch_triangle(k: u32) -> u32 {
    return shape[params.patch_triangles_at + k];
}

fn patch_region(k: u32) -> u32 {
    return shape[params.regions_at + k];
}

// collide.rs `Collision::linked`.
fn linked(p: u32, q: u32) -> bool {
    let word = shape[params.links_at + p * params.link_row + q / 32u];
    return ((word >> (q % 32u)) & 1u) != 0u;
}

struct PatchBounds {
    lo: vec3<f32>,
    hi: vec3<f32>,
    velocity: vec3<f32>,
    spread: f32,
    axis: vec3<f32>,
    cone: f32,
}

// collide.rs `PatchBounds::closing`.
fn closing(a: PatchBounds, b: PatchBounds) -> f32 {
    let d = a.velocity - b.velocity;
    return params.frame * (sqrt(dot(d, d)) + a.spread + b.spread);
}

fn bounds_at(p: u32) -> u32 {
    return params.bounds_at + p * BOUNDS;
}

fn candidates_at(p: u32) -> u32 {
    return params.candidates_at + p * CANDIDATES;
}

fn patch_bound(p: u32) -> PatchBounds {
    let b = bounds_at(p);
    let lo = bitcast<vec4<f32>>(collisions[b]);
    let axis = bitcast<vec4<f32>>(collisions[b + 2u]);
    return PatchBounds(lo.xyz, bitcast<vec3<f32>>(collisions[b + 1u].xyz), bitcast<vec3<f32>>(collisions[b + 3u].xyz), lo.w, axis.xyz, axis.w);
}

// The box of each triangle where the frame starts (2 vec4 each), after the patches' candidates.
fn boxes_at(t: u32) -> u32 {
    return params.boxes_at + 2u * t;
}

fn triangle_normal(t: u32) -> vec3<f32> {
    let v = triangles[t].v;
    let a = positions[v.x].xyz;
    return cross3(positions[v.y].xyz - a, positions[v.z].xyz - a);
}

// collide.rs `patch_bounds`: also the boxes of the patch's triangles.
@compute @workgroup_size(WORKGROUP)
fn patch_bounds(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = id.x;
    if p >= params.patches {
        return;
    }
    let record = patch_record(p);
    for (var k = record.z; k < record.w; k++) {
        let t = patch_triangle(k);
        let v = triangles[t].v;
        let a = positions[v.x].xyz;
        let b = positions[v.y].xyz;
        let c = positions[v.z].xyz;
        let at = boxes_at(t);
        collisions[at] = vec4<u32>(bitcast<vec3<u32>>(min(min(a, b), c)), 0u);
        collisions[at + 1u] = vec4<u32>(bitcast<vec3<u32>>(max(max(a, b), c)), 0u);
    }
    var moving = vec3<f32>(0.0);
    for (var k = record.x; k < record.y; k++) {
        moving += slots[patch_slot(k)].velocity.xyz;
    }
    let velocity = moving / f32(max(record.y - record.x, 1u));
    var widest = 0.0;
    for (var k = record.x; k < record.y; k++) {
        let w = slots[patch_slot(k)].velocity.xyz - velocity;
        widest = max(widest, dot(w, w));
    }
    let spread = sqrt(widest);
    let region = patch_region_range(p);
    let big = bitcast<f32>(0x7f7fffffu);
    var lo = vec3<f32>(big);
    var hi = vec3<f32>(-big);
    var sum = vec3<f32>(0.0);
    for (var k = region.x; k < region.y; k++) {
        let t = patch_region(k);
        let v = triangles[t].v;
        let a = positions[v.x].xyz;
        let b = positions[v.y].xyz;
        let c = positions[v.z].xyz;
        lo = min(min(min(lo, a), b), c);
        hi = max(max(max(hi, a), b), c);
        sum += triangle_normal(t);
    }
    let ss = dot(sum, sum);
    var axis = vec3<f32>(0.0);
    var cone = -1.0;
    if ss > 0.0 {
        axis = sum / sqrt(ss);
        cone = 1.0;
        for (var k = region.x; k < region.y; k++) {
            let n = triangle_normal(patch_region(k));
            let nn = dot(n, n);
            if nn > 0.0 {
                cone = min(cone, dot(n, axis) / sqrt(nn));
            }
        }
    }
    let b = bounds_at(p);
    collisions[b] = bitcast<vec4<u32>>(vec4<f32>(lo, spread));
    collisions[b + 1u] = vec4<u32>(bitcast<vec3<u32>>(hi), 0u);
    collisions[b + 2u] = bitcast<vec4<u32>>(vec4<f32>(axis, cone));
    collisions[b + 3u] = vec4<u32>(bitcast<vec3<u32>>(velocity), 0u);
}

// collide.rs `smooth` (`smooth` is a reserved word in WGSL).
fn is_smooth(a: PatchBounds, b: PatchBounds, same: bool, smooth_cos: f32) -> bool {
    if same {
        return a.cone > smooth_cos;
    }
    let cone = min(a.cone, b.cone);
    if !(cone > 0.0) {
        return false;
    }
    let c = dot(a.axis, b.axis);
    let half_cos = sqrt(max(0.5 * (1.0 + c), 0.0));
    let half_sin = sqrt(max(0.5 * (1.0 - c), 0.0));
    let sine = sqrt(max(1.0 - cone * cone, 0.0));
    return half_cos * cone - half_sin * sine > smooth_cos;
}

// collide.rs `patch_pairs`.
@compute @workgroup_size(WORKGROUP)
fn patch_pairs(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = id.x;
    if p >= params.patches {
        return;
    }
    let a = patch_bound(p);
    let base = candidates_at(p);
    var count = 0u;
    // The patch's piece: its slack and its pattern neighbours'.
    let reach = params.reach;
    let cosine = reach / (reach + REST_SLACK * edge_of(patch_slot(patch_record(p).x)));
    for (var q = 0u; q < params.patches; q++) {
        let b = patch_bound(q);
        if !overlap(a.lo, a.hi, b.lo, b.hi, params.reach + closing(a, b)) {
            continue;
        }
        if (q == p || linked(p, q)) && is_smooth(a, b, q == p, cosine) {
            continue;
        }
        if count < MAX_CANDIDATES {
            collisions[base + 1u + count / 4u][count % 4u] = q;
            count += 1u;
        }
    }
    collisions[base].x = count;
}

fn candidate(base: u32, k: u32) -> u32 {
    return collisions[base + 1u + k / 4u][k % 4u];
}

// collide.rs `overlap`.
fn overlap(a0: vec3<f32>, a1: vec3<f32>, b0: vec3<f32>, b1: vec3<f32>, reach: f32) -> bool {
    let gap = max(b0 - a1, a0 - b1);
    return gap.x <= reach && gap.y <= reach && gap.z <= reach;
}

struct Box3 {
    lo: vec3<f32>,
    hi: vec3<f32>,
}

fn triangle_box(t: u32) -> Box3 {
    let at = boxes_at(t);
    return Box3(bitcast<vec3<f32>>(collisions[at].xyz), bitcast<vec3<f32>>(collisions[at + 1u].xyz));
}

struct Nearest {
    region: u32,
    v: f32,
    w: f32,
}

// collide.rs `nearest_on_triangle`.
fn nearest_on_triangle(x: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> Nearest {
    let ab = b - a;
    let ac = c - a;
    let ap = x - a;
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return Nearest(4u, 0.0, 0.0);
    }
    let bp = x - b;
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return Nearest(5u, 1.0, 0.0);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return Nearest(1u, d1 / (d1 - d3), 0.0);
    }
    let cp = x - c;
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return Nearest(6u, 0.0, 1.0);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return Nearest(3u, 0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Nearest(2u, 1.0 - w, w);
    }
    let denom = 1.0 / (va + vb + vc);
    return Nearest(0u, vb * denom, vc * denom);
}

// collide.rs `RestPoint`: a point of the cloth in its rest shape.
struct RestPoint {
    piece: u32,
    // Where it lies in the pattern, mm (a turned part mirrored over its fold).
    pattern: vec2<f32>,
    corners: vec3<u32>,
    weights: vec3<f32>,
}

// collide.rs `Scene::rest_point`.
fn rest_point(a: u32, b: u32, c: u32, s: f32, t: f32) -> RestPoint {
    let pa = pattern_of(a);
    let pb = pattern_of(b);
    let pc = pattern_of(c);
    return RestPoint(piece_of(a), pa + (pb - pa) * s + (pc - pa) * t, vec3<u32>(a, b, c), vec3<f32>(1.0 - s - t, s, t));
}

// collide.rs `Collision::seam_point`: x the rest distance to seam k (m), y the position along it
// (m); z 1 if k is near each corner with a weight, else 0.
fn seam_point(p: RestPoint, k: u32) -> vec3<f32> {
    var out = vec3<f32>(0.0);
    for (var c = 0u; c < 3u; c++) {
        let w = p.weights[c];
        if w == 0.0 {
            continue;
        }
        var found = false;
        for (var e = 0u; e < NEAR_SEAMS; e++) {
            let at = seam_at(p.corners[c], e);
            if shape[at] == k {
                out.x += w * bitcast<f32>(shape[at + 1u]);
                out.y += w * bitcast<f32>(shape[at + 2u]);
                found = true;
                break;
            }
        }
        if !found {
            return vec3<f32>(0.0);
        }
    }
    out.z = 1.0;
    return out;
}

// collide.rs `Scene::neighbours`.
fn neighbours(a: RestPoint, b: RestPoint, reach: f32) -> bool {
    if a.piece == b.piece {
        let dx = a.pattern.x - b.pattern.x;
        let dy = a.pattern.y - b.pattern.y;
        if sqrt(dx * dx + dy * dy) * 0.001 <= reach + REST_SLACK * edge_of(a.corners.x) {
            return true;
        }
    }
    // The pair's seam slack.
    let slack = SEAM_SLACK * (0.5 * (edge_of(a.corners.x) + edge_of(b.corners.x)));
    // A seam near each corner of a with a weight is near the first of them.
    var first = 2u;
    if a.weights.x != 0.0 {
        first = 0u;
    } else if a.weights.y != 0.0 {
        first = 1u;
    }
    for (var e = 0u; e < NEAR_SEAMS; e++) {
        let k = shape[seam_at(a.corners[first], e)];
        if k == NO_SEAM {
            break;
        }
        let sa = seam_point(a, k);
        if sa.z == 0.0 {
            continue;
        }
        let sb = seam_point(b, k);
        if sb.z != 0.0 && sa.x + sb.x + abs(sa.y - sb.y) <= reach + slack {
            return true;
        }
    }
    return false;
}

// collide.rs `Collision::staged`.
fn staged(a: u32, b: u32) -> bool {
    if params.stage_pairs == 0u {
        return false;
    }
    let pa = piece_of(a);
    let pb = piece_of(b);
    let one = pa | (pb << 16u);
    let other = pb | (pa << 16u);
    for (var k = 0u; k < params.stage_pairs; k++) {
        let p = shape[params.stage_pairs_at + k];
        if p == one || p == other {
            return true;
        }
    }
    return false;
}

// collide.rs `Scene::layer_side`: 1 or −1, 0 for none.
fn layer_side(a: u32, b: u32, x: vec3<f32>, n: vec3<f32>) -> f32 {
    let la = layer_of(a);
    let lb = layer_of(b);
    if la == lb || body.size.w == 0u {
        return 0.0;
    }
    let o = obstacle(x);
    if !(o.w < 0.5 * FAR) {
        return 0.0;
    }
    let c = dot(n, o.xyz);
    if !(abs(c) >= ON_BODY) {
        return 0.0;
    }
    var out = 1.0;
    if c < 0.0 {
        out = -1.0;
    }
    if la > lb {
        return out;
    }
    return -out;
}

struct Found {
    ok: bool,
    v: vec4<u32>,
    w: vec4<f32>,
    n: vec3<f32>,
    key: f32,
}

// collide.rs `Points`: two nearest points of a contact for `contact_tail`. The sides as
// `rest_point` takes them: slots (a, b, c) and weights (s, t).
struct Points {
    v: vec4<u32>,
    w: vec4<f32>,
    g: vec3<f32>,
    gg: f32,
    side_a: vec3<u32>,
    weights_a: vec2<f32>,
    side_b: vec3<u32>,
    weights_b: vec2<f32>,
    span0: vec3<f32>,
    span1: vec3<f32>,
    at: vec3<f32>,
    along_gap: bool,
    face: bool,
}

// collide.rs `within`.
fn within(gg: f32, reach: f32, margin: f32) -> bool {
    let far = reach + margin;
    return gg < far * far;
}

// collide.rs `orient`.
fn orient(n: vec3<f32>, g: vec3<f32>) -> vec3<f32> {
    if dot(n, g) < 0.0 {
        return -n;
    }
    return n;
}

// collide.rs `Scene::tail`.
fn contact_tail(c: Points, margin: f32) -> Found {
    var out: Found;
    out.ok = false;
    let reach = REACH * contact_pair(c.side_a.x, c.side_b.x).radius;
    if !within(c.gg, reach, margin) {
        return out;
    }
    // The two nearest points must not be neighbours in the cloth.
    let ra = rest_point(c.side_a.x, c.side_a.y, c.side_a.z, c.weights_a.x, c.weights_a.y);
    let rb = rest_point(c.side_b.x, c.side_b.y, c.side_b.z, c.weights_b.x, c.weights_b.y);
    if neighbours(ra, rb, reach) {
        return out;
    }
    let f0 = cross3(c.span0, c.span1);
    let ff = dot(f0, f0);
    if !(ff > 0.0) {
        return out;
    }
    let f = f0 / sqrt(ff);
    // v2 ticket 47: a staged pair does not collide yet, and after the lay only its face
    // contacts take the layers' side.
    let between = staged(c.side_a.x, c.side_b.x);
    if between && STAGING {
        return out;
    }
    var side = 0.0;
    if c.face || !between {
        side = layer_side(c.side_a.x, c.side_b.x, c.at, f);
    }
    var n: vec3<f32>;
    if side != 0.0 {
        n = f * side;
    } else if !c.along_gap {
        n = orient(f, c.g);
    } else {
        if !(c.gg > TINY) {
            return out;
        }
        n = c.g / sqrt(c.gg);
    }
    out.ok = true;
    out.v = c.v;
    out.w = c.w;
    out.n = n;
    out.key = c.gg;
    return out;
}

// collide.rs `Scene::vertex_triangle`.
fn vertex_triangle(p: u32, t: u32, margin: f32) -> Found {
    var out: Found;
    out.ok = false;
    let v = triangles[t].v;
    if p == v.x || p == v.y || p == v.z {
        return out;
    }
    let x = positions[p].xyz;
    let a = positions[v.x].xyz;
    let b = positions[v.y].xyz;
    let c = positions[v.z].xyz;
    let near = nearest_on_triangle(x, a, b, c);
    let ab = b - a;
    let ac = c - a;
    let g = x - (a + ab * near.v + ac * near.w);
    let flags = flags_of(t);
    var owned = true;
    if near.region >= 1u && near.region <= 3u {
        owned = (flags & (1u << (near.region - 1u))) != 0u;
    } else if near.region >= 4u {
        owned = (flags & (1u << (CORNER_BITS + near.region - 4u))) != 0u;
    }
    if !owned {
        return out;
    }
    let wa = 1.0 - near.v - near.w;
    return contact_tail(Points(vec4<u32>(p, v.x, v.y, v.z), vec4<f32>(1.0, -wa, -near.v, -near.w), g, dot(g, g),
        vec3<u32>(p, p, p), vec2<f32>(0.0, 0.0), v.xyz, vec2<f32>(near.v, near.w), ab, ac, x, near.region != 0u,
        near.region == 0u), margin);
}

// collide.rs `Scene::edge_edge`: the two edges in a fixed order.
fn edge_edge(ea: u32, eb: u32, fa: u32, fb: u32, margin: f32) -> Found {
    var out: Found;
    out.ok = false;
    var e = vec2<u32>(min(ea, eb), max(ea, eb));
    var f = vec2<u32>(min(fa, fb), max(fa, fb));
    if !(e.x < f.x || (e.x == f.x && e.y < f.y)) {
        let swap = e;
        e = f;
        f = swap;
    }
    if e.x == f.x || e.x == f.y || e.y == f.x || e.y == f.y {
        return out;
    }
    let p1 = positions[e.x].xyz;
    let p2 = positions[f.x].xyz;
    let d1 = positions[e.y].xyz - p1;
    let d2 = positions[f.y].xyz - p2;
    let r0 = p1 - p2;
    let a = dot(d1, d1);
    let ee = dot(d2, d2);
    let b = dot(d1, d2);
    let c = dot(d1, r0);
    let ff = dot(d2, r0);
    let denom = a * ee - b * b;
    if !(denom > PARALLEL * a * ee) {
        return out;
    }
    let s = (b * ff - c * ee) / denom;
    if !(s > EDGE_END && s < 1.0 - EDGE_END) {
        return out;
    }
    let t = (b * s + ff) / ee;
    if !(t > EDGE_END && t < 1.0 - EDGE_END) {
        return out;
    }
    let g = (p1 + d1 * s) - (p2 + d2 * t);
    return contact_tail(Points(vec4<u32>(e.x, e.y, f.x, f.y), vec4<f32>(1.0 - s, s, -(1.0 - t), -t), g, dot(g, g),
        vec3<u32>(e.x, e.y, e.x), vec2<f32>(s, 0.0), vec3<u32>(f.x, f.y, f.x), vec2<f32>(t, 0.0), d1, d2, p1 + d1 * s,
        false, false), margin);
}

// The list being made (collide.rs `Finder`), per thread of `find_contacts`.
var<private> found_count: u32;
var<private> found_keys: array<f32, MAX_CONTACTS>;
var<private> found_v: array<vec4<u32>, MAX_CONTACTS>;
var<private> found_w: array<vec4<f32>, MAX_CONTACTS>;
// xyz: the normal; w: the corner (bits).
var<private> found_n: array<vec4<u32>, MAX_CONTACTS>;

// collide.rs `Finder::before`: by the key, then by the slots.
fn before(ka: f32, a: vec4<u32>, kb: f32, b: vec4<u32>) -> bool {
    if ka != kb {
        return ka < kb;
    }
    if a.x != b.x {
        return a.x < b.x;
    }
    if a.y != b.y {
        return a.y < b.y;
    }
    if a.z != b.z {
        return a.z < b.z;
    }
    return a.w < b.w;
}

// collide.rs `Finder::add`.
fn add_found(c: Found, corner: u32) {
    let count = found_count;
    var at = count;
    while at > 0u && before(c.key, c.v, found_keys[at - 1u], found_v[at - 1u]) {
        at -= 1u;
    }
    if at >= MAX_CONTACTS {
        return;
    }
    var k = min(count, MAX_CONTACTS - 1u);
    while k > at {
        found_keys[k] = found_keys[k - 1u];
        found_v[k] = found_v[k - 1u];
        found_w[k] = found_w[k - 1u];
        found_n[k] = found_n[k - 1u];
        k -= 1u;
    }
    found_keys[at] = c.key;
    found_v[at] = c.v;
    found_w[at] = c.w;
    found_n[at] = vec4<u32>(bitcast<vec3<u32>>(c.n), corner);
    found_count = min(count + 1u, MAX_CONTACTS);
}

// The slot's triangles and edges in `find_contacts` (collide.rs `RING`).
const RING: u32 = 12u;
var<private> ring_triangles: array<vec2<u32>, RING>;
var<private> ring_triangle_lo: array<vec3<f32>, RING>;
var<private> ring_triangle_hi: array<vec3<f32>, RING>;
var<private> ring_edges: array<vec2<u32>, RING>;
var<private> ring_edge_lo: array<vec3<f32>, RING>;
var<private> ring_edge_hi: array<vec3<f32>, RING>;

// collide.rs `ContactList::measure_first`: the distance of slot i's first contact, into its list.
fn measure_first(i: u32) {
    let base = i * LIST;
    if collisions[base].x == 0u {
        return;
    }
    let v = collisions[base + 1u];
    let w = bitcast<vec4<f32>>(collisions[base + 2u]);
    let gap = weighted(positions[v.x].xyz, positions[v.y].xyz, positions[v.z].xyz, positions[v.w].xyz, w);
    collisions[base].y = bitcast<u32>(dot(bitcast<vec3<f32>>(collisions[base + 3u].xyz), gap));
}

// collide.rs `Scene::find`: the contacts of one slot where a frame starts, the nearest
// MAX_CONTACTS. The threads take the slots in the order of the patches (`patch_slot`), not of the
// colours: the threads that run together then search the same patches (on a GPU that runs a
// group of threads in step, each group waits for its slowest).
@compute @workgroup_size(WORKGROUP)
fn find_contacts(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= params.count {
        return;
    }
    let i = patch_slot(id.x);
    found_count = 0u;
    let own_patch = patch_of(i);
    let cands = candidates_at(own_patch);
    let count = collisions[cands].x;
    if ((shape[4u * i + 2u] >> 16u) & 1u) == 0u && count > 0u {
        let xi = positions[i].xyz;
        // The slot's triangles and the edges that end at it, with their boxes.
        var nt = 0u;
        var ne = 0u;
        var ring_lo = xi;
        var ring_hi = xi;
        let first = adjacency[i];
        let last = adjacency[i + 1u];
        for (var e = first; e < last; e++) {
            let entry = adjacency[e];
            if (entry >> 30u) != KIND_TRIANGLE || nt == RING {
                continue;
            }
            let corner = (entry >> 28u) & 3u;
            let t = entry & ELEMENT_MASK;
            let box = triangle_box(t);
            ring_triangles[nt] = vec2<u32>(t, corner);
            ring_triangle_lo[nt] = box.lo;
            ring_triangle_hi[nt] = box.hi;
            nt += 1u;
            ring_lo = min(ring_lo, box.lo);
            ring_hi = max(ring_hi, box.hi);
            let v = triangles[t].v;
            let flags = flags_of(t);
            for (var h = 0u; h < 2u; h++) {
                var k = corner;
                if h == 1u {
                    k = (corner + 2u) % 3u;
                }
                if (flags & (1u << k)) == 0u || ne == RING {
                    continue;
                }
                let a = v[k];
                let b = v[(k + 1u) % 3u];
                let xa = positions[a].xyz;
                let xb = positions[b].xyz;
                ring_edges[ne] = vec2<u32>(a, b);
                ring_edge_lo[ne] = min(xa, xb);
                ring_edge_hi[ne] = max(xa, xb);
                ne += 1u;
            }
        }
        let own = patch_bound(own_patch);
        for (var c = 0u; c < count; c++) {
            let q = candidate(cands, c);
            let b = patch_bound(q);
            let margin = closing(own, b);
            let reach = params.reach + margin;
            if !overlap(ring_lo, ring_hi, b.lo, b.hi, reach) {
                continue;
            }
            let record = patch_record(q);
            // As a corner of a triangle: the patch's slots near the slot's triangles.
            for (var m = record.x; m < record.y; m++) {
                let p = patch_slot(m);
                let xp = positions[p].xyz;
                if !overlap(xp, xp, ring_lo, ring_hi, reach) {
                    continue;
                }
                for (var k = 0u; k < nt; k++) {
                    if !overlap(xp, xp, ring_triangle_lo[k], ring_triangle_hi[k], reach) {
                        continue;
                    }
                    let corner = ring_triangles[k].y;
                    let found = vertex_triangle(p, ring_triangles[k].x, margin);
                    // A vertex on an edge or a corner of the triangle that is not i's: no part.
                    if found.ok && found.w[corner + 1u] != 0.0 {
                        add_found(found, corner + 1u);
                    }
                }
            }
            // The patch's triangles: as the vertex of a vertex–triangle contact, and as an end of
            // an edge–edge contact with their edges.
            for (var m = record.z; m < record.w; m++) {
                let t2 = patch_triangle(m);
                let box2 = triangle_box(t2);
                if !overlap(ring_lo, ring_hi, box2.lo, box2.hi, reach) {
                    continue;
                }
                if overlap(xi, xi, box2.lo, box2.hi, reach) {
                    let found = vertex_triangle(i, t2, margin);
                    if found.ok {
                        add_found(found, 0u);
                    }
                }
                let v2 = triangles[t2].v;
                let flags2 = flags_of(t2);
                for (var k = 0u; k < ne; k++) {
                    if !overlap(ring_edge_lo[k], ring_edge_hi[k], box2.lo, box2.hi, reach) {
                        continue;
                    }
                    for (var k2 = 0u; k2 < 3u; k2++) {
                        if (flags2 & (1u << k2)) == 0u {
                            continue;
                        }
                        let fa = v2[k2];
                        let fb = v2[(k2 + 1u) % 3u];
                        let xc = positions[fa].xyz;
                        let xd = positions[fb].xyz;
                        if !overlap(ring_edge_lo[k], ring_edge_hi[k], min(xc, xd), max(xc, xd), reach) {
                            continue;
                        }
                        let found = edge_edge(ring_edges[k].x, ring_edges[k].y, fa, fb, margin);
                        if found.ok {
                            var at = 0u;
                            if found.v.y == i {
                                at = 1u;
                            } else if found.v.z == i {
                                at = 2u;
                            } else if found.v.w == i {
                                at = 3u;
                            }
                            add_found(found, at);
                        }
                    }
                }
            }
        }
    }
    let base = i * LIST;
    collisions[base] = vec4<u32>(found_count, 0u, 0u, 0u);
    for (var k = 0u; k < found_count; k++) {
        collisions[base + 1u + 3u * k] = found_v[k];
        collisions[base + 2u + 3u * k] = bitcast<vec4<u32>>(found_w[k]);
        collisions[base + 3u + 3u * k] = found_n[k];
    }
    // The distance of the nearest contact where the frame starts (for `predict`).
    measure_first(i);
}

// The positions at the start of an iteration, for the contacts of the slots of one colour with
// each other (ticket 46, cpu.rs).
@compute @workgroup_size(WORKGROUP)
fn snapshot(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    collisions[params.snapshot_at + i] = bitcast<vec4<u32>>(positions[i]);
}

// The upper layers of the staged drape laid on their pieces (v2 ticket 47, cpu.rs `lay` and
// stage.rs `lay_at`), once, after `snapshot`: every point from the positions before the lay, and
// every velocity zeroed.
@compute @workgroup_size(WORKGROUP)
fn lay_stage(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i < params.count {
        slots[i].velocity = vec4<f32>(0.0, 0.0, 0.0, slots[i].velocity.w);
    }
    if i >= params.stage_points {
        return;
    }
    let at = params.stage_points_at + 8u * i;
    let slot = shape[at];
    let a = bitcast<vec4<f32>>(collisions[params.snapshot_at + shape[at + 1u]]).xyz;
    let b = bitcast<vec4<f32>>(collisions[params.snapshot_at + shape[at + 2u]]).xyz;
    let c = bitcast<vec4<f32>>(collisions[params.snapshot_at + shape[at + 3u]]).xyz;
    let wb = bitcast<f32>(shape[at + 4u]);
    let wc = bitcast<f32>(shape[at + 5u]);
    let lift = bitcast<f32>(shape[at + 6u]);
    let q = a + (b - a) * wb + (c - a) * wc;
    var n = cross3(b - a, c - a);
    let nn = dot(n, n);
    if nn > 0.0 {
        n = n / sqrt(nn);
    }
    if dot(n, obstacle(q).xyz) < 0.0 {
        n = -n;
    }
    positions[slot] = vec4<f32>(q + n * lift, 1.0);
}
