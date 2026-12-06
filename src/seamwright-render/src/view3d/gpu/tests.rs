// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the 3D renderer: drawing offscreen on a GPU adapter.

use glam::{DMat3, DVec2, DVec3, dvec2, dvec3};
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

/// A scene of `solids` with no gizmo.
fn scene_of(solids: Vec<SceneSolid>) -> View3dScene {
    View3dScene {
        solids,
        gizmo: GizmoDrawing::default(),
    }
}

/// Draws `scene` through `Camera::fixed` into a `size` x `size` pixel `Rgba8Unorm` texture
/// cleared to opaque black, with a depth texture cleared to 1, and returns the pixels as rows of
/// RGBA bytes.
fn render_scene(scene: &View3dScene, size: u32) -> Vec<u8> {
    let (device, queue) = gpu_device();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = View3dRenderer::new(&device, format, DEPTH_FORMAT);
    renderer.upload(&device, &queue, scene);
    renderer.set_camera(
        &queue,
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
        renderer.paint(&mut pass);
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
    let both = render_scene(&scene_of(vec![cube(false), behind]), size);
    let covered = pixel_at(&both, size, dvec3(0.0, 100.0, 100.0));
    assert!(
        u32::from(covered[0]) < u32::from(covered[1]) + 20,
        "{covered:?}"
    );
    let alone = render_scene(&scene_of(vec![behind]), size);
    let shown = pixel_at(&alone, size, behind.solid.position());
    assert!(u32::from(shown[0]) > u32::from(shown[2]) + 60, "{shown:?}");
}

/// The gizmo draws over a solid that is nearer the camera than the gizmo lines.
#[test]
fn the_gizmo_draws_over_the_solids() {
    let size = 256;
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
    let scene = View3dScene {
        solids: vec![cube(false)],
        gizmo: drawing,
    };
    let pixels = render_scene(&scene, size);
    let shown = pixel_at(&pixels, size, middle);
    assert!(u32::from(shown[0]) > u32::from(shown[1]) + 60, "{shown:?}");
}
