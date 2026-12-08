//! `seeker dev`: try parts of Seeker on one machine, without a coordinator.
//!
//! M1 step 1 uses `seeker dev gpus` and `seeker dev mandelbrot` to prove the Mandelbrot job type
//! works on every machine and backend, and to pick settings where each task takes 1–10 s.

use crate::mandelbrot::{self, Tile, View, cpu, gpu, image};
use clap::{Args, Subcommand, ValueEnum};
use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Subcommand)]
pub enum DevCommand {
    /// List the GPU adapters this machine offers, as the Mandelbrot job type sees them.
    Gpus,
    /// Render a Mandelbrot image locally, tile by tile, and report how long each tile takes.
    Mandelbrot(MandelbrotArgs),
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Device {
    Cpu,
    Gpu,
    /// Render on both and compare the results.
    Both,
}

#[derive(Args)]
pub struct MandelbrotArgs {
    #[arg(long, value_enum, default_value_t = Device::Both)]
    device: Device,
    /// GPU adapter number from `seeker dev gpus`. Default: the best hardware GPU.
    #[arg(long)]
    adapter: Option<usize>,
    #[arg(long, default_value_t = 2048)]
    width: u32,
    #[arg(long, default_value_t = 2048)]
    height: u32,
    #[arg(long, default_value_t = -0.5, allow_negative_numbers = true)]
    center_re: f64,
    #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
    center_im: f64,
    #[arg(long, default_value_t = 1.0)]
    zoom: f64,
    #[arg(long, default_value_t = 1000)]
    max_iterations: u32,
    /// Tiles per side: 16 makes a 16×16 grid of 256 tasks.
    #[arg(long, default_value_t = 16)]
    grid: u32,
    /// CPU threads per tile. Default: all cores.
    #[arg(long)]
    threads: Option<usize>,
    /// Where to write the PNGs. `-cpu.png` / `-gpu.png` is added to this name.
    #[arg(long, default_value = "mandelbrot")]
    out: PathBuf,
    /// Also write each tile's position, work (iterations), pixels inside the set and time to
    /// `<out>-<device>.csv`.
    #[arg(long)]
    tile_csv: bool,
    /// Render only every Nth tile, to sample task times quickly. Skipped tiles stay black.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    every: u32,
}

pub fn run(command: DevCommand) -> Result<(), Box<dyn Error>> {
    match command {
        DevCommand::Gpus => {
            list_gpus();
            Ok(())
        }
        DevCommand::Mandelbrot(args) => render(&args),
    }
}

fn list_gpus() {
    let adapters = gpu::list_adapters();
    if adapters.is_empty() {
        println!("No GPU adapters found. This machine can run CPU tasks only.");
        return;
    }
    for adapter in &adapters {
        let note = if adapter.is_software() {
            "  [software, never picked automatically]"
        } else {
            ""
        };
        println!("{adapter}{note}");
    }
}

/// The result of rendering every tile on one device.
struct Run {
    counts: image::Counts,
    tile_times: Vec<Duration>,
    /// Iterations computed per tile: the work a task does, the same on every device.
    tile_work: Vec<u64>,
    /// Pixels per tile that never escaped. Their cost grows with `max_iterations`.
    tile_inside: Vec<u64>,
    total: Duration,
    encoded_bytes: usize,
}

fn render(args: &MandelbrotArgs) -> Result<(), Box<dyn Error>> {
    let view = View {
        width: args.width,
        height: args.height,
        center_re: args.center_re,
        center_im: args.center_im,
        zoom: args.zoom,
        max_iterations: args.max_iterations,
    };
    view.validate()?;
    let tiles: Vec<Tile> = mandelbrot::split(view.width, view.height, args.grid, args.grid)
        .into_iter()
        .step_by(args.every as usize)
        .collect();
    let threads = args
        .threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));

    println!(
        "{}x{} at ({}, {}), zoom {}, {} max iterations, {} tiles",
        view.width,
        view.height,
        view.center_re,
        view.center_im,
        view.zoom,
        view.max_iterations,
        tiles.len()
    );

    let mut cpu_run = None;
    let mut gpu_run = None;

    if args.device != Device::Gpu {
        println!("\nCPU (f64, {threads} threads)");
        let run = render_tiles(&view, &tiles, |tile| {
            Ok(cpu::render_tile(&view, tile, threads))
        })?;
        report(&run, &view, &tiles, args, "cpu")?;
        cpu_run = Some(run);
    }

    if args.device != Device::Cpu {
        if !view.fits_f32() {
            return Err(gpu::GpuError::NeedsF64.into());
        }
        let opened = Instant::now();
        let gpu = gpu::Gpu::open(args.adapter)?;
        println!(
            "\nGPU (f32) {}, opened in {}",
            gpu.adapter,
            ms(opened.elapsed())
        );
        let run = render_tiles(&view, &tiles, |tile| Ok(gpu.render_tile(&view, tile)?))?;
        report(&run, &view, &tiles, args, "gpu")?;
        gpu_run = Some(run);
    }

    if let (Some(cpu), Some(gpu)) = (&cpu_run, &gpu_run) {
        let same = cpu
            .counts
            .counts
            .iter()
            .zip(&gpu.counts.counts)
            .filter(|(a, b)| a == b)
            .count();
        let total = cpu.counts.counts.len();
        println!(
            "\nCPU and GPU agree on {same} of {total} pixels ({:.2}%). f32 and f64 differ near the \
             boundary, which is why a job is pinned to one hardware class.",
            100.0 * same as f64 / total as f64
        );
        println!(
            "GPU speedup over CPU: {:.1}x",
            cpu.total.as_secs_f64() / gpu.total.as_secs_f64()
        );
    }
    Ok(())
}

fn render_tiles(
    view: &View,
    tiles: &[Tile],
    mut render: impl FnMut(&Tile) -> Result<Vec<u32>, Box<dyn Error>>,
) -> Result<Run, Box<dyn Error>> {
    let mut counts = image::Counts::new(view);
    let mut tile_times = Vec::with_capacity(tiles.len());
    let mut tile_work = Vec::with_capacity(tiles.len());
    let mut tile_inside = Vec::with_capacity(tiles.len());
    let mut encoded_bytes = 0;
    let started = Instant::now();

    for tile in tiles {
        let tile_started = Instant::now();
        let tile_counts = render(tile)?;
        tile_times.push(tile_started.elapsed());
        tile_work.push(tile_counts.iter().map(|&c| u64::from(c)).sum());
        tile_inside.push(
            tile_counts
                .iter()
                .filter(|&&c| c >= view.max_iterations)
                .count() as u64,
        );

        // Encode and decode like a real task's output, to check the format end to end.
        let encoded = mandelbrot::encode_tile(&tile_counts)?;
        encoded_bytes += encoded.len();
        counts.place(tile, &mandelbrot::decode_tile(&encoded)?);
    }
    Ok(Run {
        counts,
        tile_times,
        tile_work,
        tile_inside,
        total: started.elapsed(),
        encoded_bytes,
    })
}

fn report(
    run: &Run,
    view: &View,
    tiles: &[Tile],
    args: &MandelbrotArgs,
    device: &str,
) -> Result<(), Box<dyn Error>> {
    let times = percentiles(&run.tile_times);
    println!(
        "  tile time: fastest {}, 10% {}, median {}, 90% {}, slowest {}; total {}",
        ms(times[0]),
        ms(times[1]),
        ms(times[2]),
        ms(times[3]),
        ms(times[4]),
        ms(run.total)
    );
    let work = percentiles(&run.tile_work);
    let billions = |n: u64| format!("{:.3}", n as f64 / 1e9);
    println!(
        "  tile work (billion iterations): least {}, 10% {}, median {}, 90% {}, most {}; \
         most/least {:.1}x",
        billions(work[0]),
        billions(work[1]),
        billions(work[2]),
        billions(work[3]),
        billions(work[4]),
        work[4] as f64 / work[0].max(1) as f64
    );
    let iterations: u64 = run.counts.counts.iter().map(|&c| u64::from(c)).sum();
    println!(
        "  speed: {:.2} billion iterations/s",
        iterations as f64 / run.total.as_secs_f64() / 1e9
    );
    println!(
        "  output: {} KB of zstd-compressed counts ({} KB raw)",
        run.encoded_bytes / 1024,
        run.counts.counts.len() * 4 / 1024
    );

    let path = output_path(&args.out, device, "png");
    image::write_png(&path, &run.counts, view.max_iterations)?;
    println!("  wrote {}", path.display());

    if args.tile_csv {
        let path = output_path(&args.out, device, "csv");
        let mut csv = String::from("index,x,y,width,height,iterations,inside,seconds\n");
        let rows = tiles
            .iter()
            .zip(&run.tile_work)
            .zip(&run.tile_inside)
            .zip(&run.tile_times);
        for (((tile, work), inside), time) in rows {
            csv.push_str(&format!(
                "{},{},{},{},{},{work},{inside},{:.6}\n",
                tile.index,
                tile.x,
                tile.y,
                tile.width,
                tile.height,
                time.as_secs_f64()
            ));
        }
        std::fs::write(&path, csv)?;
        println!("  wrote {}", path.display());
    }
    Ok(())
}

fn output_path(out: &std::path::Path, device: &str, extension: &str) -> PathBuf {
    let mut name = out.as_os_str().to_owned();
    name.push(format!("-{device}.{extension}"));
    PathBuf::from(name)
}

/// The smallest value, the 10th, 50th and 90th percentiles, and the largest.
fn percentiles<T: Copy + Ord>(values: &[T]) -> [T; 5] {
    let mut sorted = values.to_vec();
    sorted.sort();
    let at = |fraction: f64| sorted[((sorted.len() - 1) as f64 * fraction).round() as usize];
    [at(0.0), at(0.1), at(0.5), at(0.9), at(1.0)]
}

fn ms(duration: Duration) -> String {
    let millis = duration.as_secs_f64() * 1000.0;
    if millis >= 1000.0 {
        format!("{:.2} s", millis / 1000.0)
    } else {
        format!("{millis:.1} ms")
    }
}
