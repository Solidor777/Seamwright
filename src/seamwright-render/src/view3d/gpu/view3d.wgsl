// SPDX-License-Identifier: GPL-3.0-only
// 3D view shaders: lit and shaded solids and cloth and unlit coloured vertices. Positions are world millimetres.

struct View {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;

struct SolidVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec4<f32>,
}

// Solid vertex stage: places a mesh vertex in clip space and passes its world position, normal
// and colour on.
@vertex
fn solid_vs(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec4<f32>,
) -> SolidVertex {
    var out: SolidVertex;
    out.clip = view.view_proj * vec4<f32>(position, 1.0);
    out.world = position;
    out.normal = normal;
    out.colour = colour;
    return out;
}

// Solid fragment stage: Lambert diffuse light at the eye, with a 0.25 ambient floor.
@fragment
fn solid_fs(in: SolidVertex) -> @location(0) vec4<f32> {
    let to_eye = normalize(view.eye.xyz - in.world);
    let shade = 0.25 + 0.75 * max(0.0, dot(normalize(in.normal), to_eye));
    return vec4<f32>(in.colour.rgb * shade, in.colour.a);
}

// Cloth fragment stage: Lambert light as in solid_fs with the normal turned toward the eye, so
// both faces of a sheet are lit alike.
@fragment
fn cloth_fs(in: SolidVertex) -> @location(0) vec4<f32> {
    let to_eye = normalize(view.eye.xyz - in.world);
    let facing = dot(normalize(in.normal), to_eye);
    let shade = 0.25 + 0.75 * abs(facing);
    return vec4<f32>(in.colour.rgb * shade, in.colour.a);
}

// Shaded fragment stage: the colour of the solid with no light term.
@fragment
fn shaded_fs(in: SolidVertex) -> @location(0) vec4<f32> {
    return in.colour;
}

struct FlatVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec4<f32>,
}

// Flat vertex stage: places a grid or gizmo vertex in clip space and passes its colour on.
@vertex
fn flat_vs(
    @location(0) position: vec3<f32>,
    @location(1) colour: vec4<f32>,
) -> FlatVertex {
    var out: FlatVertex;
    out.clip = view.view_proj * vec4<f32>(position, 1.0);
    out.colour = colour;
    return out;
}

// Flat fragment stage: the vertex colour, unshaded.
@fragment
fn flat_fs(in: FlatVertex) -> @location(0) vec4<f32> {
    return in.colour;
}
