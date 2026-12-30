// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the 3D renderer: drawing offscreen on a GPU adapter.

use std::sync::Arc;

use glam::{DMat3, DVec2, DVec3, dvec2, dvec3};
use seamwright_doc::view::DisplayMode;
use seamwright_geom::{Solid, SolidShape};

use super::*;
use crate::fixtures::{block_on, gpu_device};
use crate::view3d::{Camera, Gizmo, GizmoMode, GizmoSnap};

/// The colour a pixel has when nothing is drawn on it.
const CLEAR: [u8; 4] = [0, 0, 0, 255];

/// A 200 mm cube standing on the ground at the origin.
fn cube(selected: bool) -> SceneSolid {
    let shape = SolidShape::Cuboid {
        width: 200.0,
        height: 200.0,
        depth: 200.0,
    };
    SceneSolid {
        solid: Solid::new(shape, DVec3::ZERO, DVec3::ZERO, 1.0).expect("a valid cube"),
        selected,
    }
}

/// A sphere of `radius` mm centred on `centre`.
fn sphere(centre: DVec3, radius: f64, selected: bool) -> SceneSolid {
    let shape = SolidShape::Sphere { radius };
    SceneSolid {
        solid: Solid::new(shape, centre, DVec3::ZERO, 1.0).expect("a valid sphere"),
        selected,
    }
}

/// A scene of `solids` with no gizmo, drawn lit.
fn scene_of(solids: Vec<SceneSolid>) -> View3dScene {
    scene_in(DisplayMode::Lit, solids)
}

/// A scene of `solids` with no gizmo, drawn in `display`.
fn scene_in(display: DisplayMode, solids: Vec<SceneSolid>) -> View3dScene {
    View3dScene {
        document: 1,
        solids,
        solids_change: 1,
        cloths: Vec::new(),
        pins: Vec::new(),
        lines: Vec::new(),
        gizmo: GizmoDrawing::default(),
        display,
    }
}

/// Draws `scene` through `Camera::fixed` into a `size` x `size` pixel `Rgba8Unorm` texture
/// cleared to opaque black, with a depth texture cleared to 1, and returns the pixels as rows of
/// RGBA bytes.
fn render_scene(scene: &View3dScene, size: u32) -> Vec<u8> {
    render_scenes(std::slice::from_ref(scene), size).remove(0)
}

/// Draws each of `scenes` as `render_scene` does, on one device, and returns the pixels of each.
fn render_scenes(scenes: &[View3dScene], size: u32) -> Vec<Vec<u8>> {
    let (device, queue) = gpu_device();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = View3dRenderer::new(&device, format, DEPTH_FORMAT);
    scenes
        .iter()
        .map(|scene| {
            // A preparer per scene: scenes with equal change numbers are still written.
            let set = ScenePreparer::new().prepare(&device, &queue, scene);
            render_on(&device, &queue, &mut renderer, (scene, &set), size)
        })
        .collect()
}

/// Draws `scene`, prepared into `set`, with `renderer` into a fresh target and returns the pixels.
fn render_on(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut View3dRenderer,
    (scene, set): (&View3dScene, &SceneBuffers),
    size: u32,
) -> Vec<u8> {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    renderer.upload_overlay(device, queue, scene);
    renderer.set_camera(
        queue,
        &Camera::fixed(),
        dvec2(f64::from(size), f64::from(size)),
    );
    let extent = wgpu::Extent3d {
        width: size,
        height: size,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen colour"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen depth"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
    let padded_row = (size * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("offscreen readback"),
        size: u64::from(padded_row * size),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("offscreen pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &texture_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        renderer.paint(&mut pass, Some(set));
    }
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: Some(size),
            },
        },
        extent,
    );
    queue.submit([encoder.finish()]);
    let (sender, receiver) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            assert!(sender.send(result).is_ok(), "the readback receiver is gone");
        });
    let polled = device.poll(wgpu::PollType::wait_indefinitely());
    assert!(polled.is_ok(), "device poll failed");
    let mapped = receiver.recv();
    assert!(matches!(mapped, Ok(Ok(()))), "readback map failed");
    let data = readback
        .slice(..)
        .get_mapped_range()
        .expect("the readback buffer is mapped");
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for row in data.chunks_exact(padded_row as usize) {
        pixels.extend_from_slice(&row[..(size * 4) as usize]);
    }
    pixels
}

/// The pixel of a `size` x `size` RGBA image where `Camera::fixed` projects `point`.
fn pixel_at(pixels: &[u8], size: u32, point: DVec3) -> [u8; 4] {
    let screen = Camera::fixed()
        .project(point, dvec2(f64::from(size), f64::from(size)))
        .expect("the point is in front of the camera");
    let (x, y) = (screen.x.floor() as u32, screen.y.floor() as u32);
    let at = ((y * size + x) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

/// The sum of the colour channels of a pixel.
fn brightness(pixel: [u8; 4]) -> u32 {
    pixel[..3].iter().map(|c| u32::from(*c)).sum()
}

/// The shader module and pipelines pass validation on a real device.
#[test]
fn the_shaders_compile_on_the_device() {
    let (device, _queue) = gpu_device();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let renderer = View3dRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, DEPTH_FORMAT);
    let error = block_on(scope.pop());
    assert!(error.is_none(), "validation error: {error:?}");
    drop(renderer);
}

/// Faces turned toward the camera are lit, and the one facing it more squarely is brighter.
#[test]
fn a_cube_draws_lit_faces() {
    let size = 256;
    let pixels = render_scene(&scene_of(vec![cube(false)]), size);
    let front = pixel_at(&pixels, size, dvec3(0.0, 100.0, 100.0));
    let top = pixel_at(&pixels, size, dvec3(0.0, 200.0, 0.0));
    assert!(
        brightness(front) > brightness(CLEAR) + 60,
        "front {front:?}"
    );
    assert!(brightness(top) > brightness(CLEAR) + 60, "top {top:?}");
    assert!(brightness(front) > brightness(top), "{front:?} {top:?}");
}

/// The ground grid has its own colour on its lines and leaves the space between them clear.
#[test]
fn the_ground_grid_draws_outside_the_shapes() {
    let size = 256;
    let pixels = render_scene(&scene_of(vec![cube(false)]), size);
    let on_line = pixel_at(&pixels, size, dvec3(500.0, 0.0, 250.0));
    assert!(
        on_line[..3].iter().all(|c| c.abs_diff(140) <= 8),
        "{on_line:?}"
    );
    let between = pixel_at(&pixels, size, dvec3(550.0, 0.0, 50.0));
    assert_eq!(between, CLEAR);
}

/// A solid nearer the camera hides one behind it whatever the order they are drawn in.
#[test]
fn a_nearer_solid_hides_a_farther_one() {
    let size = 256;
    let behind = sphere(dvec3(0.0, 100.0, -600.0), 400.0, true);
    let [both, alone] = &render_scenes(
        &[scene_of(vec![cube(false), behind]), scene_of(vec![behind])],
        size,
    )[..] else {
        unreachable!("two scenes give two images");
    };
    let covered = pixel_at(both, size, dvec3(0.0, 100.0, 100.0));
    assert!(
        u32::from(covered[0]) < u32::from(covered[1]) + 20,
        "{covered:?}"
    );
    let shown = pixel_at(alone, size, behind.solid.position());
    assert!(u32::from(shown[0]) > u32::from(shown[2]) + 60, "{shown:?}");
}

/// The Move gizmo at (0, 100, 100) mm for a `size` pixel square view, and the middle of its X
/// arrow in millimetres.
fn move_gizmo(size: u32) -> (GizmoDrawing, DVec3) {
    let centre = dvec3(0.0, 100.0, 100.0);
    let gizmo = Gizmo {
        mode: GizmoMode::Move,
        centre,
        axes: DMat3::IDENTITY,
        snap: GizmoSnap::default(),
    };
    let viewport = DVec2::splat(f64::from(size));
    let drawing = gizmo.drawing(&Camera::fixed(), viewport, None);
    let arrow = drawing
        .lines
        .iter()
        .find(|line| {
            let along = line.to - line.from;
            along.x > 0.0 && along.y.abs() < 1e-9 && along.z.abs() < 1e-9
        })
        .expect("the move gizmo has an arrow along X");
    let middle = (arrow.from + arrow.to) / 2.0;
    (drawing, middle)
}

/// The gizmo draws over a solid that is nearer the camera than the gizmo lines.
#[test]
fn the_gizmo_draws_over_the_solids() {
    let size = 256;
    let (drawing, middle) = move_gizmo(size);
    let scene = View3dScene {
        document: 1,
        solids: vec![cube(false)],
        solids_change: 1,
        cloths: Vec::new(),
        pins: Vec::new(),
        lines: Vec::new(),
        gizmo: drawing,
        display: DisplayMode::Lit,
    };
    let pixels = render_scene(&scene, size);
    let shown = pixel_at(&pixels, size, middle);
    assert!(u32::from(shown[0]) > u32::from(shown[1]) + 60, "{shown:?}");
}

/// Wireframe display draws the edges of the cube and leaves the faces as background.
#[test]
fn wireframe_draws_edges_and_leaves_faces_empty() {
    let size = 256;
    let pixels = render_scene(&scene_in(DisplayMode::Wireframe, vec![cube(false)]), size);
    let face = pixel_at(&pixels, size, dvec3(30.0, 150.0, 100.0));
    assert_eq!(face, CLEAR);
    let edge = pixel_at(&pixels, size, dvec3(0.0, 200.0, 100.0));
    assert_ne!(edge, CLEAR);
}

/// Shaded display gives the front and top faces one colour; lit display gives them two.
#[test]
fn shaded_faces_have_one_colour_without_light() {
    let size = 256;
    let front_at = dvec3(0.0, 175.0, 100.0);
    let top_at = dvec3(0.0, 200.0, -50.0);
    let [shaded, lit] = &render_scenes(
        &[
            scene_in(DisplayMode::Shaded, vec![cube(false)]),
            scene_in(DisplayMode::Lit, vec![cube(false)]),
        ],
        size,
    )[..] else {
        unreachable!("two scenes give two images");
    };
    let front = pixel_at(shaded, size, front_at);
    assert_ne!(front, CLEAR);
    assert_eq!(front, pixel_at(shaded, size, top_at));
    assert_ne!(pixel_at(lit, size, front_at), pixel_at(lit, size, top_at));
}

/// Lit display shades the front face with the light at the eye: the front face is neither the
/// background nor its unlit colour.
#[test]
fn lit_draws_as_before() {
    let size = 256;
    let [lit, shaded] = &render_scenes(
        &[
            scene_in(DisplayMode::Lit, vec![cube(false)]),
            scene_in(DisplayMode::Shaded, vec![cube(false)]),
        ],
        size,
    )[..] else {
        unreachable!("two scenes give two images");
    };
    let front = pixel_at(lit, size, dvec3(0.0, 100.0, 100.0));
    assert!(brightness(front) > brightness(CLEAR) + 60, "{front:?}");
    assert!(
        brightness(front) < brightness(pixel_at(shaded, size, dvec3(0.0, 100.0, 100.0))),
        "{front:?}"
    );
}

/// A selected cube draws in the selection colour (red above blue) in every mode, and an
/// unselected one in the body colour (blue above red).
#[test]
fn the_selection_colour_shows_in_every_mode() {
    let size = 256;
    let modes = [
        (DisplayMode::Wireframe, dvec3(0.0, 200.0, 100.0)),
        (DisplayMode::Shaded, dvec3(0.0, 175.0, 100.0)),
        (DisplayMode::Lit, dvec3(0.0, 175.0, 100.0)),
    ];
    let scenes: Vec<View3dScene> = modes
        .iter()
        .flat_map(|(display, _)| {
            [true, false].map(|selected| scene_in(*display, vec![cube(selected)]))
        })
        .collect();
    let images = render_scenes(&scenes, size);
    for (i, (display, at)) in modes.into_iter().enumerate() {
        let picked = pixel_at(&images[2 * i], size, at);
        assert!(
            u32::from(picked[0]) > u32::from(picked[2]) + 40,
            "{display:?} {picked:?}"
        );
        let plain = pixel_at(&images[2 * i + 1], size, at);
        assert!(
            u32::from(plain[2]) > u32::from(plain[0]),
            "{display:?} {plain:?}"
        );
    }
}

/// The ground grid and the gizmo draw over the background in every mode.
#[test]
fn the_grid_and_gizmo_draw_in_every_mode() {
    let size = 256;
    let (drawing, middle) = move_gizmo(size);
    let scenes: Vec<View3dScene> = DisplayMode::ALL
        .iter()
        .map(|display| View3dScene {
            document: 1,
            solids: vec![cube(false)],
            solids_change: 1,
            cloths: Vec::new(),
            pins: Vec::new(),
            lines: Vec::new(),
            gizmo: drawing.clone(),
            display: *display,
        })
        .collect();
    let images = render_scenes(&scenes, size);
    for (display, pixels) in DisplayMode::ALL.into_iter().zip(&images) {
        let grid = pixel_at(pixels, size, dvec3(500.0, 0.0, 250.0));
        assert_ne!(grid, CLEAR, "{display:?} grid");
        let arrow = pixel_at(pixels, size, middle);
        assert_ne!(arrow, CLEAR, "{display:?} gizmo");
    }
}

/// A 400 mm square of cloth standing in the plane z = 0 with its corners at x = -200 and 200 and
/// y = 0 and 400, split along the diagonal from (-200, 0) to (200, 400). `flipped` reverses
/// the winding so the face normal points toward -Z instead of +Z.
fn square_cloth(selected: bool, flipped: bool) -> SceneCloth {
    let triangles = if flipped {
        vec![[0, 2, 1], [0, 3, 2]]
    } else {
        vec![[0, 1, 2], [0, 2, 3]]
    };
    SceneCloth {
        positions: Arc::new(vec![
            dvec3(-200.0, 0.0, 0.0),
            dvec3(200.0, 0.0, 0.0),
            dvec3(200.0, 400.0, 0.0),
            dvec3(-200.0, 400.0, 0.0),
        ]),
        positions_change: 1,
        triangles: Arc::new(triangles),
        mesh_change: 1,
        selected,
    }
}

/// A scene of one cloth drawn in `display`.
fn cloth_scene(display: DisplayMode, cloth: SceneCloth) -> View3dScene {
    View3dScene {
        cloths: vec![cloth],
        display,
        ..View3dScene::default()
    }
}

/// A cloth whose face normal points toward the camera and one whose normal points away both draw
/// in the cloth colour with the same light, so no face is culled and the back face is lit.
#[test]
fn cloth_is_drawn_from_its_front_and_its_back() {
    let size = 256;
    let [front, back] = &render_scenes(
        &[
            cloth_scene(DisplayMode::Lit, square_cloth(false, false)),
            cloth_scene(DisplayMode::Lit, square_cloth(false, true)),
        ],
        size,
    )[..] else {
        unreachable!("two scenes give two images");
    };
    let centre = dvec3(0.0, 200.0, 0.0);
    let from_front = pixel_at(front, size, centre);
    let from_back = pixel_at(back, size, centre);
    assert!(
        from_front[2] > from_front[0] + 30 && brightness(from_front) > brightness(CLEAR) + 60,
        "front {from_front:?}"
    );
    assert_eq!(from_front, from_back);
}

/// A set that held another scene (a selected cube behind a cloth whose mesh has both triangles)
/// draws the scene it is written with next exactly as a new set does: nothing of the scene it held
/// is left in the picture.
#[test]
fn a_set_written_again_draws_what_a_new_set_draws() {
    let size = 128;
    let (device, queue) = gpu_device();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = View3dRenderer::new(&device, format, DEPTH_FORMAT);
    let held = View3dScene {
        solids: vec![cube(true)],
        solids_change: 1,
        ..cloth_scene(DisplayMode::Lit, square_cloth(false, false))
    };
    let mut half = square_cloth(true, false);
    half.triangles = Arc::new(vec![[0, 1, 2]]);
    half.mesh_change = 2;
    half.positions = Arc::new(
        half.positions()
            .iter()
            .map(|p| *p * 0.5)
            .collect::<Vec<_>>(),
    );
    half.positions_change = 2;
    let next = View3dScene {
        solids: vec![sphere(dvec3(250.0, 80.0, 0.0), 80.0, false)],
        solids_change: 2,
        ..cloth_scene(DisplayMode::Lit, half)
    };
    let mut preparer = ScenePreparer::new();
    let set = preparer.prepare(&device, &queue, &held);
    let before = render_on(&device, &queue, &mut renderer, (&held, &set), size);
    drop(set);
    let again = preparer.prepare(&device, &queue, &next);
    assert_eq!(preparer.set_count(), 1);
    let again = render_on(&device, &queue, &mut renderer, (&next, &again), size);
    let new = ScenePreparer::new().prepare(&device, &queue, &next);
    let new = render_on(&device, &queue, &mut renderer, (&next, &new), size);
    assert!(again == new, "the two pictures differ");
    assert!(before != new, "the two scenes draw the same picture");
}

/// A selected cloth draws in the selection colour (red above blue), an unselected one in the cloth
/// colour (blue above red).
#[test]
fn selected_cloth_uses_the_selection_colour() {
    let size = 256;
    let [selected, plain] = &render_scenes(
        &[
            cloth_scene(DisplayMode::Shaded, square_cloth(true, false)),
            cloth_scene(DisplayMode::Shaded, square_cloth(false, false)),
        ],
        size,
    )[..] else {
        unreachable!("two scenes give two images");
    };
    let centre = dvec3(0.0, 200.0, 0.0);
    let chosen = pixel_at(selected, size, centre);
    let normal = pixel_at(plain, size, centre);
    assert!(chosen[0] > chosen[2] + 60, "{chosen:?}");
    assert!(normal[2] > normal[0] + 30, "{normal:?}");
}

/// A pin at the origin draws as a sphere marker in the pin colour (red well above green and
/// blue).
#[test]
fn a_pin_is_drawn_as_a_marker() {
    let size = 256;
    let scene = View3dScene {
        pins: vec![ScenePin {
            at: dvec3(0.0, 100.0, 0.0),
            selected: false,
        }],
        ..View3dScene::default()
    };
    let pixels = render_scene(&scene, size);
    let centre = pixel_at(&pixels, size, dvec3(0.0, 100.0, 0.0));
    assert!(
        centre[0] > centre[1] + 60 && centre[0] > centre[2] + 60,
        "{centre:?}"
    );
}

/// Wireframe draws the cloth's triangle edges in the cloth colour and leaves a triangle's inside
/// as background.
#[test]
fn wireframe_draws_cloth_edges() {
    let size = 256;
    let pixels = render_scene(
        &cloth_scene(DisplayMode::Wireframe, square_cloth(false, false)),
        size,
    );
    let edge = pixel_at(&pixels, size, dvec3(0.0, 400.0, 0.0));
    assert!(edge[2] > edge[0] + 30, "{edge:?}");
    let inside = pixel_at(&pixels, size, dvec3(100.0, 100.0, 0.0));
    assert_eq!(inside, CLEAR);
}

/// The colour of the test line, red: red, green, blue and alpha, each 0 to 1.
const RED_LINE: [f32; 4] = [0.85, 0.20, 0.25, 1.0];

/// A 200 mm line across the view through (0, 100, 0) in `colour`, drawn in `display`, with
/// `solids` in it.
fn line_scene(colour: [f32; 4], display: DisplayMode, solids: Vec<SceneSolid>) -> View3dScene {
    View3dScene {
        solids,
        lines: vec![SceneLine {
            from: dvec3(-100.0, 100.0, 0.0),
            to: dvec3(100.0, 100.0, 0.0),
            colour,
        }],
        display,
        ..View3dScene::default()
    }
}

/// A scene line is drawn in its own colour at the projection of its midpoint, in every display
/// mode: a red line shows red well above green and blue, a green line green.
#[test]
fn a_scene_line_is_drawn_in_its_own_colour() {
    let size = 256;
    let green: [f32; 4] = [0.20, 0.85, 0.25, 1.0];
    for (colour, main, other) in [(RED_LINE, 0, 1), (green, 1, 0)] {
        let scenes: Vec<View3dScene> = DisplayMode::ALL
            .iter()
            .map(|display| line_scene(colour, *display, Vec::new()))
            .collect();
        for pixels in render_scenes(&scenes, size) {
            let middle = pixel_at(&pixels, size, dvec3(0.0, 100.0, 0.0));
            assert!(
                middle[main] > middle[other] + 60 && middle[main] > middle[2] + 60,
                "{middle:?}"
            );
        }
    }
}

/// A sphere in front of the line's midpoint hides it: that pixel is the sphere's, not the
/// line's colour.
#[test]
fn a_scene_line_behind_a_solid_is_hidden() {
    let size = 256;
    let covered = line_scene(
        RED_LINE,
        DisplayMode::Shaded,
        vec![sphere(dvec3(0.0, 100.0, 0.0), 60.0, false)],
    );
    let pixels = render_scene(&covered, size);
    let middle = pixel_at(&pixels, size, dvec3(0.0, 100.0, 0.0));
    assert!(
        !(middle[0] > middle[1] + 60 && middle[0] > middle[2] + 60),
        "{middle:?}"
    );
    assert_ne!(middle, CLEAR);
}
