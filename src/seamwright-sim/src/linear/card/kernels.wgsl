// SPDX-License-Identifier: GPL-3.0-only
// Preconditioned conjugate gradients on a symmetric matrix of 3 by 3 blocks, in 32-bit numbers.
// Source of the method: Shewchuk 1994, "An introduction to the conjugate gradient method without
// the agonizing pain". The preconditioner is block Jacobi, the inverse of each diagonal block
// (Saad 2003, "Iterative Methods for Sparse Linear Systems", 2nd edition, section 10.2), since
// each vertex applies it without reading another vertex's residual.
//
// A kernel does no work once `done` is not 0, so the iterations recorded after a solve has ended
// change nothing. A kernel with a barrier does not return before it, because control flow that
// depends on a storage value must reach every barrier alike.

/// The scalars of a solve. `done` is 1 when the residual met `reduction` and 2 when the curvature
/// is not above 0.
struct State {
    n: u32,
    nnz: u32,
    groups: u32,
    done: u32,
    iterations: u32,
    rz: f32,
    /// The step length, and from `beta_step` to `direction` the weight of the last direction.
    alpha: f32,
    rr: f32,
    target_rr: f32,
    reduction: f32,
}

/// Where each block row starts and the end of the last (n + 1), then the column of each block.
@group(0) @binding(0) var<storage, read> pattern: array<u32>;
/// 9 numbers per block, column by column, then 9 per inverse diagonal block.
@group(0) @binding(1) var<storage, read> mat: array<f32>;
/// The vectors x, r, p, q and z, each 3 n numbers.
@group(0) @binding(2) var<storage, read_write> vecs: array<f32>;
/// Two partial sums per workgroup.
@group(0) @binding(3) var<storage, read_write> partial: array<f32>;
@group(0) @binding(4) var<storage, read_write> st: State;

/// The terms of the first sum of one workgroup.
var<workgroup> wa: array<f32, 64>;
/// The terms of the second sum of one workgroup.
var<workgroup> wb: array<f32, 64>;

/// The places of the vectors in `vecs`.
const X: u32 = 0u;
const R: u32 = 1u;
const P: u32 = 2u;
const Q: u32 = 3u;
const Z: u32 = 4u;

/// The entry of vector `slot` at vertex `i`.
fn load(slot: u32, i: u32) -> vec3<f32> {
    let k = 3u * (slot * st.n + i);
    return vec3<f32>(vecs[k], vecs[k + 1u], vecs[k + 2u]);
}

/// Writes the entry of vector `slot` at vertex `i`.
fn store(slot: u32, i: u32, v: vec3<f32>) {
    let k = 3u * (slot * st.n + i);
    vecs[k] = v.x;
    vecs[k + 1u] = v.y;
    vecs[k + 2u] = v.z;
}

/// The block whose first number is at `at`.
fn block(at: u32) -> mat3x3<f32> {
    return mat3x3<f32>(
        mat[at], mat[at + 1u], mat[at + 2u],
        mat[at + 3u], mat[at + 4u], mat[at + 5u],
        mat[at + 6u], mat[at + 7u], mat[at + 8u],
    );
}

/// The residual `r` of vertex `i` times the inverse of its diagonal block.
fn precondition(i: u32, r: vec3<f32>) -> vec3<f32> {
    return block(9u * (st.nnz + i)) * r;
}

/// The two sums over every workgroup's partial sums.
fn sums() -> vec2<f32> {
    var s = vec2<f32>(0.0);
    for (var k = 0u; k < st.groups; k++) {
        s += vec2<f32>(partial[2u * k], partial[2u * k + 1u]);
    }
    return s;
}

/// Starts from x = 0 with the residual in `r`.
@compute @workgroup_size(64)
fn init(@builtin(global_invocation_id) g: vec3<u32>, @builtin(local_invocation_id) l: vec3<u32>,
        @builtin(workgroup_id) w: vec3<u32>) {
    let i = g.x;
    var a = 0.0;
    var b = 0.0;
    if (i < st.n) {
        let r = load(R, i);
        let z = precondition(i, r);
        store(X, i, vec3<f32>(0.0));
        store(Z, i, z);
        store(P, i, z);
        a = dot(r, z);
        b = dot(r, r);
    }
    wa[l.x] = a;
    wb[l.x] = b;
    workgroupBarrier();
    if (l.x == 0u) {
        var sa = 0.0;
        var sb = 0.0;
        for (var k = 0u; k < 64u; k++) {
            sa += wa[k];
            sb += wb[k];
        }
        partial[2u * w.x] = sa;
        partial[2u * w.x + 1u] = sb;
    }
}

/// Sets the scalars of the start; a residual of zero is met at once.
@compute @workgroup_size(1)
fn init_reduce() {
    let s = sums();
    st.rz = s.x;
    st.rr = s.y;
    st.target_rr = st.reduction * st.reduction * s.y;
    st.done = select(0u, 1u, s.y <= 0.0);
}

/// q = A p, and the partial sums of p . q.
@compute @workgroup_size(64)
fn spmv(@builtin(global_invocation_id) g: vec3<u32>, @builtin(local_invocation_id) l: vec3<u32>,
        @builtin(workgroup_id) w: vec3<u32>) {
    let i = g.x;
    let run = st.done == 0u;
    var a = 0.0;
    if (run && i < st.n) {
        var q = vec3<f32>(0.0);
        let end = pattern[i + 1u];
        for (var k = pattern[i]; k < end; k++) {
            q += block(9u * k) * load(P, pattern[st.n + 1u + k]);
        }
        store(Q, i, q);
        a = dot(load(P, i), q);
    }
    wa[l.x] = a;
    workgroupBarrier();
    if (l.x == 0u && run) {
        var sa = 0.0;
        for (var k = 0u; k < 64u; k++) {
            sa += wa[k];
        }
        partial[2u * w.x] = sa;
        partial[2u * w.x + 1u] = 0.0;
    }
}

/// The step length, unless the curvature p . q is not above 0.
@compute @workgroup_size(1)
fn alpha_step() {
    if (st.done != 0u) {
        return;
    }
    let pq = sums().x;
    if (!(pq > 0.0)) {
        st.done = 2u;
        return;
    }
    st.alpha = st.rz / pq;
}

/// Moves x and r by the step, preconditions r, and takes the partial sums of r . z and r . r.
@compute @workgroup_size(64)
fn update(@builtin(global_invocation_id) g: vec3<u32>, @builtin(local_invocation_id) l: vec3<u32>,
          @builtin(workgroup_id) w: vec3<u32>) {
    let i = g.x;
    let run = st.done == 0u;
    var a = 0.0;
    var b = 0.0;
    if (run && i < st.n) {
        store(X, i, load(X, i) + st.alpha * load(P, i));
        let r = load(R, i) - st.alpha * load(Q, i);
        store(R, i, r);
        let z = precondition(i, r);
        store(Z, i, z);
        a = dot(r, z);
        b = dot(r, r);
    }
    wa[l.x] = a;
    wb[l.x] = b;
    workgroupBarrier();
    if (l.x == 0u && run) {
        var sa = 0.0;
        var sb = 0.0;
        for (var k = 0u; k < 64u; k++) {
            sa += wa[k];
            sb += wb[k];
        }
        partial[2u * w.x] = sa;
        partial[2u * w.x + 1u] = sb;
    }
}

/// Counts the iteration, sets the weight of the last direction and tests the residual.
@compute @workgroup_size(1)
fn beta_step() {
    if (st.done != 0u) {
        return;
    }
    let s = sums();
    st.alpha = s.x / st.rz;
    st.rz = s.x;
    st.rr = s.y;
    st.iterations += 1u;
    if (s.y <= st.target_rr) {
        st.done = 1u;
    }
}

/// p = z + beta p.
@compute @workgroup_size(64)
fn direction(@builtin(global_invocation_id) g: vec3<u32>) {
    let i = g.x;
    if (st.done != 0u || i >= st.n) {
        return;
    }
    store(P, i, load(Z, i) + st.alpha * load(P, i));
}
