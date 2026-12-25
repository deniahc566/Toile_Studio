// The studio of a final picture (studio.rs): the same surfaces as the 3D view, one sample of the
// light at a time. Each pass has one direction of the key light (a soft box: a direction in a cone)
// and one direction of the light from all around, each with its shadow map, and the camera moved by
// a part of a pixel. The mean of the passes has soft shadows, darkening where cloth lies on cloth or
// on skin, and smooth edges.

struct Studio {
    // World to the shadow maps of this pass's two directions.
    key_proj: mat4x4<f32>,
    sky_proj: mat4x4<f32>,
    // World to the map of what stands on the floor, seen from above.
    top_proj: mat4x4<f32>,
    // The direction of this pass's light from around; w: unused.
    sky_dir: vec4<f32>,
    // The key light of this pass: the direction toward it, and its color.
    key_dir: vec4<f32>,
    key: vec4<f32>,
    // The light around: the sky, the floor's light, a panel at one side and one behind (direction,
    // strength).
    sky: vec4<f32>,
    floor: vec4<f32>,
    fill: vec4<f32>,
    rim: vec4<f32>,
    // x: the alpha under which hair is cut in this pass, y: depth bias, z: normal offset (m),
    // w: 1 if there is a floor under the figure.
    params: vec4<f32>,
}

@group(2) @binding(0) var<uniform> studio: Studio;
@group(2) @binding(1) var key_map: texture_depth_2d;
@group(2) @binding(2) var sky_map: texture_depth_2d;
@group(2) @binding(3) var shadow_sampler: sampler_comparison;
@group(2) @binding(4) var top_map: texture_depth_2d;

var<private> key_seen: f32 = 1.0;
var<private> sky_seen: f32 = 1.0;

// The light from the direction `d`: the room.
fn room(d: vec3<f32>) -> vec3<f32> {
    let base = mix(studio.floor.rgb, studio.sky.rgb, smoothstep(-0.35, 0.55, d.y));
    let fill = pow(max(dot(d, studio.fill.xyz), 0.0), 6.0) * studio.fill.w;
    let rim = pow(max(dot(d, studio.rim.xyz), 0.0), 12.0) * studio.rim.w;
    return base + vec3<f32>(fill + rim);
}

fn seen_by(map: texture_depth_2d, proj: mat4x4<f32>, world: vec3<f32>) -> f32 {
    let p = proj * vec4<f32>(world, 1.0);
    let uv = p.xy * vec2<f32>(0.5, -0.5) + 0.5;
    let seen = textureSampleCompareLevel(map, shadow_sampler, uv, p.z + studio.params.y);
    let inside = all(uv > vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0));
    return select(1.0, seen, inside);
}

fn sample_light(world: vec3<f32>, n: vec3<f32>) {
    let at = world + n * studio.params.z;
    key_seen = seen_by(key_map, studio.key_proj, at);
    sky_seen = seen_by(sky_map, studio.sky_proj, at);
}

// 1 on cloth with pressed pleats (`cloth_light` sets it): more light where the maps see none.
var<private> bounce: f32 = 0.0;

fn key_visibility() -> f32 {
    return max(key_seen, 0.35 * bounce);
}

// The mirrored room (material.wgsl) is dimmer where this pass's light from around is shut out.
fn reflection_seen() -> f32 {
    return mix(0.45, 1.0, sky_seen);
}

// One sample of the light from all around: its mean over the passes is the irradiance.
fn ambient(n: vec3<f32>) -> vec3<f32> {
    let d = studio.sky_dir.xyz;
    // A little light comes round every corner (what the cloth and the skin throw back): the inside
    // of a collar is dark, not black.
    return room(d) * (4.0 * max(dot(n, d), 0.0) * mix(0.2 + 0.45 * bounce, 1.0, sky_seen));
}

// The inside of a garment is lit by its own cloth, from every side: never the black of a hole.
fn least_light(inside: f32) -> vec3<f32> {
    return studio.sky.rgb * select(0.0, 1.1, inside > 0.0);
}

// A shiny fabric mirrors the soft box: where it turns toward the light it has a bright band, where
// it turns away it is darker than a matte cloth. Flat toward the camera it keeps its color, with no
// light added, so a light satin does not go white. The more sheen and specular light the fabric
// has, the stronger; a matte fabric is as it was.
fn gloss_light(body: vec3<f32>, shine: vec3<f32>, n: vec3<f32>, to_eye: vec3<f32>, albedo: vec3<f32>, look: vec4<f32>) -> vec3<f32> {
    let weight = clamp((look.z * 0.9 + look.x * 0.8 - 0.08) / 0.8, 0.0, 1.0);
    let r = reflect(-to_eye, n);
    let key = studio.key_dir.xyz;
    // 0 for cloth that faces the camera, up toward the light, down away from it.
    let turn = dot(r, key) - dot(to_eye, key);
    let trough = 1.0 - 0.5 * weight * clamp(-turn * 1.4, 0.0, 0.75);
    let color = body * trough * (1.0 - 0.14 * weight) + shine * (1.0 - 0.95 * weight);
    // The band: toward a lighter tone of the fabric's own color, never past white.
    let band = smoothstep(0.04, 0.34, turn) * key_seen * weight;
    let lit = min(albedo * 1.8 + vec3<f32>(0.02), vec3<f32>(0.95));
    return color + max(lit - color, vec3<f32>(0.0)) * band * 0.7;
}
