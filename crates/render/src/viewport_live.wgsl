// The light of the 3D view (viewport.wgsl): a key light and a hemisphere, with no shadows. A final
// picture draws the same code with studio.wgsl in place of this file.

fn sample_light(world: vec3<f32>, n: vec3<f32>) {
}

// Set on cloth with pressed pleats; only a still reads it (studio.wgsl).
var<private> bounce: f32 = 0.0;

fn key_visibility() -> f32 {
    return 1.0;
}

fn ambient(n: vec3<f32>) -> vec3<f32> {
    return mix(frame.ground_light.rgb, frame.sky.rgb, n.y * 0.5 + 0.5);
}

// The body color with the highlights on it. (A still changes it for a shiny fabric.)
fn gloss_light(body: vec3<f32>, shine: vec3<f32>, n: vec3<f32>, to_eye: vec3<f32>, albedo: vec3<f32>, look: vec4<f32>) -> vec3<f32> {
    return body + shine;
}

fn least_light(inside: f32) -> vec3<f32> {
    return vec3<f32>(0.0);
}

// How much of the mirrored room reaches the surface (material.wgsl).
fn reflection_seen() -> f32 {
    return 1.0;
}
