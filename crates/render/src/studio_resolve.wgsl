// The passes of a final picture come together (studio.rs): each is added with its share into one
// texture of linear light; then the bright end of the figure is rolled off softly, it is put on the
// background (which keeps its color exactly, but for the floor's shade), and the picture is
// dithered, so a shaded backdrop has no bands.

struct Share {
    // x: 1 / passes, y: 1 to shade the background toward its corners, zw: the picture's size.
    weight: vec4<f32>,
    // The background's color (linear); a: 0 without one.
    background: vec4<f32>,
}

@group(0) @binding(0) var<uniform> share: Share;
@group(0) @binding(1) var from_texture: texture_2d<f32>;

@vertex
fn full_vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn add_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(from_texture, vec2<i32>(at.xy), 0) * share.weight.x;
}

@fragment
fn resolve_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(from_texture, vec2<i32>(at.xy), 0);
    // Colors are as the fabric's up to 0.85 of white; above, they come toward it softly.
    let over = max(c.rgb - 0.85 * c.a, vec3<f32>(0.0));
    let room = max(0.15 * c.a, 1.0e-4);
    var color = min(c.rgb, vec3<f32>(0.85 * c.a)) + room * (1.0 - exp(-over / room));
    var alpha = c.a;
    if share.background.a > 0.5 {
        var background = share.background.rgb;
        if share.weight.y > 0.5 {
            let r = length((at.xy / share.weight.zw - vec2<f32>(0.5, 0.4)) * vec2<f32>(1.1, 0.9));
            background *= 1.0 - 0.3 * smoothstep(0.05, 0.8, r);
        }
        color += background * (1.0 - c.a);
        alpha = 1.0;
    }
    // Under half a step of an 8 bit sRGB value: white stays white.
    let noise = fract(52.9829189 * fract(dot(at.xy, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    color += vec3<f32>(noise * 0.0042) * sqrt(max(color, vec3<f32>(0.0)));
    return vec4<f32>(max(color, vec3<f32>(0.0)), alpha);
}
