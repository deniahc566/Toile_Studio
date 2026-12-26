// The fit map (ticket 33): the strain of each cloth slot, in %, from the cloth's positions (the
// solver's buffer, read as it is) and each triangle's rest shape. One thread per slot; a slot
// reads its own triangles (gather, no atomics). The 3D view draws the result as a vertex
// attribute (viewport.wgsl, `fit_vs`).
// Keep it equal to the CPU reference (crates/sim/src/strain.rs): the same operations in the same
// order. Keep the structs equal to their Rust twins in fit_map.rs (a native test compares the
// sizes).

const WORKGROUP: u32 = 64u;

struct Params {
    // The slot count.
    count: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

// A triangle: the slots of its corners (w: the bits of its fabric's stretch limit in %, 0:
// none) and the inverse of its rest shape in the
// warp/weft frame (toile_sim::Triangle::dm_inv: [a, b, c, d], row by row).
struct FitTriangle {
    v: vec4<u32>,
    dm_inv: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
// vec4 per slot (w = 1), metres: the cloth's positions.
@group(0) @binding(1) var<storage, read> positions: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> triangles: array<FitTriangle>;
// `count + 1` offsets into this array, then the triangle indices of each slot.
@group(0) @binding(3) var<storage, read> adjacency: array<u32>;
// The strain of each slot, %.
@group(0) @binding(4) var<storage, read_write> strain: array<f32>;

// The strain the map shows for a triangle whose warp and weft are stretched by these ratios (1:
// the rest length), in %. Ticket 27 (nonlinear stretch) changes it here and in strain.rs.
fn map_strain(stretch_warp: f32, stretch_weft: f32) -> f32 {
    return (max(stretch_warp, stretch_weft) - 1.0) * 100.0;
}

fn triangle_strain(t: FitTriangle) -> f32 {
    let x0 = positions[t.v.x].xyz;
    let e1 = positions[t.v.y].xyz - x0;
    let e2 = positions[t.v.z].xyz - x0;
    let fw = e1 * t.dm_inv.x + e2 * t.dm_inv.z;
    let ff = e1 * t.dm_inv.y + e2 * t.dm_inv.w;
    let value = map_strain(sqrt(dot(fw, fw)), sqrt(dot(ff, ff)));
    // A knit (v2 ticket 37): the share of its stretch limit, marked by the offset.
    let limit = bitcast<f32>(t.v.w);
    if limit > 0.0 {
        return 1000.0 + value * 100.0 / limit;
    }
    return value;
}

// The weight of a triangle: its rest area (up to a factor); 0 without a rest shape.
fn triangle_weight(t: FitTriangle) -> f32 {
    let det = t.dm_inv.x * t.dm_inv.w - t.dm_inv.y * t.dm_inv.z;
    return select(0.0, 1.0 / abs(det), det != 0.0);
}

@compute @workgroup_size(WORKGROUP)
fn slot_strain(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    var sum = 0.0;
    var weight = 0.0;
    let first = adjacency[i];
    let last = adjacency[i + 1u];
    for (var e = first; e < last; e++) {
        let t = triangles[adjacency[e]];
        let w = triangle_weight(t);
        if w > 0.0 {
            sum += w * triangle_strain(t);
            weight += w;
        }
    }
    strain[i] = select(0.0, sum / weight, weight > 0.0);
}
