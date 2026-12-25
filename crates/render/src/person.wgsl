// The person (v2 ticket 22, person.rs): skin with the base layer, eyes, brows and lashes, hair and
// shoes, lit by lights of their own that turn with the camera. The garment and the mannequin are
// lit as before (viewport.wgsl); nothing here touches them.
// Colors are linear sRGB; the render target is an *Srgb view, so the GPU encodes them.
// Keep `Frame` equal to the one in viewport.wgsl, and `Person` and `Surface` equal to
// `PersonUniform` and `SurfaceUniform` (person.rs).

struct Frame {
    view_proj: mat4x4<f32>,
    inverse_view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    light: vec4<f32>,
    viewport: vec4<f32>,
    background_top: vec4<f32>,
    background_bottom: vec4<f32>,
    grid: vec4<f32>,
    grid_major: vec4<f32>,
    sky: vec4<f32>,
    ground_light: vec4<f32>,
    key: vec4<f32>,
    feet: vec4<f32>,
}

struct Person {
    // The camera's basis: right, up and backward (toward the eye).
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
    // The skin tone: the skin's color is multiplied by it (not the base layer's).
    tone: vec4<f32>,
}

struct Surface {
    // The color of a surface without a texture (the shoes).
    color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> person: Person;
@group(1) @binding(1) var<uniform> surface: Surface;
@group(1) @binding(2) var image: texture_2d<f32>;
@group(1) @binding(3) var image_sampler: sampler;

struct PersonIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // How open the vertex is to the light from around it.
    @location(3) ao: f32,
    // For hair, the way of the strand.
    @location(4) tangent: vec3<f32>,
}

struct PersonOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(perspective, centroid) ao: f32,
    @location(4) tangent: vec3<f32>,
}

@vertex
fn person_vs(v: PersonIn) -> PersonOut {
    var out: PersonOut;
    out.position = frame.view_proj * vec4<f32>(v.position, 1.0);
    out.world = v.position;
    out.normal = v.normal;
    out.uv = vec2<f32>(v.uv.x, 1.0 - v.uv.y);
    out.ao = v.ao;
    out.tangent = v.tangent;
    return out;
}

// ---- The studio of the person: a warm key, a cool fill, a rim from behind, a soft sky ----

fn key_dir() -> vec3<f32> {
    return normalize(person.back.xyz * 0.75 + person.up.xyz * 0.55 - person.right.xyz * 0.45);
}

fn fill_dir() -> vec3<f32> {
    return normalize(person.back.xyz * 0.55 + person.up.xyz * 0.05 + person.right.xyz * 0.85);
}

fn rim_dir() -> vec3<f32> {
    return normalize(-person.back.xyz * 0.65 + person.up.xyz * 0.5 + person.right.xyz * 0.6);
}

// The skin's key stands more to the side and higher than the key of the rest: it shapes a face.
fn skin_key() -> vec3<f32> {
    return normalize(person.back.xyz * 0.55 + person.up.xyz * 0.55 - person.right.xyz * 0.66);
}

const KEY = vec3<f32>(0.80, 0.77, 0.74);
const FILL = vec3<f32>(0.11, 0.125, 0.15);
const RIM = vec3<f32>(0.55, 0.52, 0.50);
const SKY = vec3<f32>(0.36, 0.36, 0.38);
const FLOOR = vec3<f32>(0.14, 0.12, 0.11);
// The base layer: a warm light gray jersey.
const LAYER = vec3<f32>(0.53, 0.49, 0.45);
// The skin texture's alpha at the edge of the base layer (scripts/make-person.py).
const EDGE = 0.8765;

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

// Light that goes a little past the terminator, a color at a time.
fn wrap3(ndl: f32, w: vec3<f32>) -> vec3<f32> {
    return pow(clamp((vec3<f32>(ndl) + w) / (1.0 + w), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0 + w);
}

fn ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: f32) -> f32 {
    let h = normalize(v + l);
    let ndh = max(dot(n, h), 0.0);
    let ndv = max(dot(n, v), 1e-3);
    let ndl = max(dot(n, l), 0.0);
    let a = rough * rough;
    let a2 = a * a;
    let below = ndh * ndh * (a2 - 1.0) + 1.0;
    let d = a2 / max(3.14159 * below * below, 1e-6);
    let k = a * 0.5;
    let g = ndl / (ndl * (1.0 - k) + k) * ndv / (ndv * (1.0 - k) + k);
    let s = 1.0 - max(dot(v, h), 0.0);
    let f = f0 + (1.0 - f0) * s * s * s * s * s;
    return d * g * f / (4.0 * ndv + 1e-4);
}

// The normal bent by the screen derivatives of a height `h` (metres).
fn bump(n: vec3<f32>, world: vec3<f32>, h: f32) -> vec3<f32> {
    let dp_x = dpdx(world);
    let dp_y = dpdy(world);
    let r1 = cross(dp_y, n);
    let r2 = cross(n, dp_x);
    let det = dot(dp_x, r1);
    let gradient = sign(det) * (dpdx(h) * r1 + dpdy(h) * r2);
    let bent = abs(det) * n - gradient;
    return select(n, normalize(bent), dot(bent, bent) > 1e-20);
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn facing_normal(normal: vec3<f32>, front: bool) -> vec3<f32> {
    let n = normalize(normal);
    return select(-n, n, front);
}

fn skin_light(albedo: vec3<f32>, n: vec3<f32>, v: vec3<f32>, ao: f32, gloss: f32) -> vec3<f32> {
    let k = skin_key();
    let f = fill_dir();
    let r = rim_dir();
    // Light goes farthest past the terminator in red: the look of light under the skin.
    let wrap = vec3<f32>(0.27, 0.2, 0.17);
    // Occlusion is warm: blood under the skin lights the creases.
    let occ = pow(vec3<f32>(ao), vec3<f32>(0.94, 1.0, 1.02));
    let diffuse = KEY * wrap3(dot(n, k), wrap) * mix(vec3<f32>(1.0), occ, 0.55)
        + FILL * wrap3(dot(n, f), wrap) * occ
        + hemisphere(n) * occ;
    var color = albedo * diffuse;
    let rough = mix(0.46, 0.26, gloss);
    let spec = ggx(n, v, k, rough, 0.028) * KEY + ggx(n, v, f, rough, 0.028) * FILL
        + ggx(n, v, k, 0.7, 0.028) * KEY * 0.5;
    color += spec * mix(1.0, 2.0, gloss) * ao;
    // A soft sheen at grazing angles, and the rim light.
    let facing = max(dot(n, v), 0.0);
    let graze = 1.0 - facing;
    color += graze * graze * graze * (SKY * 0.11) * ao;
    color += RIM * graze * graze * max(dot(n, r) * 0.7 + 0.3, 0.0) * (albedo + 0.08) * ao;
    return color;
}

// The base layer: a smooth matte jersey.
fn layer_light(albedo: vec3<f32>, n: vec3<f32>, v: vec3<f32>, ao: f32) -> vec3<f32> {
    let k = key_dir();
    let f = fill_dir();
    let r = rim_dir();
    let diffuse = KEY * max((dot(n, k) + 0.15) / 1.15, 0.0) * mix(1.0, ao, 0.5)
        + FILL * max((dot(n, f) + 0.15) / 1.15, 0.0) * ao + hemisphere(n) * ao;
    let graze = 1.0 - max(dot(n, v), 0.0);
    return albedo * diffuse + graze * graze * graze * 0.06 * (SKY + RIM * max(dot(n, r), 0.0));
}

// The skin, and the base layer where the texture's alpha says so: the alpha is the distance to
// the layer's edge, so the edge is sharp at any size. Under the edge's value, the alpha also says
// how much the lips shine.
@fragment
fn skin_fs(in: PersonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let skin = textureSample(image, image_sampler, in.uv);
    let v = normalize(frame.eye.xyz - in.world);
    let n = facing_normal(in.normal, front);
    let edge_w = max(fwidth(skin.a), 0.002);
    // Pores and fine folds: the texture's own light and dark as a height.
    let pore = bump(n, in.world, luminance(skin.rgb) * 0.0011);
    let layer = smoothstep(EDGE - edge_w, EDGE + edge_w, skin.a);
    // The file holds the shine as 64 steps under 192. Read over 61: the lips are 5 % glossier
    // than painted, the look that was accepted.
    let gloss = clamp((192.0 - skin.a * 255.0) / 61.0, 0.0, 1.0);
    let body = skin_light(skin.rgb * person.tone.rgb, pore, v, in.ao, gloss);
    // Its hem: a narrow band a little darker along the edge (distance in mm).
    let inside = (skin.a - EDGE) * 255.0 * 16.0 / 63.0;
    let hem = 1.0 - 0.14 * (1.0 - smoothstep(2.6, 3.4, inside)) * smoothstep(0.0, 0.4, inside);
    let cloth = layer_light(LAYER * hem, n, v, in.ao);
    return vec4<f32>(tone(mix(body, cloth, layer)), 1.0);
}

// The eyes: the texture, the lid's shadow, and a wet highlight.
@fragment
fn eyes_fs(in: PersonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let detail = textureSample(image, image_sampler, in.uv);
    let v = normalize(frame.eye.xyz - in.world);
    let n = facing_normal(in.normal, front);
    let k = key_dir();
    let shade = mix(0.35, 1.0, in.ao);
    var color = detail.rgb
        * (KEY * max((dot(n, k) + 0.6) / 1.6, 0.0) * 0.55 + hemisphere(n) * 0.95 + FILL * 0.5)
        * shade;
    let h = normalize(k + v);
    color += KEY * pow(max(dot(n, h), 0.0), 350.0) * 1.6 * mix(0.5, 1.0, in.ao);
    let h2 = normalize(fill_dir() + v);
    color += FILL * pow(max(dot(n, h2), 0.0), 120.0) * 0.5;
    color += SKY * 0.05 * pow(1.0 - max(dot(n, v), 0.0), 3.0);
    return vec4<f32>(tone(color), 1.0);
}

// Brows and lashes: cards over the skin, blended.
@fragment
fn card_fs(in: PersonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let detail = textureSample(image, image_sampler, in.uv);
    let n = facing_normal(in.normal, front);
    let light = KEY * max((dot(n, key_dir()) + 0.5) / 1.5, 0.0) + hemisphere(n) * in.ao;
    return vec4<f32>(tone(detail.rgb * light), detail.a);
}

// Hair: Kajiya-Kay along the strands (the texture's v direction, per vertex), cut out through the
// samples of a pixel (alpha to coverage).
@fragment
fn hair_fs(in: PersonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let hair = textureSample(image, image_sampler, in.uv);
    let v = normalize(frame.eye.xyz - in.world);
    let n = facing_normal(in.normal, front);
    let strand = bump(n, in.world, luminance(hair.rgb) * 0.004);
    let t = normalize(in.tangent - n * dot(in.tangent, n));
    let albedo = hair.rgb;
    let shift = (luminance(hair.rgb) - 0.03) * 1.6;
    let k = key_dir();
    let f = fill_dir();
    let soft = clamp((dot(strand, k) + 0.6) / 1.6, 0.0, 1.0);
    var color = albedo * (KEY * soft * mix(1.0, in.ao, 0.5) + hemisphere(n) * in.ao * 1.1
        + FILL * clamp((dot(n, f) + 0.5) / 1.5, 0.0, 1.0) * in.ao);
    let t1 = normalize(t + n * (shift - 0.06));
    let t2 = normalize(t + n * (shift + 0.12));
    for (var i = 0u; i < 2u; i++) {
        var l = k;
        var strength = KEY;
        if i == 1u {
            l = f;
            strength = FILL * 0.8;
        }
        let h = normalize(l + v);
        let d1 = dot(t1, h);
        let d2 = dot(t2, h);
        let s1 = pow(sqrt(max(1.0 - d1 * d1, 0.0)), 140.0);
        let s2 = pow(sqrt(max(1.0 - d2 * d2, 0.0)), 30.0);
        let lit = smoothstep(-0.3, 0.5, dot(n, l));
        color += strength * (s1 * 0.6 * albedo + s1 * 0.035 + s2 * albedo * 1.7) * lit * in.ao;
    }
    let graze = 1.0 - max(dot(n, v), 0.0);
    color += RIM * graze * graze * max(dot(n, rim_dir()), 0.0) * (albedo + 0.02) * 1.5;
    let alpha = clamp((hair.a - 0.5) * 1.25 + 0.5, 0.0, 1.0);
    return vec4<f32>(tone(color), alpha);
}

// Shoes: a polished leather.
@fragment
fn shoes_fs(in: PersonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let v = normalize(frame.eye.xyz - in.world);
    let n = facing_normal(in.normal, front);
    let albedo = surface.color.rgb;
    let light = KEY * max((dot(n, key_dir()) + 0.2) / 1.2, 0.0) + hemisphere(n) * in.ao
        + FILL * max(dot(n, fill_dir()), 0.0);
    var color = albedo * light + ggx(n, v, key_dir(), 0.3, 0.04) * KEY
        + ggx(n, v, rim_dir(), 0.35, 0.04) * RIM;
    color += pow(1.0 - max(dot(n, v), 0.0), 4.0) * SKY * 0.15;
    return vec4<f32>(tone(color), 1.0);
}
