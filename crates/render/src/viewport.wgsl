// The 3D viewport: the ground (gradient background and floor grid), then lit meshes (the avatar,
// the placed pieces, the cloth), and the cloth's fit map (ticket 33). World space: metres, y up.
// Depth is reversed: 1 near, 0 far.
// Colors are linear sRGB; the render target is an *Srgb view, so the GPU encodes them.
// Keep `Frame`, `Material`, `Cloth` and `Fit` equal to `FrameUniform`, `MaterialUniform`,
// `ClothUniform` (viewport.rs) and `FitUniform` (fit_map.rs).

struct Frame {
    view_proj: mat4x4<f32>,
    inverse_view_proj: mat4x4<f32>,
    // The camera position (w unused).
    eye: vec4<f32>,
    // Unit vector toward the key light. w: how much darker the inside of the fabric is (a still,
    // still.rs; 0 in the view).
    light: vec4<f32>,
    // Canvas width and height in device px, device px per CSS px, grid line width in device px.
    viewport: vec4<f32>,
    background_top: vec4<f32>,
    background_bottom: vec4<f32>,
    // rgb, and the opacity of the 10 cm lines in a.
    grid: vec4<f32>,
    // rgb, and the opacity of the 1 m lines in a.
    grid_major: vec4<f32>,
    // Hemisphere light: from the sky (above) and from the floor (below).
    sky: vec4<f32>,
    ground_light: vec4<f32>,
    key: vec4<f32>,
    // A person on the ground (v2 ticket 22): x, y: where the left foot is on the floor (x, z; the
    // right one mirrors it). z: 1, else 0.
    feet: vec4<f32>,
}

struct Material {
    albedo: vec4<f32>,
    // x: rim light, y: specular strength, z: specular power, w: unused.
    params: vec4<f32>,
    // A selected piece (ticket 14): rgb the selection color, a how much (0: not selected).
    highlight: vec4<f32>,
}

// The fit map (ticket 33): the strain color scale and the hatching of the fit levels.
struct Fit {
    // map-0 … map-4 (linear sRGB): the scale from 0 % to `scale.z`.
    colors: array<vec4<f32>, 5>,
    // x: the strain where "tight" starts, y: where "over" starts, z: the strain at map-4 (%), w: unused.
    scale: vec4<f32>,
    // A knit (a value of w/2 or more is w plus its share of the stretch limit, %): x, y, z as
    // `scale`, of that share.
    knit: vec4<f32>,
    // x: the hatch line width, y: the distance between two lines (CSS px); z: how much of the
    // lighting the map takes (0: flat colors, 1: lit like the cloth); w: unused.
    hatch: vec4<f32>,
}

// The look of a piece of cloth (v2 ticket 11, look.rs): its fabric's structure and shine, and an
// image on it (a print, or a logo in the logo pass).
struct Cloth {
    // a: 1 on a piece with pressed pleats, else 0.
    albedo: vec4<f32>,
    // A selected piece: rgb the selection color, a how much (0: not selected).
    highlight: vec4<f32>,
    // x: the structure (`Weave`), y: the cell size (m), z: the relief, w: the weft's contrast.
    weave: vec4<f32>,
    // x: slub strength, y: slub length (m), z: twill direction (1 or -1), w: fuzz.
    fibre: vec4<f32>,
    // x: specular strength, y: specular power, z: sheen strength, w: sheen power.
    shine: vec4<f32>,
    // The image: s = dot(map_s, uv) + map_o.x, t = dot(map_t, uv) + map_o.y. map_o.z: 1 if there
    // is an image; map_o.w: the sheen along both thread directions (1) or the warp (0).
    map_s: vec4<f32>,
    map_t: vec4<f32>,
    map_o: vec4<f32>,
    // A quilt's cells: x their size (m), y their pattern (1 diamonds, 2 squares, 3 channels).
    quilt: vec4<f32>,
    // A part with a facing: xy . pattern > z, if w is 1.
    faced: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> material: Material;
// The fit pipeline's group 1 has this in place of the material.
@group(1) @binding(1) var<uniform> fit: Fit;
// The cloth and logo pipelines' group 1 has these in place of the material.
@group(1) @binding(2) var<uniform> cloth: Cloth;
@group(1) @binding(3) var image: texture_2d<f32>;
@group(1) @binding(4) var image_sampler: sampler;
// The stitch pipeline's group 1: the cloth above and these.
struct Stitch {
    color: vec4<f32>,
    // min x, min y, max x, max y of the segments, mm.
    bounds: vec4<f32>,
    // x: how many segments, y: half the thread's width (mm), z: a stitch, w: the gap (mm).
    params: vec4<f32>,
    // x0, y0, x1, y1 on the pattern, mm.
    segments: array<vec4<f32>, 64>,
    // The length along its line at each segment's start, mm, four to a vector.
    arcs: array<vec4<f32>, 16>,
}
@group(1) @binding(5) var<uniform> stitch: Stitch;

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((max(c, vec3<f32>(0.0)) + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

// ---------------------------------------------------------------------------------------------
// Ground: one triangle that covers the canvas, at the far plane (depth 0). Every pixel gets the
// background gradient; pixels whose view ray meets the floor (y = 0) also get the grid.

struct GroundOut {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn ground_vs(@builtin(vertex_index) index: u32) -> GroundOut {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: GroundOut;
    out.ndc = uv * 2.0 - 1.0;
    out.position = vec4<f32>(out.ndc, 0.0, 1.0);
    return out;
}

fn unproject(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
    let p = frame.inverse_view_proj * vec4<f32>(ndc, depth, 1.0);
    return p.xyz / p.w;
}

// How much of a grid line covers this pixel: lines every `step` metres, `width` device px wide,
// anti-aliased. They fade out where they are closer than about 8 px (no moiré far away).
fn grid_lines(floor: vec2<f32>, step: f32, width: f32) -> f32 {
    let cells = floor / step;
    let per_pixel = max(fwidth(cells), vec2<f32>(1.0e-6));
    let distance_px = abs(fract(cells - 0.5) - 0.5) / per_pixel;
    let line = 1.0 - clamp(distance_px - 0.5 * width + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let fade = 1.0 - smoothstep(1.0 / 16.0, 1.0 / 8.0, max(per_pixel.x, per_pixel.y));
    return max(line.x, line.y) * fade;
}

@fragment
fn ground_fs(in: GroundOut) -> @location(0) vec4<f32> {
    // The viewport-top to viewport-bottom gradient, mixed in sRGB like the CSS gradient.
    let t = clamp(in.position.y / frame.viewport.y, 0.0, 1.0);
    let top = srgb_encode(frame.background_top.rgb);
    let bottom = srgb_encode(frame.background_bottom.rgb);
    var color = srgb_decode(mix(top, bottom, t));

    // The view ray through this pixel, and where it meets the floor.
    let origin = unproject(in.ndc, 1.0);
    let direction = normalize(unproject(in.ndc, 0.5) - origin);
    let along = -origin.y / select(direction.y, -1.0e-6, abs(direction.y) < 1.0e-6);
    let hits = along > 0.0;
    let floor = select(vec2<f32>(0.0), (origin + direction * along).xz, hits);

    // Derivatives in uniform control flow: compute both levels on every pixel.
    let width = frame.viewport.w;
    let minor = grid_lines(floor, 0.1, width) * frame.grid.a;
    let major = grid_lines(floor, 1.0, width) * frame.grid_major.a;
    // The grid ends softly 4 to 6 m from the origin; a soft contact shadow under the avatar.
    let radius = length(floor);
    let extent = 1.0 - smoothstep(4.0, 6.0, radius);
    var shadow = 0.22 * (1.0 - smoothstep(0.08, 0.5, radius));
    if frame.feet.z > 0.5 {
        // A person's feet: a soft contact shadow under each.
        let left = (floor - frame.feet.xy) / vec2<f32>(0.085, 0.16);
        let right = (floor - frame.feet.xy * vec2<f32>(-1.0, 1.0)) / vec2<f32>(0.085, 0.16);
        let feet = max(exp(-dot(left, left) * 1.3), exp(-dot(right, right) * 1.3));
        shadow = min(shadow * 0.8 + 0.5 * feet, 0.7);
    }
    if hits {
        color = color * (1.0 - shadow);
        color = mix(color, frame.grid.rgb, minor * extent);
        color = mix(color, frame.grid_major.rgb, major * extent);
    }
    return vec4<f32>(color, 1.0);
}

// ---------------------------------------------------------------------------------------------
// Meshes: positions and normals as vec4 (16-byte stride), so a compute shader's storage buffer
// (array<vec4<f32>>) can be the vertex buffer as it is. Two-sided: the back of a face is lit with
// the flipped normal (cloth has two sides; the closed avatar shows only its outside).

struct MeshIn {
    @location(0) position: vec4<f32>,
    @location(1) normal: vec4<f32>,
}

struct MeshOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(7) other: vec4<f32>,
}

@vertex
fn mesh_vs(vertex: MeshIn) -> MeshOut {
    var out: MeshOut;
    out.position = frame.view_proj * vec4<f32>(vertex.position.xyz, 1.0);
    out.world = vertex.position.xyz;
    out.normal = vertex.normal.xyz;
    out.other = second_side(vertex.normal);
    return out;
}

// A vertex on a cloth's fold line has a normal for each side of it (v2 ticket 23): the second is
// packed in `normal.w` (solver.wgsl `pack_normal`; 0 is none). Returns it, and 1 if there is one.
fn second_side(normal: vec4<f32>) -> vec4<f32> {
    if normal.w < 0.5 {
        return vec4<f32>(normal.xyz, 0.0);
    }
    let k = normal.w - 1.0;
    let u = floor(k / 4096.0);
    let p = vec2<f32>(u, k - u * 4096.0) / 4095.0 * 2.0 - 1.0;
    var n = vec3<f32>(p, 1.0 - abs(p.x) - abs(p.y));
    if n.z < 0.0 {
        let q = (1.0 - abs(n.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0));
        n = vec3<f32>(q, n.z);
    }
    return vec4<f32>(normalize(n), 1.0);
}

// The normal toward the viewer's side of the face (two-sided). In a triangle at a fold line the
// vertex normals of the two sides come in `normal` and `other`: the one nearer the face's own
// (`world`: the fragment's place) is this triangle's.
fn facing_normal(normal: vec3<f32>, other: vec4<f32>, front: bool, world: vec3<f32>) -> vec3<f32> {
    // Derivatives in uniform control flow.
    let face = cross(dpdx(world), dpdy(world));
    var m = normal;
    if other.w > 0.0 {
        // The face's normal as the triangle's corners turn (toward its front side).
        let seen = select(-face, face, dot(face, frame.eye.xyz - world) >= 0.0);
        let wound = select(-seen, seen, front);
        if dot(safe_unit(other.xyz), wound) > dot(safe_unit(normal), wound) {
            m = other.xyz;
        }
    }
    let n = normalize(m);
    return select(-n, n, front);
}

// `albedo` lit by the hemisphere, the key light and a rim. `params`: x rim, y specular strength,
// z specular power.
fn lit(albedo: vec3<f32>, params: vec4<f32>, n: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let to_eye = normalize(frame.eye.xyz - world);
    let light = frame.light.xyz;
    sample_light(world, n);
    let hemisphere = ambient(n);
    // A little wrap, so the shadow side is not flat.
    let diffuse = max((dot(n, light) + 0.15) / 1.15, 0.0) * key_visibility();
    let half_vector = normalize(light + to_eye);
    let specular = pow(max(dot(n, half_vector), 0.0), params.z) * params.y * key_visibility();
    let rim = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0) * params.x;
    return albedo * (hemisphere + frame.key.rgb * diffuse) + frame.key.rgb * specular + frame.sky.rgb * rim;
}

@fragment
fn mesh_fs(in: MeshOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let n = facing_normal(in.normal, in.other, front, in.world);
    var color = lit(material.albedo.rgb, material.params, n, in.world);
    // Selection: the selection color at the silhouette, a light tint elsewhere.
    let to_eye = normalize(frame.eye.xyz - in.world);
    let edge = pow(1.0 - abs(dot(n, to_eye)), 2.0);
    color = mix(color, material.highlight.rgb, material.highlight.a * (0.18 + 0.82 * edge));
    return vec4<f32>(color, 1.0);
}

// ---------------------------------------------------------------------------------------------
// The fit map (ticket 33): the cloth in the color of its strain (one value per vertex, computed
// in fit_map.wgsl from the same positions), with the hatching of the fit levels over it, so the
// levels do not depend on color alone: "tight" has lines along one diagonal, "over" lines along
// both. The hatching is in screen pixels, as in the legend (MapLegend).

struct FitIn {
    @location(0) position: vec4<f32>,
    @location(1) normal: vec4<f32>,
    // The strain at this vertex, %.
    @location(2) strain: f32,
}

struct FitOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) strain: f32,
    @location(7) other: vec4<f32>,
}

@vertex
fn fit_vs(vertex: FitIn) -> FitOut {
    var out: FitOut;
    out.position = frame.view_proj * vec4<f32>(vertex.position.xyz, 1.0);
    out.world = vertex.position.xyz;
    out.normal = vertex.normal.xyz;
    out.other = second_side(vertex.normal);
    out.strain = vertex.strain;
    return out;
}

// The color of a strain on the scale map-0 (0 %) … map-4 (`fit.scale.z`), stops evenly spaced,
// mixed in sRGB like the legend's CSS gradient.
fn fit_color(strain: f32, max_value: f32) -> vec3<f32> {
    let t = clamp(strain / max_value, 0.0, 1.0) * 4.0;
    let i = min(u32(floor(t)), 3u);
    let f = t - f32(i);
    let low = srgb_encode(fit.colors[i].rgb);
    let high = srgb_encode(fit.colors[i + 1u].rgb);
    return srgb_decode(mix(low, high, f));
}

// How much of a hatch line covers this pixel: lines across `along` (device px), `gap` apart and
// `width` wide, anti-aliased.
fn hatch_lines(along: f32, gap: f32, width: f32) -> f32 {
    let distance = abs(fract(along / gap + 0.5) - 0.5) * gap;
    return clamp(0.5 * width - distance + 0.5, 0.0, 1.0);
}

@fragment
fn fit_fs(in: FitOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let n = facing_normal(in.normal, in.other, front, in.world);
    // A knit is judged by its own stretch limit (v2 ticket 37).
    let is_knit = in.strain >= 0.5 * fit.knit.w;
    let value = select(in.strain, in.strain - fit.knit.w, is_knit);
    let limits = select(fit.scale.xyz, fit.knit.xyz, is_knit);
    let albedo = fit_color(value, limits.z);
    // The cloth's lighting, partly: the shape reads, the colors stay near the legend's.
    var color = mix(albedo, lit(albedo, vec4<f32>(0.12, 0.03, 12.0, 0.0), n, in.world), fit.hatch.z);
    let ratio = frame.viewport.z;
    let gap = fit.hatch.y * ratio;
    let width = fit.hatch.x * ratio;
    let p = in.position.xy;
    let rising = hatch_lines((p.x + p.y) * 0.70710677, gap, width);
    let falling = hatch_lines((p.x - p.y) * 0.70710677, gap, width);
    if value >= limits.y {
        // Over: dense crossed lines in paper (map-0) on the dark end of the scale.
        color = mix(color, fit.colors[0].rgb, max(rising, falling) * 0.85);
    } else if value >= limits.x {
        // Tight: lines along one diagonal in ink (map-4).
        color = mix(color, fit.colors[4].rgb, falling * 0.8);
    }
    return vec4<f32>(color, 1.0);
}

// ---------------------------------------------------------------------------------------------
// Cloth with its look (v2 ticket 11): the placed pieces and the simulated cloth. A third vertex
// buffer has each vertex's UV: x, y the fabric's grain coordinates (m: along the weft, along the
// warp; on the mirrored half of a folded piece, those of its mirror image), z, w the pattern
// position (mm). The structure is procedural (no texture); a print or a logo is a texture. The
// logo pass draws the same triangles again with the same vertex shader (invariant position) and
// depth test GreaterEqual, blended over the cloth.

struct ClothIn {
    @location(0) position: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec4<f32>,
}

struct ClothOut {
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec4<f32>,
    @location(7) other: vec4<f32>,
}

@vertex
fn cloth_vs(vertex: ClothIn) -> ClothOut {
    var out: ClothOut;
    out.position = frame.view_proj * vec4<f32>(vertex.position.xyz, 1.0);
    out.world = vertex.position.xyz;
    out.normal = vertex.normal.xyz;
    out.other = second_side(vertex.normal);
    out.uv = vertex.uv;
    return out;
}

fn hash(p: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(p.x) * 0x8da6b343u) ^ (bitcast<u32>(p.y) * 0xd8163841u);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h & 0xffffu) / 65535.0;
}

// Smooth value noise in [0, 1].
fn noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<i32>(1, 0));
    let c = hash(i + vec2<i32>(0, 1));
    let d = hash(i + vec2<i32>(1, 1));
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

// A thread's round profile across `x` (0 to 1 over the cell): 1 in the middle, 0 at the edges.
fn profile(x: f32) -> f32 {
    let d = 2.0 * x - 1.0;
    return sqrt(max(1.0 - d * d, 0.0));
}

// A woven cell where the warp is on top (`warp_up`): the height and how much weft shows (-0.5
// to 0.5 about the structure's average).
fn woven(f: vec2<f32>, warp_up: bool, weft_share: f32) -> vec2<f32> {
    let warp = profile(f.x);
    let weft = profile(f.y);
    let h = select(weft, warp, warp_up);
    let w = select(1.0, 0.0, warp_up) - weft_share;
    return vec2<f32>(h - 0.5, w);
}

// The structure at `p` (in cells; x along the weft, y along the warp): (height, weft) about 0.
fn weave_at(kind: u32, p: vec2<f32>, twill: f32) -> vec2<f32> {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    switch kind {
        case 1u: {
            return woven(f, ((cell.x + cell.y) & 1) == 0, 0.5);
        }
        case 2u: {
            // 2/1 twill: the warp on top two cells of three, the diagonal one step per row.
            let phase = cell.x + select(-cell.y, cell.y, twill > 0.0);
            return woven(f, ((phase % 3) + 3) % 3 != 0, 1.0 / 3.0);
        }
        case 3u: {
            // 5-end satin: long warp floats, the weft on top one cell of five.
            let phase = cell.x * 2 + cell.y;
            let up = ((phase % 5) + 5) % 5 != 0;
            let warp = select(profile(f.y), 0.85 + 0.15 * profile(f.x), up);
            return vec2<f32>(warp - 0.5, select(1.0, 0.0, up) - 0.2);
        }
        case 4u, 5u: {
            // Knit: columns (wales) of V-shaped loops; each column has two legs.
            let x = f.x * 2.0 - 1.0;
            let leg = fract(p.y + abs(x) * 0.55);
            var h = profile(leg) * profile(abs(x));
            if kind == 5u && (cell.x & 1) == 1 {
                h = h * 0.35;
            }
            return vec2<f32>(h - 0.4, 0.0);
        }
        case 6u: {
            let n = noise(p * 1.7) * 0.6 + noise(p * 4.3) * 0.4;
            return vec2<f32>(n - 0.5, 0.0);
        }
        case 7u: {
            // Basket: pairs of threads.
            let pair = vec2<i32>(floor(p * 0.5));
            let f2 = fract(p);
            return woven(f2, ((pair.x + pair.y) & 1) == 0, 0.5);
        }
        case 8u: {
            // Piqué: raised diamonds.
            let d = abs(f.x - 0.5) + abs(f.y - 0.5);
            return vec2<f32>(profile(clamp(d * 1.4, 0.0, 1.0)) - 0.5, 0.0);
        }
        case 9u: {
            // Corduroy: cords along the warp, a fine pile noise on them.
            let cord = profile(f.x);
            return vec2<f32>(cord - 0.6 + 0.15 * noise(p * vec2<f32>(6.0, 1.5)), 0.5 - cord);
        }
        case 10u: {
            let n = noise(p) * 0.5 + noise(p * 2.7) * 0.3 + noise(p * 7.1) * 0.2;
            return vec2<f32>(n - 0.5, 0.0);
        }
        default: {
            return vec2<f32>(0.0);
        }
    }
}

// The warp and the weft in the world, not yet of unit length, from the UV's derivatives on the
// screen and `r1`, `r2` (the position's derivatives crossed with the normal).
fn warp_and_weft(r1: vec3<f32>, r2: vec3<f32>, duv_x: vec2<f32>, duv_y: vec2<f32>) -> mat2x3<f32> {
    return mat2x3<f32>(r1 * duv_x.y + r2 * duv_y.y, r1 * duv_x.x + r2 * duv_y.x);
}

fn unit_or(v: vec3<f32>, other: vec3<f32>) -> vec3<f32> {
    return select(other, normalize(v), dot(v, v) > 1.0e-30);
}

// In a still, the back of a triangle is the inside of the garment (pieces are counterclockwise
// seen from outside): how much darker it is.
fn inside_shade(front: bool) -> f32 {
    return select(frame.light.w, 0.0, front);
}

// The same for a fragment at `uv` (zw: its place on the pattern): on a part with a facing (a
// lapel turned over) the back is a right side too.
fn cloth_inside(front: bool, uv: vec4<f32>) -> f32 {
    let faced = cloth.faced.w > 0.5 && dot(cloth.faced.xy, uv.zw) > cloth.faced.z;
    return inside_shade(front || faced);
}

// A selected piece: the selection color at the silhouette, a light tint elsewhere.
fn selection_tint(color: vec3<f32>, n0: vec3<f32>, to_eye: vec3<f32>) -> vec3<f32> {
    let edge = pow(1.0 - abs(dot(n0, to_eye)), 2.0);
    return mix(color, cloth.highlight.rgb, cloth.highlight.a * (0.18 + 0.82 * edge));
}

// A cloth fragment lit: the fabric's color with its structure, or `image_color` over it (a
// print's or a logo's color, its alpha how much).
fn cloth_light(in: ClothOut, front: bool, image_color: vec4<f32>) -> vec3<f32> {
    let n0 = facing_normal(in.normal, in.other, front, in.world);
    let kind = u32(cloth.weave.x + 0.5);
    let period = max(cloth.weave.y, 1.0e-5);
    let cells = in.uv.xy / period;
    // The structure at the middles of the pixel's four sides: their mean is the pixel's (a small
    // box filter), their differences the slope across it, sharp to one pixel. (The derivatives of
    // the height at the pixel's middle are one for 2 × 2 pixels: cells of 3 to 6 px broke up into
    // moiré, in the 2048 px images of v2 ticket 10 above all.)
    let cells_x = dpdx(cells);
    let cells_y = dpdy(cells);
    let left = weave_at(kind, cells - 0.5 * cells_x, cloth.fibre.z);
    let right = weave_at(kind, cells + 0.5 * cells_x, cloth.fibre.z);
    let up = weave_at(kind, cells - 0.5 * cells_y, cloth.fibre.z);
    let down = weave_at(kind, cells + 0.5 * cells_y, cloth.fibre.z);
    // Fade it where a cell is smaller than about 2 px.
    let per_pixel = max(length(fwidth(cells)), 1.0e-6);
    let fade = 1.0 - smoothstep(0.3, 0.6, per_pixel);
    let pattern = 0.25 * (left + right + up + down) * fade;
    // The relief in metres: its screen derivatives (surface gradient bump mapping).
    let relief = cloth.weave.z * period * 0.5 * fade;
    let dp_x = dpdx(in.world);
    let dp_y = dpdy(in.world);
    let dh_x = (right.x - left.x) * relief;
    let dh_y = (down.x - up.x) * relief;
    let r1 = cross(dp_y, n0);
    let r2 = cross(n0, dp_x);
    let det = dot(dp_x, r1);
    let gradient = sign(det) * (dh_x * r1 + dh_y * r2);
    let bumped = abs(det) * n0 - gradient;
    let n = select(n0, normalize(bumped), dot(bumped, bumped) > 1.0e-20 && abs(det) > 1.0e-20);
    // The warp direction in the world (from the UV's derivatives), for the sheen.
    let duv_x = dpdx(in.uv.xy);
    let duv_y = dpdy(in.uv.xy);
    let threads = warp_and_weft(r1, r2, duv_x, duv_y);
    let warp = unit_or(threads[0], vec3<f32>(0.0, 1.0, 0.0));
    let weft = unit_or(threads[1], vec3<f32>(1.0, 0.0, 0.0));
    // Slubs: streaks along the warp; mottle for a brushed fabric.
    let slub_length = max(cloth.fibre.y, 1.0e-4);
    let slub = noise(vec2<f32>(in.uv.x / (slub_length * 0.08), in.uv.y / slub_length)) - 0.5;
    // The inside (a still): darker, and its image faint.
    let inside = cloth_inside(front, in.uv);
    // In a slot between the layers of a pleat the cloth beside it throws light back: a soft line
    // in a still, not a black one.
    bounce = cloth.albedo.a;
    // The fabric's color: lighter where the weft is on top, slubs.
    var fabric = cloth.albedo.rgb * max(1.0 + cloth.weave.w * pattern.y * 1.6 + cloth.fibre.x * slub, 0.0);
    fabric = mix(fabric, vec3<f32>(0.9), clamp(cloth.weave.w * (pattern.y + 0.5) * 0.35 * fade, 0.0, 1.0) * step(0.2, cloth.weave.w));
    let image_share = image_color.a * select(1.0, 0.3, inside > 0.0);
    let albedo = mix(fabric, image_color.rgb * max(1.0 + cloth.fibre.x * slub * 0.5, 0.0), image_share);
    // Light: the hemisphere, the key light, the specular light and the sheen along the threads.
    let to_eye = normalize(frame.eye.xyz - in.world);
    let light = frame.light.xyz;
    sample_light(in.world, n);
    // The inside of a garment, seen through an armhole, has the light that the cloth throws back.
    let hemisphere = max(ambient(n), least_light(inside));
    let diffuse = max((dot(n, light) + 0.15) / 1.15, 0.0) * key_visibility();
    let half_vector = normalize(light + to_eye);
    let specular = pow(max(dot(n, half_vector), 0.0), max(cloth.shine.y, 1.0)) * cloth.shine.x * key_visibility();
    // Kajiya-Kay: light along a thread of direction t.
    let along_warp = dot(warp, half_vector);
    let along_weft = dot(weft, half_vector);
    let sheen_warp = pow(sqrt(max(1.0 - along_warp * along_warp, 0.0)), cloth.shine.w);
    let sheen_weft = pow(sqrt(max(1.0 - along_weft * along_weft, 0.0)), cloth.shine.w);
    let sheen_mix = mix(sheen_warp, 0.5 * (sheen_warp + sheen_weft), cloth.map_o.w);
    let sheen = sheen_mix * cloth.shine.z * diffuse;
    let facing = max(dot(n, to_eye), 0.0);
    let rim = pow(1.0 - facing, 3.0) * 0.12;
    let fuzz = pow(1.0 - facing, 2.0) * cloth.fibre.w;
    let body = albedo * (hemisphere + frame.key.rgb * diffuse);
    let shine = frame.key.rgb * (specular + sheen * mix(vec3<f32>(1.0), albedo * 2.0, 0.5));
    var color = gloss_light(body, shine, n, to_eye, albedo, cloth.shine) + frame.sky.rgb * rim + mix(albedo, vec3<f32>(1.0), 0.35) * fuzz * (hemisphere + frame.key.rgb * 0.5);
    color = selection_tint(color, n0, to_eye);
    return color * (1.0 - inside);
}

fn image_coordinates(uv: vec4<f32>) -> vec2<f32> {
    return vec2<f32>(dot(cloth.map_s, uv) + cloth.map_o.x, dot(cloth.map_t, uv) + cloth.map_o.y);
}

@fragment
fn cloth_fs(in: ClothOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Sample first (uniform control flow), then mix by whether there is a print.
    let print = textureSample(image, image_sampler, image_coordinates(in.uv));
    let color = cloth_light(in, front, vec4<f32>(print.rgb, print.a * cloth.map_o.z));
    return vec4<f32>(color, 1.0);
}

@fragment
fn logo_fs(in: ClothOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let st = image_coordinates(in.uv);
    let logo = textureSample(image, image_sampler, st);
    let inside = all(st >= vec2<f32>(0.0)) && all(st <= vec2<f32>(1.0));
    // A logo does not show through to the inside (a still).
    let shown = inside && (front || frame.light.w <= 0.0);
    let alpha = select(0.0, logo.a * cloth.map_o.z, shown);
    let color = cloth_light(in, front, vec4<f32>(logo.rgb, 1.0));
    // Premultiplied alpha.
    return vec4<f32>(color * alpha, alpha);
}

// ---------------------------------------------------------------------------------------------
// Buttons and zippers (v2 ticket 17, trim.rs): instances of small shapes, each on an anchor of
// the cloth: the three corners of a triangle (copied from the cloth's positions before the pass),
// barycentric weights and the change of them along and across the trim. The same math as
// `Anchor::frame` and `Shape::vertex` (trim.rs). Kinds: 0 button, 1 metal, 2 tape, 3 invisible.

struct TrimIn {
    // Local position (see `Shape`) and part; local normal.
    @location(0) local: vec4<f32>,
    @location(1) normal: vec4<f32>,
    // The corners of the first and of the second anchor.
    @location(2) a0: vec4<f32>,
    @location(3) a1: vec4<f32>,
    @location(4) a2: vec4<f32>,
    @location(5) b0: vec4<f32>,
    @location(6) b1: vec4<f32>,
    @location(7) b2: vec4<f32>,
    // weights of A, sign of A.
    @location(8) s0: vec4<f32>,
    // along of A, size (m).
    @location(9) s1: vec4<f32>,
    // across of A, arc length at A (mm).
    @location(10) s2: vec4<f32>,
    // weights of B, sign of B.
    @location(11) s3: vec4<f32>,
    // across of B, arc length at B (mm).
    @location(12) s4: vec4<f32>,
    // color, kind.
    @location(13) s5: vec4<f32>,
}

struct TrimOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Local x, y, arc length (mm), part.
    @location(2) local: vec4<f32>,
    // Color, kind.
    @location(3) color: vec4<f32>,
    // The width of the tape, mm.
    @location(4) width: f32,
}

fn safe_unit(v: vec3<f32>) -> vec3<f32> {
    return v / max(length(v), 1.0e-9);
}

@vertex
fn trim_vs(v: TrimIn) -> TrimOut {
    let kind = v.s5.w;
    let tape = kind > 1.5;
    // A tape: its second end is on the second anchor.
    let second = tape && v.local.y > 0.5;
    let p0 = select(v.a0.xyz, v.b0.xyz, second);
    let p1 = select(v.a1.xyz, v.b1.xyz, second);
    let p2 = select(v.a2.xyz, v.b2.xyz, second);
    let w = select(v.s0, v.s3, second);
    let across_change = select(v.s2.xyz, v.s4.xyz, second);
    let point = p0 * w.x + p1 * w.y + p2 * w.z;
    let n = safe_unit(cross(p1 - p0, p2 - p0)) * w.w;
    var y = p0 * v.s1.x + p1 * v.s1.y + p2 * v.s1.z;
    y = safe_unit(y - n * dot(y, n));
    var x = p0 * across_change.x + p1 * across_change.y + p2 * across_change.z;
    x = x - n * dot(x, n);
    x = safe_unit(x - y * dot(x, y));

    let size = v.s1.w;
    var world: vec3<f32>;
    var normal: vec3<f32>;
    if tape {
        // TAPE_LIFT
        world = point + n * 0.0012 + x * (v.local.x * size);
        normal = n;
    } else {
        // BUTTON_LIFT, SLIDER_LIFT
        let lift = select(0.002, 0.0008, kind < 0.5);
        world = point + n * lift + (x * v.local.x + y * v.local.y + n * v.local.z) * size;
        normal = x * v.normal.x + y * v.normal.y + n * v.normal.z;
    }
    var out: TrimOut;
    out.position = frame.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normal;
    out.local = vec4<f32>(v.local.x, v.local.y, select(v.s2.w, v.s4.w, second), v.local.w);
    out.color = v.s5;
    out.width = size * 1000.0;
    return out;
}

// 1 inside (d < 0), 0 outside, with a soft edge of one pixel (`soft`).
fn inside(d: f32, soft: f32) -> f32 {
    return clamp(0.5 - d / max(soft, 1.0e-6), 0.0, 1.0);
}

@fragment
fn trim_fs(in: TrimOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let kind = in.color.w;
    // Derivatives in uniform control flow.
    let soft = fwidth(in.local.x) + fwidth(in.local.y);
    let soft_arc = fwidth(in.local.z);
    let soft_mm = fwidth(in.local.x * in.width);
    var albedo = in.color.rgb;
    var params = vec4<f32>(0.1, 0.3, 40.0, 0.0);
    let n = safe_unit(in.normal);
    let to_eye = safe_unit(frame.eye.xyz - in.world);
    let toward = select(-n, n, dot(n, to_eye) >= 0.0);
    if kind < 0.5 {
        if in.local.w > 0.5 {
            // Four holes and the thread across them, which fade when the button is small.
            let q = abs(in.local.xy);
            let detail = 1.0 - smoothstep(0.04, 0.12, soft);
            let hole = inside(length(q - vec2<f32>(0.11, 0.11)) - 0.065, soft);
            let along_cross = abs(q.x - q.y) * 0.7071;
            let thread = inside(max(along_cross - 0.028, max(q.x, q.y) - 0.11), soft);
            let light = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
            let thread_color = select(albedo * 2.2 + 0.08, albedo * 0.55, light > 0.18);
            albedo = mix(albedo, albedo * 0.3, hole * detail);
            albedo = mix(albedo, thread_color, thread * detail);
        }
        params = vec4<f32>(0.12, 0.45, 50.0, 0.0);
    } else if kind < 1.5 {
        params = vec4<f32>(0.1, 0.7, 30.0, 0.0);
    } else {
        let mm = in.local.x * in.width;
        if kind < 2.5 {
            // Teeth of 2 mm along the zipper's line, 2.2 mm wide on each side of it. Where the
            // teeth are less than a few pixels long, their average.
            let t = fract(in.local.z / 2.0);
            let sharp = select(0.0, 1.0, t < 0.62);
            let fade = smoothstep(0.35, 1.1, soft_arc);
            let teeth = mix(sharp, 0.62, fade);
            let metal = mix(vec3<f32>(0.09), vec3<f32>(0.5), teeth);
            let is_teeth = inside(mm - 2.2, soft_mm);
            albedo = mix(albedo, metal, is_teeth);
            // The stitch line of the tape.
            let stitch = inside(abs(mm - 5.4) - 0.25, soft_mm);
            albedo = mix(albedo, albedo * 0.6, stitch * (1.0 - smoothstep(0.3, 1.2, soft_mm)));
        } else {
            // An invisible zipper: a fold of the fabric at the line.
            albedo = mix(albedo, albedo * 0.45, inside(mm - 0.35, soft_mm));
        }
        params = vec4<f32>(0.14, 0.08, 16.0, 0.0);
    }
    return vec4<f32>(lit(albedo, params, toward, in.world), 1.0);
}

// Topstitch (v2 ticket 17): the pixel's distance to the thread lines, measured on the pattern, so
// the lines are sharp at any scale. A thread thinner than a pixel is drawn one pixel wide and
// fainter; dashes smaller than a few pixels turn into their average.
@fragment
fn stitch_fs(in: ClothOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let p = in.uv.zw;
    // Derivatives in uniform control flow: the size of a pixel on the pattern, mm.
    let pixel = max(0.7 * length(fwidth(p)), 1.0e-4);
    let half = stitch.params.y;
    let width = max(half, 0.5 * pixel);
    let margin = width + pixel;
    if any(p < stitch.bounds.xy - vec2<f32>(margin)) || any(p > stitch.bounds.zw + vec2<f32>(margin)) {
        discard;
    }
    var nearest = 1.0e9;
    var arc = 0.0;
    let count = u32(stitch.params.x);
    for (var i = 0u; i < count; i++) {
        let s = stitch.segments[i];
        let d = s.zw - s.xy;
        let t = clamp(dot(p - s.xy, d) / max(dot(d, d), 1.0e-9), 0.0, 1.0);
        let distance = length(p - s.xy - d * t);
        if distance < nearest {
            nearest = distance;
            arc = stitch.arcs[i / 4u][i % 4u] + t * length(d);
        }
    }
    // A gap below 0: not thread but a soft shade, gone half a width from the line.
    if stitch.params.w < 0.0 {
        // Darker on dark cloth, where the same share of black shows less.
        let light = dot(cloth.albedo.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        let strength = stitch.color.a * mix(1.8, 1.0, smoothstep(0.05, 0.5, light));
        let shade = strength * (1.0 - smoothstep(0.0, half, nearest));
        if shade <= 0.0 {
            discard;
        }
        return vec4<f32>(0.0, 0.0, 0.0, shade);
    }
    let line = clamp((width - nearest) / pixel + 0.5, 0.0, 1.0) * clamp(half / width, 0.45, 1.0);
    let period = stitch.params.z + stitch.params.w;
    let at = fract(arc / period) * period;
    let dash = clamp(min(at, stitch.params.z - at) / pixel + 0.5, 0.0, 1.0);
    let average = stitch.params.z / period;
    let dashes = mix(dash, average, smoothstep(0.25, 0.8, pixel / period));
    let alpha = line * dashes * stitch.color.a;
    if alpha <= 0.0 {
        discard;
    }
    // The cloth's light only where there is thread (`discard` keeps helper pixels, so its
    // derivatives are still good): a pass over the whole piece would cost as much as the piece.
    let color = cloth_light(in, front, vec4<f32>(stitch.color.rgb, 1.0));
    // Premultiplied alpha.
    return vec4<f32>(color * alpha, alpha);
}
