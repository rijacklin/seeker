//! Renders a tile on the CPU in f64.

use super::{Tile, View, escape_count};
use std::sync::Mutex;

/// Renders `tile` using `threads` threads (at least 1). Returns one iteration count per pixel,
/// row by row.
///
/// Threads take rows one at a time, so rows near the set (slow) and far from it (fast) even out.
pub fn render_tile(view: &View, tile: &Tile, threads: usize) -> Vec<u32> {
    let mut counts = vec![0u32; tile.pixel_count()];
    let rows = Mutex::new(counts.chunks_mut(tile.width as usize).enumerate());

    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    // Hold the lock only to take the next row.
                    let next = rows.lock().unwrap_or_else(|e| e.into_inner()).next();
                    let Some((row, out)) = next else { break };
                    let y = tile.y + row as u32;
                    for (column, count) in out.iter_mut().enumerate() {
                        let (re, im) = view.point(tile.x + column as u32, y);
                        *count = escape_count(re, im, view.max_iterations);
                    }
                }
            });
        }
    });
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mandelbrot::split;

    #[test]
    fn tiles_match_the_whole_image() {
        let view = View {
            width: 61,
            height: 43,
            center_re: -0.5,
            center_im: 0.1,
            zoom: 1.3,
            max_iterations: 200,
        };
        let whole = Tile {
            index: 0,
            x: 0,
            y: 0,
            width: view.width,
            height: view.height,
        };
        let expected = render_tile(&view, &whole, 1);

        for tile in split(view.width, view.height, 4, 3) {
            let counts = render_tile(&view, &tile, 3);
            for row in 0..tile.height {
                for column in 0..tile.width {
                    let image_index = (tile.y + row) * view.width + tile.x + column;
                    assert_eq!(
                        counts[(row * tile.width + column) as usize],
                        expected[image_index as usize]
                    );
                }
            }
        }
    }
}
