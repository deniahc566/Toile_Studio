// The person's light in a final picture: the studio's (studio.wgsl).

fn key_color() -> vec3<f32> {
    return studio.key.rgb * 0.95;
}

// The room has the fill.
fn fill_color() -> vec3<f32> {
    return vec3<f32>(0.0);
}

fn key_dir() -> vec3<f32> {
    return studio.key_dir.xyz;
}

fn skin_key() -> vec3<f32> {
    return studio.key_dir.xyz;
}

// Skin that a garment hides from the light (at an armhole, in a collar) is still lit by the cloth
// around it.
fn hemisphere(n: vec3<f32>) -> vec3<f32> {
    return max(ambient(n) * 0.88, studio.sky.rgb * 0.4);
}

// The whole picture is toned when its passes are done.
fn tone(c: vec3<f32>) -> vec3<f32> {
    return c;
}

// One sample of a pixel: cut where the alpha is under this pass's threshold.
fn cut(alpha: f32) -> f32 {
    if alpha < studio.params.x {
        discard;
    }
    return 1.0;
}
