// The shadow of the hair: cut out as in the picture, at this pass's threshold (`frame.light.w`).
@fragment
fn hair_depth_fs(in: PersonOut) {
    let hair = textureSample(image, image_sampler, in.uv);
    if clamp((hair.a - 0.5) * 1.25 + 0.5, 0.0, 1.0) < frame.light.w {
        discard;
    }
}
