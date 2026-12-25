
// ---------------------------------------------------------------------------------------------
// The thick materials (v2 ticket 36): leather, faux leather, wool coating, quilted cloth. They
// have their own fragment stages (and pipelines), so a frame of any other fabric costs what it
// cost. `Cloth.weave.x` says which (look.rs `Weave`), y the grain's cell (m); a quilt has in
// `fibre.y` the size of a cell (m) and in `fibre.z` its pattern (1 diamonds, 2 squares,
// 3 channels). `shine.x` is how strong the highlight is, `shine.y` how narrow.

// The grain of leather at `p` (in cells): (height, crease). Pebbles with creases between them
// (the second nearest of jittered points less the nearest).
fn pebble(p: vec2<f32>) -> vec2<f32> {
    // Not a regular grid: the cells are stretched and bent.
    let q = p + 0.7 * vec2<f32>(noise(p * 0.45), noise(p * 0.45 + vec2<f32>(17.3, 5.1)));
    let cell = vec2<i32>(floor(q));
    var first = 9.0;
    var second = 9.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let c = cell + vec2<i32>(i, j);
            let at = vec2<f32>(c) + vec2<f32>(hash(c), hash(c + vec2<i32>(57, 113)));
            let d = distance(q, at);
            if d < first {
                second = first;
                first = d;
            } else if d < second {
                second = d;
            }
        }
    }
    let crease = 1.0 - smoothstep(0.02, 0.3, second - first);
    return vec2<f32>(0.6 - 0.5 * first * first - 0.55 * crease, crease);
}

// The larger wrinkles of a hide, mm high, at `m` (mm).
fn wrinkles(m: vec2<f32>) -> f32 {
    return noise(m / vec2<f32>(19.0, 11.0)) + 0.5 * noise(m / vec2<f32>(7.0, 9.0) + vec2<f32>(3.7, 1.9));
}

// The puff of a quilt at `q` (cells): x the height (0 at a seam, 1 in the middle of a cell), yz
// its slope in `q`, w the distance to the nearest seam in cells.
fn quilt(q: vec2<f32>, pattern: u32) -> vec4<f32> {
    // The two directions across the seams.
    var a = q;
    var ax = vec2<f32>(1.0, 0.0);
    var ay = vec2<f32>(0.0, 1.0);
    if pattern == 1u {
        ax = vec2<f32>(0.70710677, 0.70710677);
        ay = vec2<f32>(-0.70710677, 0.70710677);
        a = vec2<f32>(dot(q, ax), dot(q, ay));
    }
    let t = 2.0 * fract(a) - 1.0;
    let s = abs(t);
    var h = 1.0 - pow(s, vec2<f32>(2.4));
    var dh = -4.8 * pow(s, vec2<f32>(1.4)) * sign(t);
    var d = 0.5 * (1.0 - s);
    if pattern == 3u {
        // Channels: seams along the weft only.
        h.x = 1.0;
        dh.x = 0.0;
        d.x = 9.0;
    }
    // Round, not a ridge along the middle: the wadding fills the cell.
    let root = sqrt(max(h, vec2<f32>(0.04)));
    let height = root.x * root.y;
    let slope_a = dh.x / (2.0 * root.x) * root.y;
    let slope_b = dh.y / (2.0 * root.y) * root.x;
    return vec4<f32>(height, ax * slope_a + ay * slope_b, min(d.x, d.y));
}

// What the highlights of a smooth surface mirror: a room with a soft panel on the key light's side,
// a strip on the other side and a light ceiling. `narrow`: how sharp.
fn mirrored_room(r: vec3<f32>, to_eye: vec3<f32>, narrow: f32) -> vec3<f32> {
    let light = frame.light.xyz;
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye) + vec3<f32>(1.0e-4, 0.0, 0.0));
    // The other panel: the key light's, mirrored through the camera's vertical plane, lower.
    let other = normalize(light - 2.0 * dot(light, side) * side - vec3<f32>(0.0, 0.25, 0.0));
    let key = pow(max(dot(r, normalize(light + 0.5 * to_eye)), 0.0), narrow) * 0.9 * key_visibility();
    let strip = pow(max(dot(r, other), 0.0), narrow * 0.7) * 0.45;
    let ceiling = smoothstep(0.2, 1.0, r.y) * 0.22;
    return frame.key.rgb * key + frame.sky.rgb * (strip + ceiling) * reflection_seen();
}

fn material_light(in: ClothOut, front: bool, image_color: vec4<f32>) -> vec3<f32> {
    var n = facing_normal(in.normal, in.other, front, in.world);
    let n0 = n;
    let kind = u32(cloth.weave.x + 0.5);
    let to_eye = normalize(frame.eye.xyz - in.world);
    // The warp and the weft in the world, from the UV's derivatives.
    let dp_x = dpdx(in.world);
    let dp_y = dpdy(in.world);
    let duv_x = dpdx(in.uv.xy);
    let duv_y = dpdy(in.uv.xy);
    let r1 = cross(dp_y, n0);
    let r2 = cross(n0, dp_x);
    let weft_raw = (r1 * duv_x.x + r2 * duv_y.x) * sign(dot(dp_x, r1));
    let warp_raw = (r1 * duv_x.y + r2 * duv_y.y) * sign(dot(dp_x, r1));
    let weft = select(vec3<f32>(1.0, 0.0, 0.0), normalize(weft_raw), dot(weft_raw, weft_raw) > 1.0e-30);
    let warp = select(vec3<f32>(0.0, 1.0, 0.0), normalize(warp_raw), dot(warp_raw, warp_raw) > 1.0e-30);
    // How the surface turns over a pixel: below 0 in a fold's hollow (darker), above on a ridge.
    let dn_x = dpdx(n0);
    let dn_y = dpdy(n0);
    let curve = (dot(dn_x, dp_x) / max(dot(dp_x, dp_x), 1.0e-12) + dot(dn_y, dp_y) / max(dot(dp_y, dp_y), 1.0e-12)) * 0.5;
    let hollow = clamp(-curve * 0.035, 0.0, 1.0);
    // Millimetres along the weft and the warp, and how many a pixel spans.
    let m = in.uv.xy * 1000.0;
    let pixel = max(length(fwidth(m)) * 0.7071, 1.0e-4);
    let inside = select(frame.light.w, 0.0, front);
    var albedo = mix(cloth.albedo.rgb, image_color.rgb, image_color.a * select(1.0, 0.3, inside > 0.0));
    var strength = cloth.shine.x;
    var narrow = max(cloth.shine.y, 1.0);
    var slope = vec2<f32>(0.0);
    var cavity = 1.0;
    var felt = 0.0;
    var thread = 0.0;
    if kind == 11u || kind == 12u {
        // Leather, faux leather.
        let cell = max(cloth.weave.y * 1000.0, 0.1);
        let fade = 1.0 - smoothstep(0.3, 0.8, pixel / cell);
        let natural = select(0.0, 1.0, kind == 11u);
        let at = pebble(m / cell);
        let dx = pebble(m / cell + vec2<f32>(0.12, 0.0)).x;
        let dy = pebble(m / cell + vec2<f32>(0.0, 0.12)).x;
        let depth = cloth.weave.z;
        slope = vec2<f32>(dx - at.x, dy - at.x) / 0.12 * depth * fade;
        // A hide has wrinkles and uneven color; a coated cloth is even.
        let w0 = wrinkles(m);
        let large = 1.0 - smoothstep(2.0, 7.0, pixel);
        slope += vec2<f32>(wrinkles(m + vec2<f32>(2.0, 0.0)) - w0, wrinkles(m + vec2<f32>(0.0, 2.0)) - w0) * 0.5 * (0.12 + 0.3 * natural) * large;
        albedo *= 1.0 + natural * (0.24 * (noise(m / 55.0) - 0.5) + 0.12 * (noise(m / 13.0) - 0.5));
        cavity = 1.0 - (0.25 + 0.12 * natural) * at.y * fade - (0.25 + 0.2 * natural) * hollow;
        // Where the grain is too small to see, its highlight is broader.
        narrow *= mix(0.65, 1.0, fade);
        strength *= (1.0 - 0.5 * at.y * fade) * (1.0 + natural * 0.5 * (noise(m / 8.0) - 0.5));
    } else if kind == 13u {
        // Wool coating: short fibres of two tones lying every way, felted.
        let fade = 1.0 - smoothstep(0.6, 1.6, pixel);
        let turn = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
        let hair = (noise(m * vec2<f32>(1.6, 0.35)) + noise(turn * m * vec2<f32>(0.35, 1.6)) - 1.0) * fade;
        let mottle = (noise(m / 2.6) - 0.5) * (1.0 - smoothstep(1.5, 4.0, pixel));
        let clumps = (noise(m / 11.0) - 0.5);
        let fleck = smoothstep(0.66, 0.92, noise(turn * m * vec2<f32>(1.4, 0.45) + vec2<f32>(11.0, 4.0))) * fade + 0.07 * (1.0 - fade);
        albedo *= 1.0 + 0.3 * hair + 0.22 * mottle + 0.14 * clumps;
        albedo = mix(albedo, albedo * 1.4 + vec3<f32>(0.06), fleck * 0.45);
        let lift = vec2<f32>(noise(m / 1.7 + vec2<f32>(0.6, 0.0)), noise(m / 1.7 + vec2<f32>(0.0, 0.6))) - noise(m / 1.7);
        slope = lift * cloth.weave.z * (1.0 - smoothstep(0.7, 1.7, pixel));
        felt = cloth.fibre.w * (0.8 + 0.7 * hair + 0.5 * mottle);
        cavity = 1.0 - 0.25 * hollow;
    } else {
        // Quilted: puffed cells between stitched seams, a fine plain weave on them.
        let size = max(cloth.fibre.y * 1000.0, 5.0);
        let q = quilt(m / size, u32(cloth.fibre.z + 0.5));
        // How high the middle of a cell is, mm: less in small cells.
        let puff = min(0.13 * size, 9.0);
        // Gathers of the shell where the seam holds it in.
        let near = 1.0 - smoothstep(0.02, 0.22, q.w);
        let gathers = vec2<f32>(noise(m / 5.0) - 0.5, noise(m / 5.0 + vec2<f32>(9.0, 2.0)) - 0.5);
        slope = q.yz * puff / size + gathers * 0.45 * near * (1.0 - smoothstep(1.0, 3.0, pixel));
        let d = q.w * size;
        cavity = 1.0 - 0.45 * exp(-d / max(0.06 * size, 1.5)) - 0.15 * hollow - 0.1 * (1.0 - q.x);
        // The row of stitches in the seam: dashes of 3 mm.
        let line = clamp((0.6 - d) / pixel + 0.5, 0.0, 1.0);
        let along = fract((m.x + m.y) / 4.0);
        thread = line * mix(step(along, 0.72), 0.72, smoothstep(1.0, 3.0, pixel));
    }
    let bumped = n0 - (weft * slope.x + warp * slope.y);
    n = normalize(select(n0, bumped, dot(bumped, bumped) > 1.0e-12));
    albedo = mix(albedo, albedo * 0.45, thread);
    // Light: as the other cloth's, then the highlights.
    let light = frame.light.xyz;
    sample_light(in.world, n);
    let hemisphere = max(ambient(n), least_light(inside));
    let wrap = select(0.15, 0.4, kind == 13u);
    let diffuse = max((dot(n, light) + wrap) / (1.0 + wrap), 0.0) * key_visibility();
    var color = albedo * (hemisphere + frame.key.rgb * diffuse) * cavity;
    let facing = max(dot(n, to_eye), 0.0);
    let grazing = pow(1.0 - facing, 5.0);
    if strength > 0.0 {
        // Leather and a coated cloth mirror the room: a broad soft highlight, stronger at the
        // edges (Fresnel), from the fold shapes.
        let r = reflect(-to_eye, n);
        let gloss = mirrored_room(r, to_eye, narrow) * strength * (1.0 + 4.0 * grazing);
        color += gloss * mix(vec3<f32>(1.0), albedo * 2.0 + vec3<f32>(0.4), 0.25) * cavity * cavity;
    }
    if felt > 0.0 {
        // A felted edge: fibres stand out and catch the light where the cloth turns away.
        let edge = pow(1.0 - max(dot(n0, to_eye), 0.0), 1.6);
        color += (albedo * 1.4 + vec3<f32>(0.05)) * edge * felt * (hemisphere + frame.key.rgb * 0.45);
    }
    let edge = pow(1.0 - abs(dot(n0, to_eye)), 2.0);
    color = mix(color, cloth.highlight.rgb, cloth.highlight.a * (0.18 + 0.82 * edge));
    return color * (1.0 - inside);
}

@fragment
fn material_fs(in: ClothOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let print = textureSample(image, image_sampler, image_coordinates(in.uv));
    let color = material_light(in, front, vec4<f32>(print.rgb, print.a * cloth.map_o.z));
    return vec4<f32>(color, 1.0);
}

@fragment
fn material_logo_fs(in: ClothOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let st = image_coordinates(in.uv);
    let within = all(st >= vec2<f32>(0.0)) && all(st <= vec2<f32>(1.0));
    let logo = textureSample(image, image_sampler, st);
    let color = material_light(in, front, vec4<f32>(logo.rgb, 1.0));
    let alpha = select(0.0, logo.a, within);
    return vec4<f32>(color * alpha, alpha);
}
