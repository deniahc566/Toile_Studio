// The 3D viewport: the ground (gradient background and floor grid), then lit meshes (the avatar,
// the placed pieces, the cloth), and the cloth's fit map (ticket 33). World space: metres, y up.
// Depth is reversed: 1 near, 0 far.
// Colors are linear sRGB; the render target is an *Srgb view, so the GPU encodes them.
// Keep `Frame`, `Material` and `Fit` equal to `FrameUniform`, `MaterialUniform` (viewport.rs) and
// `FitUniform` (fit_map.rs).

struct Frame {
    view_proj: mat4x4<f32>,
    inverse_view_proj: mat4x4<f32>,
    // The camera position (w unused).
    eye: vec4<f32>,
    // Unit vector toward the key light (w unused).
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
    // x: the hatch line width, y: the distance between two lines (CSS px); z: how much of the
    // lighting the map takes (0: flat colors, 1: lit like the cloth); w: unused.
    hatch: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> material: Material;
// The fit pipeline's group 1 has this in place of the material.
@group(1) @binding(1) var<uniform> fit: Fit;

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
    let shadow = 0.22 * (1.0 - smoothstep(0.08, 0.5, radius));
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
}

@vertex
fn mesh_vs(vertex: MeshIn) -> MeshOut {
    var out: MeshOut;
    out.position = frame.view_proj * vec4<f32>(vertex.position.xyz, 1.0);
    out.world = vertex.position.xyz;
    out.normal = vertex.normal.xyz;
    return out;
}

// The normal toward the viewer's side of the face (two-sided).
fn facing_normal(normal: vec3<f32>, front: bool) -> vec3<f32> {
    let n = normalize(normal);
    return select(-n, n, front);
}

// `albedo` lit by the hemisphere, the key light and a rim. `params`: x rim, y specular strength,
// z specular power.
fn lit(albedo: vec3<f32>, params: vec4<f32>, n: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let to_eye = normalize(frame.eye.xyz - world);
    let light = frame.light.xyz;
    let hemisphere = mix(frame.ground_light.rgb, frame.sky.rgb, n.y * 0.5 + 0.5);
    // A little wrap, so the shadow side is not flat.
    let diffuse = max((dot(n, light) + 0.15) / 1.15, 0.0);
    let half_vector = normalize(light + to_eye);
    let specular = pow(max(dot(n, half_vector), 0.0), params.z) * params.y;
    let rim = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0) * params.x;
    return albedo * (hemisphere + frame.key.rgb * diffuse) + frame.key.rgb * specular + frame.sky.rgb * rim;
}

@fragment
fn mesh_fs(in: MeshOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let n = facing_normal(in.normal, front);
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
}

@vertex
fn fit_vs(vertex: FitIn) -> FitOut {
    var out: FitOut;
    out.position = frame.view_proj * vec4<f32>(vertex.position.xyz, 1.0);
    out.world = vertex.position.xyz;
    out.normal = vertex.normal.xyz;
    out.strain = vertex.strain;
    return out;
}

// The color of a strain on the scale map-0 (0 %) … map-4 (`fit.scale.z`), stops evenly spaced,
// mixed in sRGB like the legend's CSS gradient.
fn fit_color(strain: f32) -> vec3<f32> {
    let t = clamp(strain / fit.scale.z, 0.0, 1.0) * 4.0;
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
    let n = facing_normal(in.normal, front);
    let albedo = fit_color(in.strain);
    // The cloth's lighting, partly: the shape reads, the colors stay near the legend's.
    var color = mix(albedo, lit(albedo, vec4<f32>(0.12, 0.03, 12.0, 0.0), n, in.world), fit.hatch.z);
    let ratio = frame.viewport.z;
    let gap = fit.hatch.y * ratio;
    let width = fit.hatch.x * ratio;
    let p = in.position.xy;
    let rising = hatch_lines((p.x + p.y) * 0.70710677, gap, width);
    let falling = hatch_lines((p.x - p.y) * 0.70710677, gap, width);
    if in.strain >= fit.scale.y {
        // Over: dense crossed lines in paper (map-0) on the dark end of the scale.
        color = mix(color, fit.colors[0].rgb, max(rising, falling) * 0.85);
    } else if in.strain >= fit.scale.x {
        // Tight: lines along one diagonal in ink (map-4).
        color = mix(color, fit.colors[4].rgb, falling * 0.8);
    }
    return vec4<f32>(color, 1.0);
}
