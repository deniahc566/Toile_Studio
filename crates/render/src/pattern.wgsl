// The 2D pattern view: a procedural millimetre grid, then anti-aliased lines.
// Positions are in millimetres, x right and y down. Colors are linear sRGB with straight alpha;
// the render target is an *Srgb view, so the GPU encodes them.
// Keep `Frame` and `Style` equal to `FrameUniform` and `StyleUniform` in pattern.rs.

struct Style {
    color: vec4<f32>,
    // CSS px.
    width: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

struct Frame {
    // The pattern point at the center of the canvas, mm.
    center: vec2<f32>,
    // Device px per mm, on each axis.
    scale: vec2<f32>,
    // The canvas size, device px.
    viewport: vec2<f32>,
    // Device px per CSS px.
    pixel_ratio: f32,
    // The distance between minor grid lines, mm.
    grid_step: f32,
    // 0 to 1: how much the minor grid lines show.
    grid_alpha: f32,
    // The grid line width, whole device px.
    grid_width: f32,
    // Where `center` is drawn: the middle of the canvas, on a whole device px.
    origin: vec2<f32>,
    background: vec4<f32>,
    grid: vec4<f32>,
    grid_major: vec4<f32>,
    styles: array<Style, 48>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

fn to_pixels(mm: vec2<f32>) -> vec2<f32> {
    return (mm - frame.center) * frame.scale + frame.origin;
}

fn to_clip(pixels: vec2<f32>) -> vec4<f32> {
    let ndc = pixels / frame.viewport * 2.0 - 1.0;
    return vec4<f32>(ndc.x, -ndc.y, 0.0, 1.0);
}

// ---------------------------------------------------------------------------------------------
// Grid: one triangle that covers the canvas. Each pixel finds the nearest minor line on each
// axis. Lines are whole device pixels wide and snap to the pixel grid, so they are sharp.

@vertex
fn grid_vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// The level of the grid line on this pixel, on one axis: -1 no line, 0 minor,
// 1 every 10 minor steps, 2 every 100 minor steps.
fn grid_level(pixel: f32, center: f32, scale: f32, origin: f32) -> i32 {
    let step = frame.grid_step;
    let mm = center + (pixel - origin) / scale;
    let k = round(mm / step);
    let line = (k * step - center) * scale + origin;
    let first = floor(line - frame.grid_width * 0.5 + 0.5);
    let column = floor(pixel);
    if column < first || column >= first + frame.grid_width {
        return -1;
    }
    let index = i32(clamp(k, -1.0e8, 1.0e8));
    if index % 100 == 0 {
        return 2;
    }
    if index % 10 == 0 {
        return 1;
    }
    return 0;
}

@fragment
fn grid_fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let level = max(
        grid_level(position.x, frame.center.x, frame.scale.x, frame.origin.x),
        grid_level(position.y, frame.center.y, frame.scale.y, frame.origin.y),
    );
    var color = frame.background;
    if level == 0 {
        color = mix(frame.background, frame.grid, frame.grid_alpha);
    } else if level == 1 {
        color = mix(frame.grid, frame.grid_major, frame.grid_alpha);
    } else if level == 2 {
        color = frame.grid_major;
    }
    return vec4<f32>(color.rgb, 1.0);
}

// ---------------------------------------------------------------------------------------------
// Lines: one instance per straight piece, a quad around it in device pixels (triangle strip).
// A marker (flag 4) is a square at `start`, as wide as the style's width: a point handle. With
// flag 8 it is round (a curve handle); with flag 32 it is an arrow head (a seam direction) that
// points from `start` toward `end`, as long as the style's width.
// Flag 16 moves a line half its width to the right of its direction on the screen, so one edge of
// the line is on the path (a seam band inside a piece). The joins stay on the path's corners: the
// corners of two lines moved by the same distance are on the same angle bisector.

struct SegmentIn {
    @location(0) start: vec2<f32>,
    @location(1) end: vec2<f32>,
    @location(2) before: vec2<f32>,
    @location(3) after: vec2<f32>,
    @location(4) style: u32,
    // 1: join at start, 2: join at end, 4: a square marker, 4 + 8: a round marker,
    // 4 + 32: an arrow head, 16: moved to the right by half its width.
    @location(5) flags: u32,
}

struct StrokeOut {
    @builtin(position) position: vec4<f32>,
    // Device px.
    @location(0) @interpolate(flat) start: vec2<f32>,
    @location(1) @interpolate(flat) end: vec2<f32>,
    // The normal of the join line at each end, in the direction of the path; zero if no join.
    @location(2) @interpolate(flat) join_start: vec2<f32>,
    @location(3) @interpolate(flat) join_end: vec2<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
    // Half the line width in device px, at least half a pixel.
    @location(5) @interpolate(flat) half_width: f32,
    // 1 for a square marker, 2 for a round marker, 3 for an arrow head, 4 for a fill, 0 for a line.
    @location(6) @interpolate(flat) marker: u32,
    // How far the line is moved (flag 16), device px.
    @location(7) @interpolate(flat) shift: vec2<f32>,
}

// The unit direction from `a` to `b`. All joins use this function, so that the two pieces at a
// join compute exactly the same join line.
fn direction(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let d = b - a;
    let length2 = dot(d, d);
    if length2 < 1.0e-12 {
        return vec2<f32>(1.0, 0.0);
    }
    return d * inverseSqrt(length2);
}

// The join line splits the angle between the pieces in two halves. Zero if the line turns
// back on itself (then both pieces draw the round end).
fn join_normal(incoming: vec2<f32>, outgoing: vec2<f32>) -> vec2<f32> {
    let sum = incoming + outgoing;
    let length2 = dot(sum, sum);
    if length2 < 1.0e-6 {
        return vec2<f32>(0.0, 0.0);
    }
    return sum * inverseSqrt(length2);
}

@vertex
fn stroke_vs(@builtin(vertex_index) corner: u32, segment: SegmentIn) -> StrokeOut {
    let style = frame.styles[segment.style];
    let start = to_pixels(segment.start);
    let end = to_pixels(segment.end);
    let width = style.width * frame.pixel_ratio;
    // A line thinner than one device pixel is one pixel wide and more transparent.
    let half_width = 0.5 * max(width, 1.0);
    let is_marker = (segment.flags & 4u) != 0u;
    let along_dir = direction(start, end);
    // To the right of the direction on the screen (y is down).
    let across_dir = vec2<f32>(-along_dir.y, along_dir.x);
    let shift = across_dir * select(0.0, half_width, (segment.flags & 16u) != 0u);
    // The quad covers the round ends and one pixel more for the anti-aliasing. A marker is a
    // square around `start` (an arrow's square turns with its direction).
    let reach = half_width + 1.0;
    let length = select(distance(start, end), 0.0, is_marker);
    let along = select(-reach, length + reach, corner >= 2u);
    let across = select(-reach, reach, (corner & 1u) == 1u);

    if (segment.flags & 64u) != 0u {
        // A filled triangle (the fourth corner of the strip is the third again).
        var corners = array<vec2<f32>, 4>(segment.start, segment.end, segment.before, segment.before);
        var fill: StrokeOut;
        fill.position = to_clip(to_pixels(corners[corner]));
        fill.color = style.color;
        fill.marker = 4u;
        return fill;
    }

    var out: StrokeOut;
    out.position = to_clip(start + shift + along_dir * along + across_dir * across);
    out.start = start;
    out.end = end;
    out.shift = shift;
    out.join_start = vec2<f32>(0.0, 0.0);
    out.join_end = vec2<f32>(0.0, 0.0);
    if (segment.flags & 1u) != 0u {
        out.join_start = join_normal(direction(to_pixels(segment.before), start), along_dir);
    }
    if (segment.flags & 2u) != 0u {
        out.join_end = join_normal(along_dir, direction(end, to_pixels(segment.after)));
    }
    out.color = vec4<f32>(style.color.rgb, style.color.a * min(width, 1.0));
    out.half_width = half_width;
    var marker = select(1u, 2u, (segment.flags & 8u) != 0u);
    marker = select(marker, 3u, (segment.flags & 32u) != 0u);
    out.marker = select(0u, marker, is_marker);
    return out;
}

// The coverage of an arrow head at `p`: a triangle with its tip `half_width` ahead of `start` in
// the direction of `end`, and its base `half_width` behind, 1.6 × `half_width` wide.
fn arrow_coverage(p: vec2<f32>, start: vec2<f32>, end: vec2<f32>, half_width: f32) -> f32 {
    let along_dir = direction(start, end);
    let d = p - start;
    let u = dot(d, along_dir);
    let v = abs(dot(d, vec2<f32>(-along_dir.y, along_dir.x)));
    let h = half_width;
    // The signed distance (positive outside) to the base, and to the side from the tip (h, 0) to
    // the corner (-h, 0.8 h).
    let base = -h - u;
    let normal = normalize(vec2<f32>(0.8 * h, 2.0 * h));
    let side = dot(vec2<f32>(u - h, v), normal);
    return clamp(0.5 - max(base, side), 0.0, 1.0);
}

@fragment
fn stroke_fs(in: StrokeOut) -> @location(0) vec4<f32> {
    let p = in.position.xy;
    if in.marker == 4u {
        return in.color;
    }
    if in.marker == 3u {
        let coverage = arrow_coverage(p, in.start, in.end, in.half_width);
        if coverage <= 0.0 {
            discard;
        }
        return vec4<f32>(in.color.rgb, in.color.a * coverage);
    }
    if in.marker != 0u {
        // A square: the distance is the larger of the two axes (the quad is axis-aligned, as the
        // marker has no direction). A round marker: the distance to the center.
        let offset = abs(p - in.start);
        let distance_px = select(max(offset.x, offset.y), length(offset), in.marker == 2u);
        let coverage = clamp(in.half_width + 0.5 - distance_px, 0.0, 1.0);
        if coverage <= 0.0 {
            discard;
        }
        return vec4<f32>(in.color.rgb, in.color.a * coverage);
    }
    // At a join, the piece before owns the pixels behind the join line, this piece the others.
    if dot(in.join_start, in.join_start) > 0.0 && dot(p - in.start, in.join_start) < 0.0 {
        discard;
    }
    if dot(in.join_end, in.join_end) > 0.0 && dot(p - in.end, in.join_end) >= 0.0 {
        discard;
    }
    // The distance to the moved line; the joins above stay on the path.
    let d = p - (in.start + in.shift);
    let segment = in.end - in.start;
    let t = clamp(dot(d, segment) / max(dot(segment, segment), 1.0e-12), 0.0, 1.0);
    let distance_px = length(d - segment * t);
    let coverage = clamp(in.half_width + 0.5 - distance_px, 0.0, 1.0);
    if coverage <= 0.0 {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * coverage);
}
