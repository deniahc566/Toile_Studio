// The floor of a final picture: only its shade, as black that the backdrop is darkened with
// (studio_resolve.wgsl). Where the figure stands, a soft contact shade (what is near the floor,
// seen from above, taken over a disk); and the key light's shadow.
const TAPS = 8;

@fragment
fn backdrop_fs(in: GroundOut) -> @location(0) vec4<f32> {
    let origin = unproject(in.ndc, 1.0);
    let direction = normalize(unproject(in.ndc, 0.5) - origin);
    let along = -origin.y / select(direction.y, -1.0e-6, abs(direction.y) < 1.0e-6);
    let floor = origin + direction * max(along, 0.0);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    sample_light(floor, up);
    var near = 0.0;
    var far = 0.0;
    for (var i = 0; i < TAPS; i++) {
        // A golden spiral, turned and drawn in by this pass's number: the passes fill the disk.
        let r = sqrt((f32(i) + studio.params.x) / f32(TAPS));
        let a = f32(i) * 2.399963 + studio.params.x * 6.2831853;
        let offset = vec3<f32>(cos(a), 0.0, sin(a)) * r;
        near += 1.0 - seen_by(top_map, studio.top_proj, floor + offset * 0.035);
        far += 1.0 - seen_by(top_map, studio.top_proj, floor + offset * 0.16);
    }
    let contact = (near * 0.34 + far * 0.3) / f32(TAPS);
    let fade = 1.0 - smoothstep(0.45, 1.4, length(floor.xz));
    let key = 0.24 * (1.0 - key_seen) * fade;
    let shade = select(0.0, 1.0 - (1.0 - key) * (1.0 - contact), along > 0.0 && studio.params.w > 0.5);
    return vec4<f32>(0.0, 0.0, 0.0, shade);
}
