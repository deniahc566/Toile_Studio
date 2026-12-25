// The person's light in the 3D view (person.wgsl): its own key and fill, with no shadows. A final
// picture draws the same code with person_studio.wgsl and studio.wgsl in place of this file.

fn sample_light(world: vec3<f32>, n: vec3<f32>) {
}

fn key_visibility() -> f32 {
    return 1.0;
}

fn key_color() -> vec3<f32> {
    return vec3<f32>(0.80, 0.77, 0.74);
}

fn fill_color() -> vec3<f32> {
    return vec3<f32>(0.11, 0.125, 0.15);
}

fn key_dir() -> vec3<f32> {
    return normalize(person.back.xyz * 0.75 + person.up.xyz * 0.55 - person.right.xyz * 0.45);
}

// The skin's key stands more to the side and higher than the key of the rest: it shapes a face.
fn skin_key() -> vec3<f32> {
    return normalize(person.back.xyz * 0.55 + person.up.xyz * 0.55 - person.right.xyz * 0.66);
}

fn hemisphere(n: vec3<f32>) -> vec3<f32> {
    return mix(FLOOR, SKY, n.y * 0.5 + 0.5);
}

// Khronos PBR neutral: highlights roll off, colors stay.
fn tone(c0: vec3<f32>) -> vec3<f32> {
    let start = 0.76;
    let desaturation = 0.15;
    let x = min(c0.r, min(c0.g, c0.b));
    let offset = select(0.04, x - 6.25 * x * x, x < 0.08);
    var c = c0 - offset;
    let peak = max(c.r, max(c.g, c.b));
    if peak < start {
        return c;
    }
    let d = 1.0 - start;
    let new_peak = 1.0 - d * d / (peak + d - start);
    c *= new_peak / peak;
    let g = 1.0 - 1.0 / (desaturation * (peak - new_peak) + 1.0);
    return mix(c, vec3<f32>(new_peak), g);
}

// Hair is cut out through the samples of a pixel (alpha to coverage).
fn cut(alpha: f32) -> f32 {
    return alpha;
}
