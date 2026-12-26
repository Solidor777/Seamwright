// SPDX-License-Identifier: GPL-3.0-only
//! A graphics device of its own, the buffers of one row structure on it, and the inner solve that
//! the kernels run there.
//!
//! The device has wgpu's default limits and no features. An error of the device never panics: the
//! first text is kept, and every later call on the device returns it.

use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, OnceLock, mpsc};
use std::task::{Context, Poll, Waker};

use crate::cloth_contact::card::ContactKernels;

/// The most iterations in one submission. The state is read back after each, so a solve that has
/// ended wastes at most the rest of one submission.
const BATCH: u32 = 32;

/// The invocations of one workgroup of a per-vertex kernel.
const WORKGROUP: u32 = 64;

/// The size of the state of a solve, in bytes: ten words of four.
const STATE_BYTES: u64 = 40;

/// The entry points of the kernels, in the order of the constants below.
const ENTRIES: [&str; 7] = [
    "init",
    "init_reduce",
    "spmv",
    "alpha_step",
    "update",
    "beta_step",
    "direction",
];

/// The kernels of the start of a solve, each with whether it runs once per vertex.
const START: [(usize, bool); 2] = [(0, true), (1, false)];

/// The kernels of one iteration, each with whether it runs once per vertex.
const ITERATION: [(usize, bool); 5] = [(2, true), (3, false), (4, true), (5, false), (6, true)];

/// Runs `f` to completion by polling it with a no-op waker. It suits the requests of an adapter
/// and of a device, which complete without the device being polled.
pub(crate) fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = f.as_mut().poll(&mut cx) {
            return value;
        }
        std::thread::yield_now();
    }
}

/// A graphics device with the pipelines of the solve.
pub(crate) struct CardDevice {
    /// The device.
    pub(crate) device: wgpu::Device,
    /// Its queue.
    pub(crate) queue: wgpu::Queue,
    /// One pipeline per entry of `ENTRIES`.
    pipelines: [wgpu::ComputePipeline; 7],
    /// The layout of the buffers of one system.
    layout: wgpu::BindGroupLayout,
    /// The first error or loss of the device.
    failure: Arc<OnceLock<String>>,
    /// The kernels of cloth contact, compiled at the first contact call.
    contact: OnceLock<ContactKernels>,
}

/// The buffers of one row structure. `group` keeps alive those that are not named here.
pub(crate) struct CardSystem {
    /// The number of block rows.
    vertices: u32,
    /// The number of blocks.
    blocks: u32,
    /// The workgroups of a per-vertex kernel.
    groups: u32,
    /// The blocks, then the inverses of the diagonal blocks.
    values: wgpu::Buffer,
    /// The vectors x, r, p, q and z.
    vectors: wgpu::Buffer,
    /// The state of the solve.
    state: wgpu::Buffer,
    /// Where the state is read back.
    state_read: wgpu::Buffer,
    /// Where x is read back.
    x_read: wgpu::Buffer,
    /// The buffers as the kernels bind them.
    group: wgpu::BindGroup,
}

/// Why the card did not do what was asked.
pub(crate) enum CardError {
    /// The matrix passes a limit of the device.
    TooLarge,
    /// The device failed; the text is the device's own.
    Failed(String),
}

/// How an inner solve ended.
pub(crate) enum InnerEnd {
    /// The residual met the asked reduction.
    Met,
    /// The curvature of a search direction was not above 0.
    Broke,
    /// The iterations reached their limit.
    Cap,
}

/// The answer of an inner solve.
pub(crate) struct InnerSolve {
    /// How the solve ended.
    pub(crate) end: InnerEnd,
    /// The iterations that ran.
    pub(crate) iterations: u32,
    /// The solution, three numbers per vertex.
    pub(crate) x: Vec<f32>,
}

/// A storage binding of the kernels at `binding`.
pub(crate) fn storage(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl CardDevice {
    /// A device of `adapter` with its pipelines, or the reason there is none.
    pub(crate) fn open(adapter: &wgpu::Adapter) -> Result<CardDevice, String> {
        let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|error| error.to_string())?;
        let failure = Arc::new(OnceLock::new());
        // A later text follows from the first, so `set` refusing it loses nothing.
        let slot = Arc::clone(&failure);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            slot.get_or_init(|| error.to_string());
        }));
        let slot = Arc::clone(&failure);
        device.set_device_lost_callback(move |reason, message| {
            slot.get_or_init(|| format!("device lost ({reason:?}): {message}"));
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("card solve"),
            source: wgpu::ShaderSource::Wgsl(include_str!("kernels.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("card solve"),
            entries: &[
                storage(0, true),
                storage(1, true),
                storage(2, false),
                storage(3, false),
                storage(4, false),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("card solve"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = ENTRIES.map(|entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        });
        let card = CardDevice {
            device,
            queue,
            pipelines,
            layout,
            failure,
            contact: OnceLock::new(),
        };
        match card.failure.get() {
            Some(text) => Err(text.clone()),
            None => Ok(card),
        }
    }

    /// The kernels of cloth contact, compiled by the first call.
    pub(crate) fn contact_kernels(&self) -> &ContactKernels {
        self.contact
            .get_or_init(|| ContactKernels::new(&self.device))
    }

    /// Destroys the device.
    #[cfg(test)]
    pub(crate) fn destroy(&self) {
        self.device.destroy();
    }

    /// The buffers for the matrix whose row `i` owns the blocks
    /// `starts[i]..starts[i + 1]`, each in the column that `columns` gives.
    pub(crate) fn system(&self, starts: &[u32], columns: &[u32]) -> Result<CardSystem, CardError> {
        let vertices = starts.len() as u64 - 1;
        let blocks = columns.len() as u64;
        let groups = vertices.div_ceil(u64::from(WORKGROUP));
        let pattern_bytes = 4 * (starts.len() as u64 + blocks);
        let values_bytes = 36 * (blocks + vertices);
        let vectors_bytes = 60 * vertices;
        let partial_bytes = 8 * groups;
        let limits = self.device.limits();
        let largest = pattern_bytes
            .max(values_bytes)
            .max(vectors_bytes)
            .max(partial_bytes)
            .max(STATE_BYTES);
        if largest > limits.max_storage_buffer_binding_size
            || groups > u64::from(limits.max_compute_workgroups_per_dimension)
        {
            return Err(CardError::TooLarge);
        }
        use wgpu::BufferUsages as Usage;
        let sent = Usage::STORAGE | Usage::COPY_DST;
        let read_back = Usage::MAP_READ | Usage::COPY_DST;
        let pattern = self.buffer(pattern_bytes, sent);
        let values = self.buffer(values_bytes, sent);
        let vectors = self.buffer(vectors_bytes, sent | Usage::COPY_SRC);
        let partial = self.buffer(partial_bytes, Usage::STORAGE);
        let state = self.buffer(STATE_BYTES, sent | Usage::COPY_SRC);
        let entries: Vec<_> = [&pattern, &values, &vectors, &partial, &state]
            .iter()
            .zip(0..)
            .map(|(buffer, binding)| wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            })
            .collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("card solve"),
            layout: &self.layout,
            entries: &entries,
        });
        self.write(&pattern, 0, starts.iter().chain(columns).copied());
        let system = CardSystem {
            vertices: vertices as u32,
            blocks: blocks as u32,
            groups: groups as u32,
            values,
            vectors,
            state,
            state_read: self.buffer(STATE_BYTES, read_back),
            x_read: self.buffer(12 * vertices, read_back),
            group,
        };
        self.healthy()?;
        Ok(system)
    }

    /// Sends the matrix: 9 numbers per block, column by column, in the order of the columns, then
    /// 9 per vertex for the inverse of its diagonal block.
    pub(crate) fn send_matrix(&self, system: &CardSystem, values: &[f32]) -> Result<(), CardError> {
        self.write(&system.values, 0, values.iter().map(|v| v.to_bits()));
        self.healthy()
    }

    /// Solves the matrix of `system` times x = `residual` from x = 0, until the residual has
    /// shrunk by the factor `reduction` or `max_iterations` have run. `residual` holds 3 numbers
    /// per vertex, in newtons.
    pub(crate) fn solve(
        &self,
        system: &CardSystem,
        residual: &[f32],
        reduction: f32,
        max_iterations: u32,
    ) -> Result<InnerSolve, CardError> {
        let residual_at = 12 * u64::from(system.vertices);
        self.write(
            &system.vectors,
            residual_at,
            residual.iter().map(|v| v.to_bits()),
        );
        // The fields of the kernels' `State`, in order.
        let state = [
            system.vertices,
            system.blocks,
            system.groups,
            0,
            0,
            0,
            0,
            0,
            0,
            reduction.to_bits(),
        ];
        self.write(&system.state, 0, state.into_iter());

        let mut iterations = 0;
        let mut first = true;
        let end = loop {
            let count = BATCH.min(max_iterations - iterations);
            let mut encoder = self.device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_bind_group(0, &system.group, &[]);
                let mut run = |kernels: &[(usize, bool)]| {
                    for &(kernel, per_vertex) in kernels {
                        pass.set_pipeline(&self.pipelines[kernel]);
                        let groups = if per_vertex { system.groups } else { 1 };
                        pass.dispatch_workgroups(groups, 1, 1);
                    }
                };
                if first {
                    run(&START);
                }
                for _ in 0..count {
                    run(&ITERATION);
                }
            }
            first = false;
            encoder.copy_buffer_to_buffer(&system.state, 0, &system.state_read, 0, STATE_BYTES);
            self.queue.submit([encoder.finish()]);
            let state = self.read(&system.state_read, STATE_BYTES)?;
            let done = state[3];
            iterations = state[4];
            match done {
                1 => break InnerEnd::Met,
                2 => break InnerEnd::Broke,
                _ if iterations >= max_iterations => break InnerEnd::Cap,
                _ => {}
            }
        };

        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&system.vectors, 0, &system.x_read, 0, residual_at);
        self.queue.submit([encoder.finish()]);
        let x = self.read(&system.x_read, residual_at)?;
        Ok(InnerSolve {
            end,
            iterations,
            x: x.into_iter().map(f32::from_bits).collect(),
        })
    }

    /// A buffer of `size` bytes.
    pub(crate) fn buffer(&self, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("card"),
            size,
            usage,
            mapped_at_creation: false,
        })
    }

    /// Writes `words` into `to` from the byte `offset`, ahead of the next submission.
    pub(crate) fn write(&self, to: &wgpu::Buffer, offset: u64, words: impl Iterator<Item = u32>) {
        let bytes: Vec<u8> = words.flat_map(u32::to_le_bytes).collect();
        self.queue.write_buffer(to, offset, &bytes);
    }

    /// The stored failure of the device, if there is one.
    pub(crate) fn healthy(&self) -> Result<(), CardError> {
        match self.failure.get() {
            Some(text) => Err(CardError::Failed(text.clone())),
            None => Ok(()),
        }
    }

    /// The words of the first `bytes` bytes of a mappable buffer, once the card has finished
    /// everything submitted.
    pub(crate) fn read(&self, from: &wgpu::Buffer, bytes: u64) -> Result<Vec<u32>, CardError> {
        let (send, receive) = mpsc::channel();
        from.map_async(wgpu::MapMode::Read, ..bytes, move |mapped| {
            // The receiver is gone only when the wait below has already failed.
            drop(send.send(mapped));
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| CardError::Failed(error.to_string()))?;
        self.healthy()?;
        // Another thread's poll of this device can take the callback and still be running it when
        // this poll returns, so the answer is waited for.
        receive
            .recv()
            .map_err(|error| CardError::Failed(error.to_string()))?
            .map_err(|error| CardError::Failed(error.to_string()))?;
        let words = from
            .get_mapped_range(..bytes)
            .map_err(|error| CardError::Failed(error.to_string()))?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&bytes| u32::from_le_bytes(bytes))
            .collect();
        from.unmap();
        Ok(words)
    }
}
