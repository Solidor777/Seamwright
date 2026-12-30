// SPDX-License-Identifier: GPL-3.0-only
// File: distance.hpp, accd.hpp
// Code: Claude Code and Codex
// Review: Ryoichi Ando (the original's contact address is left out here)
// License: Apache v2.0
// Translated to WGSL, by way of their Rust translations, from src/cpp/contact/distance.hpp and src/cpp/contact/accd.hpp of ppf-contact-solver (https://github.com/st-tech/ppf-contact-solver, commit 5708074184c1e3cd206b08982ada63311f32b6c4); this file changes the original.
//
// The pairs of cloth elements near each other and the smallest time of impact of a move, in
// 32-bit numbers. Positions and moves are metres, relative to the middle of the cloth's bounding
// box.
//
// Each grid is a spatial hash over element boxes (Teschner et al. 2003, "Optimized Spatial Hashing
// for Collision Detection of Deformable Objects"): the entries of each bucket are counted, the
// counts summed into bucket starts (Blelloch 1990, "Prefix Sums and Their Applications") and the
// entries scattered. A pair is taken once, in the first cell that both boxes touch. The swept
// check is the additive check of Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic
// Stiffness". Closest points are as in Ericson 2005, "Real-Time Collision Detection", 5.1.
//
// A 32-bit distance does not tell which side of the closest distance a nearby pair is on. The
// swept check therefore lists a pair that starts within twice the floor above the closest
// distance for the processor, which checks it in 64 bits, and takes a time of impact only for
// the others, which it stops one floor above the closest distance.

struct Params {
    vertices: u32,
    triangles: u32,
    edges: u32,
    // The grid of these values: 0 triangles, 1 edges, 2 vertices.
    grid: u32,
    // Where this grid's buckets, boxes and entries start, and its bucket count.
    bucket_base: u32,
    buckets: u32,
    box_base: u32,
    entry_base: u32,
    // One level of the prefix sum: its first word, its length and the first word of the next.
    scan_offset: u32,
    scan_count: u32,
    scan_next: u32,
    capacity: u32,
    // Lengths in metres.
    cell: f32,
    margin: f32,
    reach: f32,
    closest: f32,
    floor_m: f32,
    swept: u32,
    // Where the exclusion table's row ends and items start in `elements`.
    vt_ends: u32,
    vt_items: u32,
    ee_ends: u32,
    ee_items: u32,
    pad0: u32,
    pad1: u32,
}

@group(0) @binding(0) var<uniform> P: Params;
// The position of each vertex, then the move of each vertex.
@group(0) @binding(1) var<storage, read> points: array<vec4<f32>>;
// The vertices of each triangle, then of each edge, then the exclusion table.
@group(0) @binding(2) var<storage, read> elements: array<u32>;
// The low and the high corner of each element of each grid.
@group(0) @binding(3) var<storage, read_write> boxes: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> counts: array<atomic<u32>>;
// Per entry: the element and its packed cell.
@group(0) @binding(5) var<storage, read_write> entries: array<vec2<u32>>;
// Word 0: the pairs listed. Word 1: the bits of the smallest time of impact.
@group(0) @binding(6) var<storage, read_write> result: array<atomic<u32>>;
// Per pair: the kind (bits 30 and 31) with the first element, then the second element.
@group(0) @binding(7) var<storage, read_write> pairs: array<vec2<u32>>;

// How far past a whole move the swept check looks, in units of the move.
const LOOK_AHEAD: f32 = 1.25;
// The share of the starting gap above the offset that the swept check leaves.
const GAP_REDUCTION: f32 = 0.01;
// The most advances of the swept check for one pair.
const SWEEP_MAX_ITERATIONS: u32 = 4096u;
// The time of impact that stands for a pair too near the closest distance for 32 bits.
const TOO_NEAR: f32 = -1.0;

const VERTEX_TRIANGLE: u32 = 0u;
const VERTEX_EDGE: u32 = 1u;
const VERTEX_VERTEX: u32 = 2u;
const EDGE_EDGE: u32 = 3u;

struct Bounds {
    low: vec3<f32>,
    high: vec3<f32>,
}

fn place(v: u32) -> vec3<f32> {
    return points[v].xyz;
}

fn motion(v: u32) -> vec3<f32> {
    return points[P.vertices + v].xyz;
}

fn triangle(t: u32) -> vec3<u32> {
    return vec3(elements[3u * t], elements[3u * t + 1u], elements[3u * t + 2u]);
}

fn edge(e: u32) -> vec2<u32> {
    let at = 3u * P.triangles + 2u * e;
    return vec2(elements[at], elements[at + 1u]);
}

// The elements of the grid of these values.
fn grid_elements() -> u32 {
    if (P.grid == 0u) { return P.triangles; }
    if (P.grid == 1u) { return P.edges; }
    return P.vertices;
}

// The vertices of element `i` of the grid, the unused places repeating the first.
fn grid_vertices(i: u32) -> vec3<u32> {
    if (P.grid == 0u) { return triangle(i); }
    if (P.grid == 1u) {
        let e = edge(i);
        return vec3(e.x, e.y, e.x);
    }
    return vec3(i);
}

// The box of an element, over its looked-ahead move too in a swept check.
fn bounds_of(ids: vec3<u32>) -> Bounds {
    var low = place(ids.x);
    var high = low;
    for (var k = 0u; k < 3u; k++) {
        let p = place(ids[k]);
        low = min(low, p);
        high = max(high, p);
        if (P.swept == 1u) {
            let q = p + LOOK_AHEAD * motion(ids[k]);
            low = min(low, q);
            high = max(high, q);
        }
    }
    return Bounds(low - vec3(P.margin), high + vec3(P.margin));
}

fn cell_of(p: vec3<f32>) -> vec3<i32> {
    return vec3<i32>(floor(p / P.cell));
}

fn bucket(c: vec3<i32>) -> u32 {
    let u = bitcast<vec3<u32>>(c);
    return ((u.x * 73856093u) ^ (u.y * 19349663u) ^ (u.z * 83492791u)) & (P.buckets - 1u);
}

// The cell in one word, ten bits an axis. The cells of one element differ in it.
fn cell_key(c: vec3<i32>) -> u32 {
    let u = bitcast<vec3<u32>>(c);
    return (u.x & 1023u) | ((u.y & 1023u) << 10u) | ((u.z & 1023u) << 20u);
}

@compute @workgroup_size(64)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < P.buckets) { atomicStore(&counts[P.bucket_base + id.x], 0u); }
}

@compute @workgroup_size(64)
fn count(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= grid_elements()) { return; }
    let b = bounds_of(grid_vertices(i));
    boxes[2u * (P.box_base + i)] = vec4(b.low, 0.0);
    boxes[2u * (P.box_base + i) + 1u] = vec4(b.high, 0.0);
    let low = cell_of(b.low);
    let high = cell_of(b.high);
    for (var x = low.x; x <= high.x; x++) {
        for (var y = low.y; y <= high.y; y++) {
            for (var z = low.z; z <= high.z; z++) {
                atomicAdd(&counts[P.bucket_base + bucket(vec3(x, y, z))], 1u);
            }
        }
    }
}

var<workgroup> sums: array<u32, 256>;

// The exclusive prefix sums of one block of 256 words, and the block's total one level up.
@compute @workgroup_size(256)
fn scan_up(
    @builtin(local_invocation_id) local: vec3<u32>,
    @builtin(workgroup_id) group: vec3<u32>,
) {
    let i = group.x * 256u + local.x;
    var value = 0u;
    if (i < P.scan_count) { value = atomicLoad(&counts[P.scan_offset + i]); }
    sums[local.x] = value;
    workgroupBarrier();
    if (local.x == 0u) {
        var sum = 0u;
        for (var k = 0u; k < 256u; k++) {
            let here = sums[k];
            sums[k] = sum;
            sum += here;
        }
        atomicStore(&counts[P.scan_next + group.x], sum);
    }
    workgroupBarrier();
    if (i < P.scan_count) { atomicStore(&counts[P.scan_offset + i], sums[local.x]); }
}

// Adds to each word the prefix sum of its block, taken from the level above.
@compute @workgroup_size(256)
fn scan_down(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < P.scan_count) {
        let above = atomicLoad(&counts[P.scan_next + id.x / 256u]);
        atomicAdd(&counts[P.scan_offset + id.x], above);
    }
}

// Places the entries; each bucket's start becomes its end.
@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= grid_elements()) { return; }
    let low = cell_of(boxes[2u * (P.box_base + i)].xyz);
    let high = cell_of(boxes[2u * (P.box_base + i) + 1u].xyz);
    for (var x = low.x; x <= high.x; x++) {
        for (var y = low.y; y <= high.y; y++) {
            for (var z = low.z; z <= high.z; z++) {
                let c = vec3(x, y, z);
                let slot = atomicAdd(&counts[P.bucket_base + bucket(c)], 1u);
                entries[P.entry_base + slot] = vec2(i, cell_key(c));
            }
        }
    }
}

// The weights of the point of the line through `a` and `b` nearest `p`.
fn line_weights(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let r = b - a;
    let d = dot(r, r);
    if (d > 0.0) {
        let t = dot(r, p - a) / d;
        return vec2(1.0 - t, t);
    }
    return vec2(0.5);
}

// The squared distance from `p` to the segment from `a` to `b`, square metres.
fn segment_squared(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 {
    var w = line_weights(p, a, b);
    if (w.x > 1.0) { w = vec2(1.0, 0.0); }
    if (w.x < 0.0) { w = vec2(0.0, 1.0); }
    let y = w.x * (a - p) + w.y * (b - p);
    return dot(y, y);
}

// The squared distance from `p` to the triangle `a b c`, square metres.
fn triangle_squared(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> f32 {
    let r0 = b - a;
    let r1 = c - a;
    let q = p - a;
    let a00 = dot(r0, r0);
    let a01 = dot(r0, r1);
    let a11 = dot(r1, r1);
    let det = a00 * a11 - a01 * a01;
    if (det != 0.0) {
        let u = (a11 * dot(r0, q) - a01 * dot(r1, q)) / det;
        let v = (a00 * dot(r1, q) - a01 * dot(r0, q)) / det;
        if (u >= 0.0 && v >= 0.0 && u + v <= 1.0) {
            let y = (1.0 - u - v) * (a - p) + u * (b - p) + v * (c - p);
            return dot(y, y);
        }
    }
    return min(segment_squared(p, a, b), min(segment_squared(p, b, c), segment_squared(p, c, a)));
}

// The squared distance of two edges, square metres: the smallest of the four distances of an end
// to the other edge and of the line solution, improved by four alternating projections, when it
// lies on both edges.
fn edges_squared(a0: vec3<f32>, a1: vec3<f32>, b0: vec3<f32>, b1: vec3<f32>) -> f32 {
    let ends = min(
        min(segment_squared(a0, b0, b1), segment_squared(a1, b0, b1)),
        min(segment_squared(b0, a0, a1), segment_squared(b1, a0, a1)),
    );
    let r0 = a1 - a0;
    let r1 = b1 - b0;
    let q = b0 - a0;
    let m00 = dot(r0, r0);
    let m01 = -dot(r0, r1);
    let m11 = dot(r1, r1);
    let det = m00 * m11 - m01 * m01;
    if (det == 0.0) { return ends; }
    let y = vec2(dot(r0, q), -dot(r1, q));
    var s = (m11 * y.x - m01 * y.y) / det;
    var t = (m00 * y.y - m01 * y.x) / det;
    for (var k = 0u; k < 4u; k++) {
        s = line_weights(r1 * t, a0 - b0, a1 - b0).y;
        t = line_weights(r0 * s, b0 - a0, b1 - a0).y;
    }
    if (s < 0.0 || s > 1.0 || t < 0.0 || t > 1.0) { return ends; }
    let d = q + t * r1 - s * r0;
    return min(ends, dot(d, d));
}

// The squared distance of a pair of `kind` with the vertex positions `x`, square metres.
fn squared(kind: u32, x: array<vec3<f32>, 4>) -> f32 {
    switch kind {
        case VERTEX_TRIANGLE: {
            return triangle_squared(x[0], x[1], x[2], x[3]);
        }
        case VERTEX_EDGE: {
            return segment_squared(x[0], x[1], x[2]);
        }
        case VERTEX_VERTEX: {
            let d = x[0] - x[1];
            return dot(d, d);
        }
        default: {
            return edges_squared(x[0], x[1], x[2], x[3]);
        }
    }
}

// The first time, in units of the move and at most LOOK_AHEAD, at which the distance of a vertex
// and triangle or of two edges falls to the offset plus the reduction, the offset being the floor
// above the closest distance; worked out about the pair's centre at a size near 1. TOO_NEAR for a
// pair that starts within twice the floor above the closest distance.
fn time_of_impact(kind: u32, v: vec4<u32>) -> f32 {
    var x: array<vec3<f32>, 4>;
    var d: array<vec3<f32>, 4>;
    var mean_x = vec3(0.0);
    var mean_d = vec3(0.0);
    for (var k = 0u; k < 4u; k++) {
        x[k] = place(v[k]);
        d[k] = motion(v[k]);
        mean_x += 0.25 * x[k];
        mean_d += 0.25 * d[k];
    }
    var size = 0.0;
    for (var k = 0u; k < 4u; k++) {
        x[k] -= mean_x;
        d[k] -= mean_d;
        let a = abs(x[k]);
        let b = abs(x[k] + LOOK_AHEAD * d[k]);
        size = max(size, max(max(a.x, max(a.y, a.z)), max(b.x, max(b.y, b.z))));
    }
    // Four vertices at one point touch.
    if (size == 0.0) { return TOO_NEAR; }
    let scale = 0.99 / size;
    for (var k = 0u; k < 4u; k++) {
        x[k] *= scale;
        d[k] *= scale;
    }
    let start = sqrt(squared(kind, x));
    let distance = start / scale;
    if (!(distance > P.closest + 2.0 * P.floor_m)) { return TOO_NEAR; }
    let offset = (P.closest + P.floor_m) * scale;
    var u = 0.0;
    for (var i = 0u; i < 4u; i++) {
        for (var j = i + 1u; j < 4u; j++) {
            let r = d[i] - d[j];
            u = max(u, dot(r, r));
        }
    }
    u = sqrt(u);
    if (u == 0.0) { return LOOK_AHEAD; }
    let eps = GAP_REDUCTION * (start - offset);
    let goal = eps + offset;
    var toi = 0.0;
    for (var iteration = 0u; iteration < SWEEP_MAX_ITERATIONS; iteration++) {
        var y: array<vec3<f32>, 4>;
        for (var k = 0u; k < 4u; k++) { y[k] = x[k] + toi * d[k]; }
        let d2 = squared(kind, y);
        let gap = (d2 - goal * goal) / (sqrt(d2) + goal);
        if ((LOOK_AHEAD - toi) * u < gap - eps) { return LOOK_AHEAD; }
        if (toi > 0.0 && gap * gap < eps * eps) { break; }
        let advanced = toi + gap / u;
        if (advanced == toi) { break; }
        toi = advanced;
        if (toi > LOOK_AHEAD) { return LOOK_AHEAD; }
    }
    return select(0.0, toi, toi > 0.0);
}

// Whether the exclusion table holds `other` in the row of `first`.
fn excluded(kind: u32, first: u32, other: u32) -> bool {
    var ends = P.vt_ends;
    var items = P.vt_items;
    if (kind == EDGE_EDGE) {
        ends = P.ee_ends;
        items = P.ee_items;
    }
    var low = 0u;
    if (first > 0u) { low = elements[ends + first - 1u]; }
    var high = elements[ends + first];
    while (low < high) {
        let middle = (low + high) / 2u;
        let found = elements[items + middle];
        if (found == other) { return true; }
        if (found < other) {
            low = middle + 1u;
        } else {
            high = middle;
        }
    }
    return false;
}

// Appends the pair to the list; past its capacity the pair is only counted.
fn list_pair(kind: u32, first: u32, other: u32) {
    let slot = atomicAdd(&result[0], 1u);
    if (slot < P.capacity) { pairs[slot] = vec2((kind << 30u) | first, other); }
}

// Lists the pair when it lies within the reach. In a swept check it takes the pair's time of
// impact, or lists a pair that is too near for one.
fn visit(kind: u32, first: u32, other: u32, v: vec4<u32>) {
    if (P.swept == 1u) {
        if (excluded(kind, first, other)) { return; }
        let toi = time_of_impact(kind, v);
        if (toi == TOO_NEAR) {
            list_pair(kind, first, other);
            return;
        }
        var bits = bitcast<u32>(toi);
        // A NaN and a negative number have bits above those of LOOK_AHEAD; a float comparison
        // may be compiled as if there were no NaN.
        if (bits > bitcast<u32>(LOOK_AHEAD)) { bits = 0u; }
        atomicMin(&result[1], bits);
        return;
    }
    let origin = place(v.x);
    var x: array<vec3<f32>, 4>;
    for (var k = 0u; k < 4u; k++) { x[k] = place(v[k]) - origin; }
    if (squared(kind, x) < P.reach * P.reach) { list_pair(kind, first, other); }
}

// Visits each element of the grid whose box overlaps the box of the element `own`, the `first`
// of its own kind, in the first cell the two boxes share.
fn query(kind: u32, first: u32, own: vec3<u32>) {
    let q = bounds_of(own);
    let low = cell_of(q.low);
    let high = cell_of(q.high);
    for (var x = low.x; x <= high.x; x++) {
        for (var y = low.y; y <= high.y; y++) {
            for (var z = low.z; z <= high.z; z++) {
                let c = vec3(x, y, z);
                let h = bucket(c);
                var start = 0u;
                if (h > 0u) { start = atomicLoad(&counts[P.bucket_base + h - 1u]); }
                let end = atomicLoad(&counts[P.bucket_base + h]);
                let key = cell_key(c);
                for (var n = start; n < end; n++) {
                    let entry = entries[P.entry_base + n];
                    if (entry.y != key) { continue; }
                    let other = entry.x;
                    if (kind == VERTEX_VERTEX && other >= first) { continue; }
                    if (kind == EDGE_EDGE && other <= first) { continue; }
                    let b_low = boxes[2u * (P.box_base + other)].xyz;
                    let b_high = boxes[2u * (P.box_base + other) + 1u].xyz;
                    if (any(q.low > b_high) || any(b_low > q.high)) { continue; }
                    if (any(max(cell_of(b_low), low) != c)) { continue; }
                    let ids = grid_vertices(other);
                    if (any(ids == vec3(own.x)) || any(ids == vec3(own.y))
                        || any(ids == vec3(own.z))) {
                        continue;
                    }
                    var v = vec4(own.x, ids.x, ids.y, ids.z);
                    if (kind == EDGE_EDGE) { v = vec4(own.x, own.y, ids.x, ids.y); }
                    visit(kind, first, other, v);
                }
            }
        }
    }
}

@compute @workgroup_size(64)
fn vertex_triangle(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < P.vertices) { query(VERTEX_TRIANGLE, id.x, vec3(id.x)); }
}

@compute @workgroup_size(64)
fn vertex_edge(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < P.vertices) { query(VERTEX_EDGE, id.x, vec3(id.x)); }
}

@compute @workgroup_size(64)
fn vertex_vertex(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < P.vertices) { query(VERTEX_VERTEX, id.x, vec3(id.x)); }
}

@compute @workgroup_size(64)
fn edge_edge(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < P.edges) {
        let e = edge(id.x);
        query(EDGE_EDGE, id.x, vec3(e.x, e.y, e.x));
    }
}
