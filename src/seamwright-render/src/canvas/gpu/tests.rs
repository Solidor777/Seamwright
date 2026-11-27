// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the canvas renderer: byte packing on the CPU, drawing on a GPU adapter.

use std::cell::RefCell;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use glam::{DVec2, dvec2};

use super::*;
use crate::canvas::Rgba;

thread_local! {
    /// The device that `block_on` polls between future polls on this thread.
    static POLLED_DEVICE: RefCell<Option<wgpu::Device>> = const { RefCell::new(None) };
}

/// Requests a device from the first adapter wgpu offers, then from the fallback (software)
/// adapter; remembers the device for `block_on` on this thread.
fn test_device() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::default();
    for force_fallback_adapter in [false, true] {
        let options = wgpu::RequestAdapterOptions {
            force_fallback_adapter,
            ..wgpu::RequestAdapterOptions::default()
        };
        let Ok(adapter) = block_on(instance.request_adapter(&options)) else {
            continue;
        };
        if let Ok((device, queue)) =
            block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        {
            POLLED_DEVICE.with(|d| *d.borrow_mut() = Some(device.clone()));
            return (device, queue);
        }
    }
    panic!("no GPU adapter; on Linux install the Mesa software Vulkan driver");
}

/// Runs `f` to completion by polling it with a no-op waker and polling the thread's device
/// between attempts.
fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = f.as_mut().poll(&mut cx) {
            return value;
        }
        POLLED_DEVICE.with(|d| {
            if let Some(device) = d.borrow().as_ref() {
                assert!(
                    device.poll(wgpu::PollType::Poll).is_ok(),
                    "device poll failed"
                );
            }
        });
        std::thread::yield_now();
    }
}

/// A scene of one square of side `side` mm with its lower-left corner at `corner`, filled with
/// `colour`.
fn square_scene(corner: DVec2, side: f64, colour: Rgba) -> CanvasScene {
    let at = |dx: f64, dy: f64| FillVertex {
        pos: [(corner.x + dx) as f32, (corner.y + dy) as f32],
        colour,
    };
    CanvasScene {
        fills: vec![
            at(0.0, 0.0),
            at(side, 0.0),
            at(side, side),
            at(0.0, 0.0),
            at(side, side),
            at(0.0, side),
        ],
        ..CanvasScene::default()
    }
}

/// A scene of one line from `a` to `b` mm, `width` points wide, in `colour`.
fn line_scene(a: DVec2, b: DVec2, width: f32, colour: Rgba) -> CanvasScene {
    CanvasScene {
        lines: vec![LineInstance {
            a: [a.x as f32, a.y as f32],
            b: [b.x as f32, b.y as f32],
            width,
            colour,
        }],
        ..CanvasScene::default()
    }
}

/// Draws `scene` seen through `view` into a `size` x `size` pixel `Rgba8UnormSrgb` texture
/// cleared to opaque white, at one pixel per point, and returns the pixels as rows of RGBA bytes.
fn render_offscreen(scene: &CanvasScene, view: &Viewport, size: u32) -> Vec<u8> {
    let (device, queue) = test_device();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = CanvasRenderer::new(&device, format);
    renderer.upload(&device, &queue, Layer::Document, scene);
    renderer.set_view(
        &queue,
        Layer::Document,
        &ViewUniform::new(view, scene.origin, 1.0),
    );
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen target"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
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
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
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
        wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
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

/// Whether the pixel at column `x`, row `y` of a `width`-pixel-wide RGBA image is within
/// `tolerance` of `rgba` on every channel.
fn pixel_near(px: &[u8], width: u32, x: u32, y: u32, rgba: [u8; 4], tolerance: u8) -> bool {
    let at = ((y * width + x) * 4) as usize;
    px[at..at + 4]
        .iter()
        .zip(rgba)
        .all(|(got, want)| got.abs_diff(want) <= tolerance)
}

/// Fill, line, point and uniform bytes have the sizes the shaders read.
#[test]
fn byte_packing_matches_the_shader_layout() {
    let c = Rgba([1, 2, 3, 4]);
    assert_eq!(
        fill_bytes(&[FillVertex {
            pos: [1.0, 2.0],
            colour: c
        }])
        .len(),
        12
    );
    assert_eq!(
        line_bytes(&[LineInstance {
            a: [0.0; 2],
            b: [1.0; 2],
            width: 2.0,
            colour: c
        }])
        .len(),
        24
    );
    let p = point_bytes(&[PointInstance {
        at: [0.0; 2],
        radius: 3.0,
        colour: c,
        shape: PointShape::Ring,
    }]);
    assert_eq!(p.len(), 20);
    assert_eq!(&p[16..20], &2u32.to_ne_bytes());
    let u = ViewUniform::new(
        &Viewport {
            centre: dvec2(10.0, 0.0),
            zoom: 2.0,
            size: dvec2(100.0, 50.0),
        },
        DVec2::ZERO,
        1.0,
    );
    assert_eq!(u.to_bytes().len(), 32);
    assert_eq!(u.scale, [0.04, 0.08]);
    assert_eq!(u.offset, [-0.4, 0.0]);
}

/// The shader module and pipelines pass validation on a real device.
#[test]
fn the_shaders_compile_on_the_device() {
    let (device, _queue) = test_device();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let renderer = CanvasRenderer::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
    let error = block_on(scope.pop());
    assert!(error.is_none(), "validation error: {error:?}");
    drop(renderer);
}

/// A filled square covers its pixels and leaves the background alone.
#[test]
fn a_filled_square_draws_where_it_should() {
    let scene = square_scene(dvec2(-10.0, -10.0), 20.0, Rgba([0, 0, 255, 255]));
    let view = Viewport {
        centre: DVec2::ZERO,
        zoom: 1.0,
        size: dvec2(64.0, 64.0),
    };
    let px = render_offscreen(&scene, &view, 64);
    assert!(pixel_near(&px, 64, 32, 32, [0, 0, 255, 255], 2));
    assert!(pixel_near(&px, 64, 2, 2, [255, 255, 255, 255], 2));
}

/// A line keeps its width in pixels whatever the zoom.
#[test]
fn lines_keep_their_pixel_width_at_any_zoom() {
    for zoom in [1.0, 100.0] {
        let scene = line_scene(
            dvec2(-1000.0, 0.0),
            dvec2(1000.0, 0.0),
            3.0,
            Rgba([0, 0, 0, 255]),
        );
        let view = Viewport {
            centre: DVec2::ZERO,
            zoom,
            size: dvec2(64.0, 64.0),
        };
        let px = render_offscreen(&scene, &view, 64);
        let dark = (0..64)
            .filter(|y| pixel_near(&px, 64, 32, *y, [0, 0, 0, 255], 96))
            .count();
        assert!((2..=4).contains(&dark), "zoom {zoom}: {dark}");
    }
}
