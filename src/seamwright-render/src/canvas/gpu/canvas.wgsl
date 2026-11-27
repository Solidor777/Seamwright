// SPDX-License-Identifier: GPL-3.0-only
// Canvas shaders: fills as a triangle list, lines as instanced capsules, points as instanced
// marker quads. Colours arrive premultiplied; the pipelines blend with premultiplied alpha.

struct View {
    scale: vec2<f32>,
    offset: vec2<f32>,
    viewport: vec2<f32>,
    pixels_per_point: f32,
    pad: f32,
}

@group(0) @binding(0) var<uniform> view: View;

// Maps a scene position in millimetres to clip space.
fn to_clip(q: vec2<f32>) -> vec2<f32> {
    return q * view.scale + view.offset;
}

// Maps a scene position to pixels measured from the target centre, y up.
fn to_pixels(q: vec2<f32>) -> vec2<f32> {
    return to_clip(q) * 0.5 * view.viewport;
}

// Maps pixels measured from the target centre, y up, to clip space.
fn pixels_to_clip(p: vec2<f32>) -> vec2<f32> {
    return p * 2.0 / view.viewport;
}

// The two triangles of a quad as corners in [-1, 1] on each axis.
fn corner(index: u32) -> vec2<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    return corners[index];
}

struct FillIn {
    @location(0) pos: vec2<f32>,
    @location(1) colour: vec4<f32>,
}

struct FillOut {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
}

@vertex
fn fill_vs(in: FillIn) -> FillOut {
    var out: FillOut;
    out.position = vec4<f32>(to_clip(in.pos), 0.0, 1.0);
    out.colour = in.colour;
    return out;
}

@fragment
fn fill_fs(in: FillOut) -> @location(0) vec4<f32> {
    return in.colour;
}

struct LineIn {
    @location(0) a: vec2<f32>,
    @location(1) b: vec2<f32>,
    @location(2) width: f32,
    @location(3) colour: vec4<f32>,
}

struct LineOut {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    // Pixel offset from the line start: along the line, then across it.
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) length: f32,
    @location(3) @interpolate(flat) half_width: f32,
}

@vertex
fn line_vs(@builtin(vertex_index) vertex: u32, in: LineIn) -> LineOut {
    let a = to_pixels(in.a);
    let b = to_pixels(in.b);
    let delta = b - a;
    let length = length(delta);
    var dir = vec2<f32>(1.0, 0.0);
    if length > 0.0 {
        dir = delta / length;
    }
    let normal = vec2<f32>(-dir.y, dir.x);
    // Half the width plus half a pixel for the anti-aliasing edge.
    let half_width = in.width * view.pixels_per_point * 0.5 + 0.5;
    let c = corner(vertex);
    let along = select(-half_width, length + half_width, c.x > 0.0);
    let across = c.y * half_width;
    let p = a + dir * along + normal * across;
    var out: LineOut;
    out.position = vec4<f32>(pixels_to_clip(p), 0.0, 1.0);
    out.colour = in.colour;
    out.local = vec2<f32>(along, across);
    out.length = length;
    out.half_width = half_width;
    return out;
}

@fragment
fn line_fs(in: LineOut) -> @location(0) vec4<f32> {
    // Capsule distance field: distance to the segment from 0 to length along the first axis.
    let nearest = clamp(in.local.x, 0.0, in.length);
    let d = length(vec2<f32>(in.local.x - nearest, in.local.y));
    // One pixel of anti-aliasing across the edge at half_width - 0.5.
    let coverage = clamp(in.half_width - d, 0.0, 1.0);
    return in.colour * coverage;
}

struct PointIn {
    @location(0) at: vec2<f32>,
    @location(1) radius: f32,
    @location(2) colour: vec4<f32>,
    @location(3) shape: u32,
}

struct PointOut {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) radius: f32,
    @location(3) @interpolate(flat) shape: u32,
}

@vertex
fn point_vs(@builtin(vertex_index) vertex: u32, in: PointIn) -> PointOut {
    let radius = in.radius * view.pixels_per_point;
    let extent = radius + 1.0;
    let local = corner(vertex) * extent;
    var out: PointOut;
    out.position = vec4<f32>(pixels_to_clip(to_pixels(in.at) + local), 0.0, 1.0);
    out.colour = in.colour;
    out.local = local;
    out.radius = radius;
    out.shape = in.shape;
    return out;
}

@fragment
fn point_fs(in: PointOut) -> @location(0) vec4<f32> {
    var coverage = 0.0;
    if in.shape == 1u {
        let d = max(abs(in.local.x), abs(in.local.y));
        coverage = clamp(in.radius + 0.5 - d, 0.0, 1.0);
    } else if in.shape == 2u {
        // A ring one and a half pixels thick whose outer edge is at the radius.
        let d = length(in.local);
        coverage = clamp(0.75 + 0.5 - abs(d - (in.radius - 0.75)), 0.0, 1.0);
    } else {
        let d = length(in.local);
        coverage = clamp(in.radius + 0.5 - d, 0.0, 1.0);
    }
    return in.colour * coverage;
}
