// Mandelbrot iteration counts in f32. Mirrors `escape_count` in mod.rs.
//
// One invocation per pixel of the tile. The host runs the iteration loop in slices
// (`iteration_start`..`iteration_end`), one submission each, so no submission runs long enough to
// trip a GPU watchdog (Windows TDR is about 2 s). Each pixel's z is kept in `z_state` between
// slices. A count of 0 means "not escaped yet": real escape counts start at 1.

struct Params {
    // Pixel (0, 0) of the tile, in image coordinates.
    tile_x: u32,
    tile_y: u32,
    tile_width: u32,
    tile_height: u32,
    image_width: u32,
    image_height: u32,
    max_iterations: u32,
    // This slice runs iterations iteration_start + 1 ..= iteration_end.
    iteration_start: u32,
    iteration_end: u32,
    center_re: f32,
    center_im: f32,
    pixel_size: f32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> counts: array<u32>;
@group(0) @binding(2) var<storage, read_write> z_state: array<vec2<f32>>;

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let column = id.x;
    let row = id.y;
    if (column >= params.tile_width || row >= params.tile_height) {
        return;
    }
    let index = row * params.tile_width + column;
    if (counts[index] != 0u) {
        return; // escaped in an earlier slice
    }

    // Offsets from the center first, then add the center: keeps the most f32 precision.
    let x = f32(params.tile_x + column) + 0.5 - f32(params.image_width) / 2.0;
    let y = f32(params.tile_y + row) + 0.5 - f32(params.image_height) / 2.0;
    let c = vec2<f32>(params.center_re + x * params.pixel_size, params.center_im - y * params.pixel_size);

    var z = z_state[index];
    for (var i = params.iteration_start + 1u; i <= params.iteration_end; i = i + 1u) {
        z = vec2<f32>(z.x * z.x - z.y * z.y + c.x, 2.0 * z.x * z.y + c.y);
        if (dot(z, z) > 4.0) {
            counts[index] = i;
            return;
        }
    }
    if (params.iteration_end >= params.max_iterations) {
        counts[index] = params.max_iterations; // never escaped: inside the set
    } else {
        z_state[index] = z;
    }
}
