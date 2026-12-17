// The cloth solver on the GPU (ticket 13): Vertex Block Descent, one dispatch per colour.
// Keep it equal to the CPU reference (cpu.rs, energy.rs): the same operations in the same order,
// so the two agree to rounding. Keep the structs equal to their Rust twins in gpu.rs and
// setup.rs (a native test compares the sizes).
//
// Every buffer is declared once here; each entry point's bind group layout (gpu.rs) has only the
// bindings it uses. Storage buffers per entry point (WebGPU's default limit is 8 per stage):
// predict 4, solve 7, update 2, sew 2, normals 4, motion 3. The body's field is a texture
// (ticket 15).

struct Params {
    // xyz: the gravity drop of one step, g h² (m); w: h (s).
    gravity: vec4<f32>,
    // The slot count.
    count: u32,
    // How much of its velocity a vertex keeps over one step, times h: (1 − air drag h) h.
    keep_h: f32,
    // The seam spring count (ticket 16).
    springs: u32,
    _pad: u32,
    // The seams' numbers (sew.rs `seam_ramp`): the growth of one step, the closed gap (m), the
    // closing speed in one step (m), the damping per metre of gap 1 / (SEAM_TOP_SPEED h) (1/m).
    seam: vec4<f32>,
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
    // xyz: m/s.
    velocity: vec4<f32>,
    // xyz: the position at the start of the step.
    previous: vec4<f32>,
    // xyz: the inertia target y of the step; w: m / h², or −1 for a pinned slot.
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

// One reading of the cloth's motion: x Σ m |v|², y Σ m, z max |v|², w the slot count.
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
    _pad: f32,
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
// The distance outside the body's grid (body.rs `FAR`).
const FAR: f32 = 1.0e9;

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
// Written by the CPU when the pointer moves (gpu.rs `set_drag`).
@group(0) @binding(16) var<uniform> drag: Drag;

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
    let dx = x - previous;
    let u = dx - n * dot(n, dx);
    let slip = sqrt(dot(u, u));
    var weight: f32;
    if slip < epsilon {
        weight = (2.0 - slip / epsilon) / epsilon;
    } else {
        weight = 1.0 / slip;
    }
    let cf = c.friction * lambda * weight;
    out.force = out.force - u * cf;
    out.hessian = out.hessian + (diagonal(cf) - outer(n, n * cf));
    return out;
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
    let s00 = kw * (0.5 * (dot(fw, fw) - 1.0));
    let s11 = kf * (0.5 * (dot(ff, ff) - 1.0));
    let s01 = ks * dot(fw, ff);
    var out: Block;
    out.gradient = fw * (s00 * g0 + s01 * g1) + ff * (s01 * g0 + s11 * g1);
    let q = fw * g1 + ff * g0;
    let stress = max(s00 * g0 * g0 + 2.0 * s01 * g0 * g1 + s11 * g1 * g1, 0.0);
    out.hessian = outer(fw, fw * (kw * g0 * g0)) + outer(ff, ff * (kf * g1 * g1)) + outer(q, q * ks)
        + diagonal(stress);
    return out;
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
// 3. Update: the velocities (cpu.rs, step 3).

@compute @workgroup_size(WORKGROUP)
fn update(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    var v = vec3<f32>(0.0);
    if slots[i].inertia.w >= 0.0 {
        v = (positions[i].xyz - slots[i].previous.xyz) / params.gravity.w;
    }
    slots[i].velocity = vec4<f32>(v, 0.0);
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

@compute @workgroup_size(WORKGROUP)
fn vertex_normals(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    var n = vec3<f32>(0.0);
    let first = adjacency[i];
    let last = adjacency[i + 1u];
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
// Motion: Σ m |v|², Σ m and max |v|² in one workgroup (read back a few times a second to stop
// the simulation at rest).

var<workgroup> energy_sum: array<f32, MOTION_WORKGROUP>;
var<workgroup> mass_sum: array<f32, MOTION_WORKGROUP>;
var<workgroup> fastest: array<f32, MOTION_WORKGROUP>;

@compute @workgroup_size(MOTION_WORKGROUP)
fn measure_motion(@builtin(local_invocation_index) t: u32) {
    var e = 0.0;
    var m = 0.0;
    var f = 0.0;
    for (var i = t; i < params.count; i += MOTION_WORKGROUP) {
        let mass = vertices[i].x;
        let v = slots[i].velocity.xyz;
        let s = dot(v, v);
        e += mass * s;
        m += mass;
        f = max(f, s);
    }
    energy_sum[t] = e;
    mass_sum[t] = m;
    fastest[t] = f;
    workgroupBarrier();
    for (var stride = MOTION_WORKGROUP / 2u; stride > 0u; stride /= 2u) {
        if t < stride {
            energy_sum[t] += energy_sum[t + stride];
            mass_sum[t] += mass_sum[t + stride];
            fastest[t] = max(fastest[t], fastest[t + stride]);
        }
        workgroupBarrier();
    }
    if t == 0u {
        motion[0] = vec4<f32>(energy_sum[0], mass_sum[0], fastest[0], f32(params.count));
    }
}
