// The backdrop of a final picture: a soft gradient, darker toward the corners, and the figure's
// shadow on the floor.
@fragment
fn backdrop_fs(in: GroundOut) -> @location(0) vec4<f32> {
    let uv = in.position.xy / frame.viewport.xy;
    let r = length((uv - vec2<f32>(0.5, 0.4)) * vec2<f32>(1.1, 0.9));
    var color = studio.backdrop.rgb * (1.04 - 0.3 * smoothstep(0.05, 0.8, r));

    let origin = unproject(in.ndc, 1.0);
    let direction = normalize(unproject(in.ndc, 0.5) - origin);
    let along = -origin.y / select(direction.y, -1.0e-6, abs(direction.y) < 1.0e-6);
    let floor = origin + direction * max(along, 0.0);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    sample_light(floor, up);
    let fade = 1.0 - smoothstep(0.45, 1.4, length(floor.xz));
    let key = 0.3 * (1.0 - key_seen);
    let around = 2.6 * (1.0 - sky_seen) * max(studio.sky_dir.y, 0.0);
    if along > 0.0 && studio.params.w > 0.5 {
        color *= 1.0 - (key + around * 0.7) * fade;
    }
    return vec4<f32>(max(color, vec3<f32>(0.0)), 1.0);
}
