// SPDX-License-Identifier: GPL-3.0-only
//! The pipelines of the contact kernels, the buffers of one run's mesh on a graphics card and the
//! dispatches of a pair search and of a swept check.

use std::sync::Arc;

use crate::linear::card::device::{CardDevice, CardError, storage};

/// The entry points of the kernels, in the order of the constants below.
const ENTRIES: [&str; 9] = [
    "clear",
    "count",
    "scan_up",
    "scan_down",
    "scatter",
    "vertex_triangle",
    "vertex_edge",
    "vertex_vertex",
    "edge_edge",
];
/// Zeroes the buckets of a grid.
const CLEAR: usize = 0;
/// Boxes each element and counts its entries.
const COUNT: usize = 1;
/// Sums the blocks of one level of the bucket counts.
const SCAN_UP: usize = 2;
/// Adds the sums of the level above to one level.
const SCAN_DOWN: usize = 3;
/// Places the entries.
const SCATTER: usize = 4;

/// The grid over the triangles.
const TRIANGLES: usize = 0;
/// The grid over the edges.
const EDGES: usize = 1;
/// The grid over the vertices.
const VERTICES: usize = 2;

/// The queries of a search: the kernel, the grid it reads and whether it runs once per vertex.
const SEARCH: [(usize, usize, bool); 4] = [
    (5, TRIANGLES, true),
    (6, EDGES, true),
    (7, VERTICES, true),
    (8, EDGES, false),
];
/// The queries of a swept check, as `SEARCH`.
const SWEEP: [(usize, usize, bool); 2] = [(5, TRIANGLES, true), (8, EDGES, false)];

/// The words of the kernels' `Params`.
const PARAM_WORDS: usize = 24;
/// The invocations of one workgroup of a kernel that runs over elements or buckets.
const WORKGROUP: u32 = 64;
/// The invocations of one workgroup of a prefix sum kernel.
const SCAN_BLOCK: u32 = 256;
/// The pairs per vertex the pair list holds before it has to grow. A sheet draped over a cube has
/// 7 to 9 vertex and triangle and edge and edge pairs per vertex within reach.
const PAIRS_PER_VERTEX: u64 = 32;
/// The fewest pairs read back together with their number.
const LEAST_PREFIX: u32 = 1024;
/// The bytes of the result: the number of listed pairs and the smallest time of impact.
const RESULT_BYTES: u64 = 8;

/// The pipelines of the contact kernels on one device.
pub(crate) struct ContactKernels {
    /// The layout of the buffers as every kernel binds them.
    layout: wgpu::BindGroupLayout,
    /// One pipeline per entry of `ENTRIES`.
    pipelines: [wgpu::ComputePipeline; 9],
}

impl ContactKernels {
    /// The kernels compiled for `device`. An error reaches the device's error handler.
    pub(crate) fn new(device: &wgpu::Device) -> ContactKernels {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("card contact"),
            source: wgpu::ShaderSource::Wgsl(include_str!("contact.wgsl").into()),
        });
        let uniform = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("card contact"),
            entries: &[
                uniform,
                storage(1, true),
                storage(2, true),
                storage(3, false),
                storage(4, false),
                storage(5, false),
                storage(6, false),
                storage(7, false),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("card contact"),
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
        ContactKernels { layout, pipelines }
    }
}

/// One level of the prefix sum of a grid's bucket counts: its first word, its length and the first
/// word of the level above, counted from the grid's first bucket.
#[derive(Clone, Copy)]
struct Level {
    /// The first word.
    offset: u32,
    /// The number of words.
    count: u32,
    /// The first word of the level above.
    next: u32,
}

/// Where one grid lies in the buffers.
struct Grid {
    /// The elements of the grid.
    elements: u32,
    /// The bucket count, a power of two.
    buckets: u32,
    /// The first word of the grid's buckets.
    bucket_base: u32,
    /// The first element of the grid's boxes.
    box_base: u32,
    /// The first of the grid's entries.
    entry_base: u32,
    /// The levels of the prefix sum, the buckets first.
    levels: Vec<Level>,
}

impl Grid {
    /// The levels of a prefix sum over `buckets` words.
    fn levels(buckets: u32) -> Vec<Level> {
        let mut levels = Vec::new();
        let (mut offset, mut count) = (0, buckets);
        loop {
            let next = offset + count;
            levels.push(Level {
                offset,
                count,
                next,
            });
            if count <= SCAN_BLOCK {
                return levels;
            }
            offset = next;
            count = count.div_ceil(SCAN_BLOCK);
        }
    }
}

/// Where the exclusion table lies in the elements buffer, in words.
#[derive(Clone, Copy, Default)]
struct TableOffsets {
    /// The row ends of the vertex and triangle rows.
    vertex_ends: u32,
    /// Their items.
    vertex_items: u32,
    /// The row ends of the edge and later edge rows.
    edge_ends: u32,
    /// Their items.
    edge_items: u32,
}

/// The exclusion table as it is sent: for each vertex the triangles, and for each edge the later
/// edges, that may never touch it, each list ascending, as the end of each row and then the items.
pub(super) struct TableWords<'a> {
    /// The end of each vertex's row in `vertex_items`.
    pub(super) vertex_ends: &'a [u32],
    /// The triangles of the vertex rows.
    pub(super) vertex_items: &'a [u32],
    /// The end of each edge's row in `edge_items`.
    pub(super) edge_ends: &'a [u32],
    /// The edges of the edge rows.
    pub(super) edge_items: &'a [u32],
}

/// The values of one call, lengths in metres.
pub(super) struct CallValues {
    /// The cell side of the grids.
    pub(super) cell: f32,
    /// How far each box is grown on every side.
    pub(super) margin: f32,
    /// The distance below which a search lists a pair.
    pub(super) reach: f32,
    /// The distance a swept check keeps every pair above.
    pub(super) closest: f32,
    /// The gap a swept check leaves above `closest`.
    pub(super) floor: f32,
}

/// The buffers of one mesh on one device.
pub(super) struct CardBuffers {
    /// The device that holds the buffers.
    device: Arc<CardDevice>,
    /// The number of vertices.
    vertices: u32,
    /// The number of triangles.
    triangles: u32,
    /// The number of edges.
    edges: u32,
    /// The grids over triangles, edges and vertices.
    grids: [Grid; 3],
    /// For each grid, one uniform buffer per level.
    params: [Vec<wgpu::Buffer>; 3],
    /// The positions, then the moves.
    points: wgpu::Buffer,
    /// The vertices of the triangles and edges, then the exclusion table once it is sent.
    elements: wgpu::Buffer,
    /// The boxes of every grid.
    boxes: wgpu::Buffer,
    /// The buckets and prefix sum levels of every grid.
    buckets: wgpu::Buffer,
    /// The entries of every grid.
    entries: wgpu::Buffer,
    /// The number of listed pairs and the smallest time of impact.
    result: wgpu::Buffer,
    /// The pairs.
    pairs: wgpu::Buffer,
    /// Where the result, and after it the pairs, are read back.
    read_back: wgpu::Buffer,
    /// The pairs that `pairs` holds.
    capacity: u32,
    /// The pairs the last search and the last swept check listed.
    last_counts: [u32; 2],
    /// Where the exclusion table lies, once it is sent.
    table: Option<TableOffsets>,
    /// For each grid and level, the buffers as the kernels bind them.
    groups: [Vec<wgpu::BindGroup>; 3],
}

/// An error when a storage buffer of `bytes` passes a limit of the device.
fn fits(device: &CardDevice, bytes: u64) -> Result<(), CardError> {
    let limits = device.device.limits();
    if bytes > limits.max_storage_buffer_binding_size || bytes > limits.max_buffer_size {
        return Err(CardError::TooLarge);
    }
    Ok(())
}

/// A storage buffer of `bytes` bytes that the processor or a copy can fill and a copy can read.
fn stored(device: &CardDevice, bytes: u64) -> Result<wgpu::Buffer, CardError> {
    use wgpu::BufferUsages as Usage;
    fits(device, bytes)?;
    Ok(device.buffer(bytes, Usage::STORAGE | Usage::COPY_DST | Usage::COPY_SRC))
}

/// The pair list for `capacity` pairs and the buffer it is read back into.
fn pair_buffers(
    device: &CardDevice,
    capacity: u64,
) -> Result<(wgpu::Buffer, wgpu::Buffer), CardError> {
    use wgpu::BufferUsages as Usage;
    let pairs = stored(device, 8 * capacity)?;
    let read_back = device.buffer(
        RESULT_BYTES + 8 * capacity,
        Usage::MAP_READ | Usage::COPY_DST,
    );
    Ok((pairs, read_back))
}

impl CardBuffers {
    /// The buffers for a mesh of `vertices` vertices with the given triangles and edges on
    /// `device`.
    pub(super) fn new(
        device: Arc<CardDevice>,
        vertices: usize,
        triangles: &[[u32; 3]],
        edges: &[[u32; 2]],
    ) -> Result<CardBuffers, CardError> {
        use wgpu::BufferUsages as Usage;
        let limits = device.device.limits();
        let counts = [triangles.len(), edges.len(), vertices];
        let total: u64 = counts.iter().map(|&n| n as u64).sum();
        // 64 bytes of entries per element bound every other size made from the counts.
        fits(&device, 64 * total)?;
        let (mut bucket_base, mut box_base) = (0, 0);
        let grids = counts.map(|count| {
            let count = count as u32;
            let buckets = (4 * count).next_power_of_two();
            let levels = Grid::levels(buckets);
            let grid = Grid {
                elements: count,
                buckets,
                bucket_base,
                box_base,
                entry_base: 8 * box_base,
                levels,
            };
            // The last word is the total that the top level of the prefix sum writes.
            bucket_base += grid.levels.last().map_or(0, |top| top.next) + 1;
            box_base += count;
            grid
        });
        let largest_dispatch = grids
            .iter()
            .map(|grid| grid.buckets.max(grid.elements).div_ceil(WORKGROUP))
            .max()
            .unwrap_or(0);
        if largest_dispatch > limits.max_compute_workgroups_per_dimension {
            return Err(CardError::TooLarge);
        }
        let params = std::array::from_fn(|g| {
            grids[g]
                .levels
                .iter()
                .map(|_| device.buffer(4 * PARAM_WORDS as u64, Usage::UNIFORM | Usage::COPY_DST))
                .collect()
        });
        let points = stored(&device, 32 * vertices as u64)?;
        let element_words = 3 * triangles.len() + 2 * edges.len();
        let elements = stored(&device, 4 * element_words as u64)?;
        let words = triangles.iter().flatten().chain(edges.iter().flatten());
        device.write(&elements, 0, words.copied());
        let boxes = stored(&device, 32 * total)?;
        let buckets = stored(&device, 4 * u64::from(bucket_base))?;
        let entries = stored(&device, 64 * total)?;
        let result = stored(&device, RESULT_BYTES)?;
        let capacity = PAIRS_PER_VERTEX * vertices as u64;
        let (pairs, read_back) = pair_buffers(&device, capacity)?;
        let mut buffers = CardBuffers {
            vertices: vertices as u32,
            triangles: triangles.len() as u32,
            edges: edges.len() as u32,
            grids,
            params,
            points,
            elements,
            boxes,
            buckets,
            entries,
            result,
            pairs,
            read_back,
            capacity: capacity as u32,
            last_counts: [0; 2],
            table: None,
            groups: Default::default(),
            device,
        };
        buffers.bind()?;
        Ok(buffers)
    }

    /// Replaces the pair list with one that holds `capacity` pairs, at least 1.
    #[cfg(test)]
    pub(super) fn set_pair_capacity(&mut self, capacity: u32) -> Result<(), CardError> {
        (self.pairs, self.read_back) = pair_buffers(&self.device, u64::from(capacity))?;
        self.capacity = capacity;
        self.last_counts = [0; 2];
        self.bind()
    }

    /// Whether the buffers are on `device`.
    pub(super) fn are_on(&self, device: &Arc<CardDevice>) -> bool {
        Arc::ptr_eq(&self.device, device)
    }

    /// Whether the exclusion table has been sent.
    pub(super) fn has_table(&self) -> bool {
        self.table.is_some()
    }

    /// Sends the exclusion table of the mesh, after the triangles and edges.
    pub(super) fn send_table(
        &mut self,
        triangles: &[[u32; 3]],
        edges: &[[u32; 2]],
        table: &TableWords<'_>,
    ) -> Result<(), CardError> {
        let mesh_words = 3 * triangles.len() + 2 * edges.len();
        let parts = [
            table.vertex_ends,
            table.vertex_items,
            table.edge_ends,
            table.edge_items,
        ];
        let mut starts = [0; 4];
        let mut length = mesh_words;
        for (start, part) in starts.iter_mut().zip(parts) {
            *start = length as u32;
            length += part.len();
        }
        // A last row of no item still has a word to bind.
        let elements = stored(&self.device, 4 * (length as u64 + 1))?;
        let words = triangles.iter().flatten().chain(edges.iter().flatten());
        self.device.write(
            &elements,
            0,
            words.chain(parts.into_iter().flatten()).copied(),
        );
        self.elements = elements;
        let [vertex_ends, vertex_items, edge_ends, edge_items] = starts;
        self.table = Some(TableOffsets {
            vertex_ends,
            vertex_items,
            edge_ends,
            edge_items,
        });
        self.bind()
    }

    /// Makes the bind groups of the buffers as they are now.
    fn bind(&mut self) -> Result<(), CardError> {
        let kernels = self.device.contact_kernels();
        self.groups = std::array::from_fn(|g| {
            self.params[g]
                .iter()
                .map(|params| {
                    let buffers = [
                        params,
                        &self.points,
                        &self.elements,
                        &self.boxes,
                        &self.buckets,
                        &self.entries,
                        &self.result,
                        &self.pairs,
                    ];
                    let entries: Vec<_> = buffers
                        .iter()
                        .zip(0..)
                        .map(|(buffer, binding)| wgpu::BindGroupEntry {
                            binding,
                            resource: buffer.as_entire_binding(),
                        })
                        .collect();
                    self.device
                        .device
                        .create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("card contact"),
                            layout: &kernels.layout,
                            entries: &entries,
                        })
                })
                .collect()
        });
        self.device.healthy()
    }

    /// Sends the positions and moves, the values of the call and an empty result, ahead of the
    /// next submission.
    fn send(&self, points: &[[f32; 4]], values: &CallValues, swept: bool) {
        let words = points.iter().flatten().map(|v| v.to_bits());
        self.device.write(&self.points, 0, words);
        let empty = [0, (crate::cloth_contact::LOOK_AHEAD as f32).to_bits()];
        self.device.write(&self.result, 0, empty.into_iter());
        let table = self.table.unwrap_or_default();
        for (g, (grid, params)) in self.grids.iter().zip(&self.params).enumerate() {
            for (level, buffer) in grid.levels.iter().zip(params) {
                // The fields of the kernels' `Params`, in order.
                let words: [u32; PARAM_WORDS] = [
                    self.vertices,
                    self.triangles,
                    self.edges,
                    g as u32,
                    grid.bucket_base,
                    grid.buckets,
                    grid.box_base,
                    grid.entry_base,
                    grid.bucket_base + level.offset,
                    level.count,
                    grid.bucket_base + level.next,
                    self.capacity,
                    values.cell.to_bits(),
                    values.margin.to_bits(),
                    values.reach.to_bits(),
                    values.closest.to_bits(),
                    values.floor.to_bits(),
                    u32::from(swept),
                    table.vertex_ends,
                    table.vertex_items,
                    table.edge_ends,
                    table.edge_items,
                    0,
                    0,
                ];
                self.device.write(buffer, 0, words.into_iter());
            }
        }
    }

    /// Records the dispatches that build the grids of the queries and then run them.
    fn record(&self, encoder: &mut wgpu::CommandEncoder, queries: &[(usize, usize, bool)]) {
        let pipelines = &self.device.contact_kernels().pipelines;
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let mut built = [false; 3];
        for &(_, g, _) in queries {
            if std::mem::replace(&mut built[g], true) {
                continue;
            }
            let (grid, groups) = (&self.grids[g], &self.groups[g]);
            let elements = grid.elements.div_ceil(WORKGROUP);
            pass.set_bind_group(0, &groups[0], &[]);
            pass.set_pipeline(&pipelines[CLEAR]);
            pass.dispatch_workgroups(grid.buckets.div_ceil(WORKGROUP), 1, 1);
            pass.set_pipeline(&pipelines[COUNT]);
            pass.dispatch_workgroups(elements, 1, 1);
            pass.set_pipeline(&pipelines[SCAN_UP]);
            for (level, group) in grid.levels.iter().zip(groups) {
                pass.set_bind_group(0, group, &[]);
                pass.dispatch_workgroups(level.count.div_ceil(SCAN_BLOCK), 1, 1);
            }
            pass.set_pipeline(&pipelines[SCAN_DOWN]);
            // The top level is one block, which its own sum leaves finished.
            for (level, group) in grid.levels.iter().zip(groups).rev().skip(1) {
                pass.set_bind_group(0, group, &[]);
                pass.dispatch_workgroups(level.count.div_ceil(SCAN_BLOCK), 1, 1);
            }
            pass.set_bind_group(0, &groups[0], &[]);
            pass.set_pipeline(&pipelines[SCATTER]);
            pass.dispatch_workgroups(elements, 1, 1);
        }
        for &(kernel, g, per_vertex) in queries {
            let count = if per_vertex {
                self.vertices
            } else {
                self.edges
            };
            pass.set_bind_group(0, &self.groups[g][0], &[]);
            pass.set_pipeline(&pipelines[kernel]);
            pass.dispatch_workgroups(count.div_ceil(WORKGROUP), 1, 1);
        }
    }

    /// The pairs within reach, two words each as the kernels write them, in no fixed order.
    /// `points` holds the position and then the move of each vertex.
    pub(super) fn search(
        &mut self,
        points: &[[f32; 4]],
        values: &CallValues,
    ) -> Result<Vec<u32>, CardError> {
        let mut words = self.run_queries(points, values, false)?;
        words.drain(..2);
        Ok(words)
    }

    /// The swept check: the smallest time of impact of the pairs the card decides, in units of the
    /// move, at most the look ahead, and the pairs too near the closest distance for it to decide,
    /// as `search` gives pairs. `points` as for `search`. The exclusion table must have been sent.
    pub(super) fn sweep(
        &mut self,
        points: &[[f32; 4]],
        values: &CallValues,
    ) -> Result<(f32, Vec<u32>), CardError> {
        let mut words = self.run_queries(points, values, true)?;
        let toi = f32::from_bits(words[1]);
        words.drain(..2);
        Ok((toi, words))
    }

    /// Runs the queries of a search, or of a swept check when `swept`, again with a longer pair
    /// list when the pairs do not fit it. Gives the two words of the result, then two words for
    /// each listed pair.
    fn run_queries(
        &mut self,
        points: &[[f32; 4]],
        values: &CallValues,
        swept: bool,
    ) -> Result<Vec<u32>, CardError> {
        let queries: &[_] = if swept { &SWEEP } else { &SEARCH };
        loop {
            self.send(points, values, swept);
            let last_count = self.last_counts[usize::from(swept)];
            let expected = last_count.saturating_add(last_count / 4);
            let prefix = expected.max(LEAST_PREFIX).min(self.capacity);
            let mut encoder = self
                .device
                .device
                .create_command_encoder(&Default::default());
            self.record(&mut encoder, queries);
            encoder.copy_buffer_to_buffer(&self.result, 0, &self.read_back, 0, RESULT_BYTES);
            let prefix_bytes = 8 * u64::from(prefix);
            encoder.copy_buffer_to_buffer(
                &self.pairs,
                0,
                &self.read_back,
                RESULT_BYTES,
                prefix_bytes,
            );
            self.device.queue.submit([encoder.finish()]);
            let mut words = self
                .device
                .read(&self.read_back, RESULT_BYTES + prefix_bytes)?;
            let count = words[0];
            if count > self.capacity {
                let capacity = u64::from(count).next_power_of_two();
                (self.pairs, self.read_back) = pair_buffers(&self.device, capacity)?;
                self.capacity = capacity as u32;
                self.bind()?;
                continue;
            }
            if count > prefix {
                let mut encoder = self
                    .device
                    .device
                    .create_command_encoder(&Default::default());
                encoder.copy_buffer_to_buffer(
                    &self.pairs,
                    prefix_bytes,
                    &self.read_back,
                    RESULT_BYTES + prefix_bytes,
                    8 * u64::from(count - prefix),
                );
                self.device.queue.submit([encoder.finish()]);
                words = self
                    .device
                    .read(&self.read_back, RESULT_BYTES + 8 * u64::from(count))?;
            }
            self.last_counts[usize::from(swept)] = count;
            words.truncate(2 + 2 * count as usize);
            return Ok(words);
        }
    }
}
