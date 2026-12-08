//! Renders a tile on the GPU with a `wgpu` compute shader in f32.
//!
//! `wgpu` picks the native API for each OS: Vulkan or DX12 on Windows, Vulkan on Linux, Metal on
//! macOS. Software adapters (llvmpipe, lavapipe, WARP) are listed but never picked automatically,
//! so a machine without a GPU doesn't pretend to have one.

use super::{Tile, View};
use std::fmt;
use std::sync::mpsc;

/// Worst-case iterations per GPU submission, summed over the tile's pixels. Keeps each submission
/// far under Windows' 2 s GPU watchdog (TDR): ~75 ms on an Intel UHD 630 (~7e9 iterations/s).
/// Large enough that submission overhead stays small.
const ITERATIONS_PER_SUBMISSION: u64 = 1 << 29;

/// Matches `@workgroup_size` in `shader.wgsl`: 64 pixels of one row.
const WORKGROUP_WIDTH: u32 = 64;

/// Matches `Params` in `shader.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    tile_x: u32,
    tile_y: u32,
    tile_width: u32,
    tile_height: u32,
    image_width: u32,
    image_height: u32,
    max_iterations: u32,
    iteration_start: u32,
    iteration_end: u32,
    center_re: f32,
    center_im: f32,
    pixel_size: f32,
}

#[derive(Debug)]
pub enum GpuError {
    NoAdapter,
    NoSuchAdapter(usize),
    RequestDevice(wgpu::RequestDeviceError),
    /// The view is zoomed in past what f32 can resolve.
    NeedsF64,
    TileTooLarge {
        bytes: u64,
        limit: u64,
    },
    Poll(wgpu::PollError),
    Map(wgpu::BufferAsyncError),
    /// Validation or out-of-memory errors reported by `wgpu`.
    Device(String),
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GpuError::NoAdapter => f.write_str("no hardware GPU found"),
            GpuError::NoSuchAdapter(index) => {
                write!(f, "no GPU adapter #{index}; see `seeker dev gpus`")
            }
            GpuError::RequestDevice(e) => write!(f, "could not open the GPU: {e}"),
            GpuError::NeedsF64 => f.write_str(
                "zoomed in too far for the GPU's f32 precision; render on the CPU instead",
            ),
            GpuError::TileTooLarge { bytes, limit } => write!(
                f,
                "a tile needs {bytes} bytes of GPU memory but this GPU allows {limit}; use more tiles"
            ),
            GpuError::Poll(e) => write!(f, "waiting for the GPU failed: {e}"),
            GpuError::Map(e) => write!(f, "reading results from the GPU failed: {e}"),
            GpuError::Device(e) => write!(f, "GPU error: {e}"),
        }
    }
}

impl std::error::Error for GpuError {}

/// One GPU adapter as `wgpu` reports it.
pub struct AdapterSummary {
    pub index: usize,
    pub info: wgpu::AdapterInfo,
}

impl AdapterSummary {
    pub fn is_software(&self) -> bool {
        self.info.device_type == wgpu::DeviceType::Cpu
    }
}

impl fmt::Display for AdapterSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let info = &self.info;
        write!(
            f,
            "#{} {} ({:?}, {:?}",
            self.index, info.name, info.backend, info.device_type
        )?;
        if !info.driver.is_empty() {
            write!(f, ", driver {} {}", info.driver, info.driver_info)?;
        }
        f.write_str(")")
    }
}

fn instance() -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    descriptor.backends = wgpu::Backends::PRIMARY;
    wgpu::Instance::new(descriptor)
}

fn adapters(instance: &wgpu::Instance) -> Vec<wgpu::Adapter> {
    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::PRIMARY))
}

/// Lists every adapter `wgpu` can see, in the order `--adapter` numbers them.
pub fn list_adapters() -> Vec<AdapterSummary> {
    adapters(&instance())
        .into_iter()
        .enumerate()
        .map(|(index, adapter)| AdapterSummary {
            index,
            info: adapter.get_info(),
        })
        .collect()
}

/// An opened GPU, ready to render tiles.
pub struct Gpu {
    pub adapter: AdapterSummary,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
}

impl Gpu {
    /// Opens adapter `index` from [`list_adapters`], or with `None` the best hardware GPU: discrete
    /// first, then integrated. Software adapters are only used when asked for by index.
    pub fn open(index: Option<usize>) -> Result<Self, GpuError> {
        let instance = instance();
        let mut found: Vec<(usize, wgpu::Adapter)> =
            adapters(&instance).into_iter().enumerate().collect();

        let (index, adapter) = match index {
            Some(wanted) => found
                .into_iter()
                .find(|(i, _)| *i == wanted)
                .ok_or(GpuError::NoSuchAdapter(wanted))?,
            None => {
                found.retain(|(_, a)| a.get_info().device_type != wgpu::DeviceType::Cpu);
                found.sort_by_key(|(i, a)| (preference(a.get_info().device_type), *i));
                found.into_iter().next().ok_or(GpuError::NoAdapter)?
            }
        };

        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("seeker mandelbrot"),
            ..Default::default()
        }))
        .map_err(GpuError::RequestDevice)?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mandelbrot"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("mandelbrot"),
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        Ok(Gpu {
            adapter: AdapterSummary { index, info },
            device,
            queue,
            pipeline,
        })
    }

    /// Renders `tile`. Returns one iteration count per pixel, row by row, like the CPU renderer.
    pub fn render_tile(&self, view: &View, tile: &Tile) -> Result<Vec<u32>, GpuError> {
        if !view.fits_f32() {
            return Err(GpuError::NeedsF64);
        }
        // The largest buffer is z_state: two f32s per pixel.
        let bytes = tile.pixel_count() as u64 * 8;
        let limit = self
            .device
            .limits()
            .max_storage_buffer_binding_size
            .min(self.device.limits().max_buffer_size);
        if bytes > limit {
            return Err(GpuError::TileTooLarge { bytes, limit });
        }

        let error_scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = self.dispatch(view, tile);
        if let Some(error) = pollster::block_on(error_scope.pop()) {
            return Err(GpuError::Device(error.to_string()));
        }
        result
    }

    fn dispatch(&self, view: &View, tile: &Tile) -> Result<Vec<u32>, GpuError> {
        let pixels = tile.pixel_count() as u64;
        let storage = |label, size| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        // wgpu zero-fills new buffers: counts start at 0 ("not escaped") and z at 0.
        let counts = storage("counts", pixels * 4);
        let z_state = storage("z state", pixels * 8);
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("counts readback"),
            size: pixels * 4,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params"),
            size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mandelbrot"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: counts.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: z_state.as_entire_binding(),
                },
            ],
        });

        // Slices of the iteration loop, each a separate submission (see ITERATIONS_PER_SUBMISSION).
        // Every slice runs all pixels, so the GPU stays full however many iterations there are.
        let slice = (ITERATIONS_PER_SUBMISSION / pixels.max(1))
            .clamp(1, u64::from(view.max_iterations)) as u32;

        let mut iteration_start = 0;
        while iteration_start < view.max_iterations {
            let iteration_end = iteration_start
                .saturating_add(slice)
                .min(view.max_iterations);
            let params = Params {
                tile_x: tile.x,
                tile_y: tile.y,
                tile_width: tile.width,
                tile_height: tile.height,
                image_width: view.width,
                image_height: view.height,
                max_iterations: view.max_iterations,
                iteration_start,
                iteration_end,
                center_re: view.center_re as f32,
                center_im: view.center_im as f32,
                pixel_size: view.pixel_size() as f32,
            };
            // Applied before the next submission runs, so one buffer serves every slice.
            self.queue
                .write_buffer(&uniform, 0, bytemuck::bytes_of(&params));

            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("mandelbrot"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &bind_group, &[]);
                pass.dispatch_workgroups(tile.width.div_ceil(WORKGROUP_WIDTH), tile.height, 1);
            }
            if iteration_end == view.max_iterations {
                encoder.copy_buffer_to_buffer(&counts, 0, &readback, 0, pixels * 4);
            }
            self.queue.submit([encoder.finish()]);
            // Waiting after each slice keeps at most one slice queued. Later, this is also where
            // a task notices it has been asked to stop.
            self.device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(GpuError::Poll)?;

            iteration_start = iteration_end;
        }

        let (sender, receiver) = mpsc::channel();
        readback.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(GpuError::Poll)?;
        receiver
            .recv()
            .map_err(|_| GpuError::Device("the GPU dropped the readback".into()))?
            .map_err(GpuError::Map)?;

        let result = {
            let mapped = readback
                .get_mapped_range(..)
                .map_err(|e| GpuError::Device(e.to_string()))?;
            bytemuck::cast_slice::<u8, u32>(&mapped).to_vec()
        };
        readback.unmap();
        Ok(result)
    }
}

fn preference(device_type: wgpu::DeviceType) -> u8 {
    match device_type {
        wgpu::DeviceType::DiscreteGpu => 0,
        wgpu::DeviceType::IntegratedGpu => 1,
        wgpu::DeviceType::VirtualGpu => 2,
        wgpu::DeviceType::Other => 3,
        wgpu::DeviceType::Cpu => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mandelbrot::{cpu, split};

    /// Runs on any adapter, software ones included, so CI runners without a GPU still test the
    /// shader where a software adapter exists. Skips when there is none at all.
    #[test]
    fn gpu_matches_cpu_away_from_the_boundary() {
        let Some(index) = list_adapters().first().map(|a| a.index) else {
            eprintln!("skipped: no GPU adapter");
            return;
        };
        let gpu = Gpu::open(Some(index)).expect("open GPU");

        let view = View {
            width: 97,
            height: 61,
            center_re: -0.5,
            center_im: 0.0,
            zoom: 1.0,
            max_iterations: 300,
        };
        for tile in split(view.width, view.height, 3, 2) {
            let gpu_counts = gpu.render_tile(&view, &tile).expect("render on GPU");
            let cpu_counts = cpu::render_tile(&view, &tile, 2);
            assert_eq!(gpu_counts.len(), cpu_counts.len());

            // f32 and f64 differ near the boundary, so only most pixels must agree exactly.
            let same = gpu_counts
                .iter()
                .zip(&cpu_counts)
                .filter(|(g, c)| g == c)
                .count();
            assert!(
                same * 100 >= cpu_counts.len() * 95,
                "only {same} of {} pixels agree on {}",
                cpu_counts.len(),
                gpu.adapter
            );
        }
    }
}
