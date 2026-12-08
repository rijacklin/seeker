//! Client side: puts tiles together into an image, colors it and writes a PNG.

use super::{Tile, View};
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

/// A whole image of iteration counts, row by row.
pub struct Counts {
    pub width: u32,
    pub height: u32,
    pub counts: Vec<u32>,
}

impl Counts {
    pub fn new(view: &View) -> Self {
        Counts {
            width: view.width,
            height: view.height,
            counts: vec![0; view.width as usize * view.height as usize],
        }
    }

    /// Copies one tile's counts into place.
    pub fn place(&mut self, tile: &Tile, counts: &[u32]) {
        assert_eq!(counts.len(), tile.pixel_count(), "tile size mismatch");
        for (row, source) in counts.chunks_exact(tile.width as usize).enumerate() {
            let start = (tile.y as usize + row) * self.width as usize + tile.x as usize;
            self.counts[start..start + source.len()].copy_from_slice(source);
        }
    }
}

/// Maps an iteration count to a color. Points inside the set are black.
pub fn color(count: u32, max_iterations: u32) -> [u8; 3] {
    if count >= max_iterations {
        return [0, 0, 0];
    }
    // The log spreads the colors evenly across zoom levels; the sines cycle through a palette.
    let t = (f64::from(count)).ln_1p() * 0.9;
    let channel = |phase: f64| ((0.5 + 0.5 * (t + phase).sin()) * 255.0) as u8;
    [channel(4.0), channel(2.3), channel(1.0)]
}

/// Colors the image and writes it as an 8-bit RGB PNG.
pub fn write_png(path: &Path, image: &Counts, max_iterations: u32) -> std::io::Result<()> {
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        image.width,
        image.height,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(std::io::Error::other)?;

    let pixels: Vec<u8> = image
        .counts
        .iter()
        .flat_map(|&count| color(count, max_iterations))
        .collect();
    writer
        .write_image_data(&pixels)
        .map_err(std::io::Error::other)?;
    writer.finish().map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mandelbrot::split;

    #[test]
    fn placing_tiles_fills_the_image_in_order() {
        let view = View {
            width: 9,
            height: 7,
            center_re: 0.0,
            center_im: 0.0,
            zoom: 1.0,
            max_iterations: 10,
        };
        let mut image = Counts::new(&view);
        for tile in split(view.width, view.height, 4, 3) {
            let counts: Vec<u32> = (0..tile.height)
                .flat_map(|row| (0..tile.width).map(move |col| (tile.y + row) * 9 + tile.x + col))
                .collect();
            image.place(&tile, &counts);
        }
        let expected: Vec<u32> = (0..63).collect();
        assert_eq!(image.counts, expected);
    }

    #[test]
    fn inside_points_are_black() {
        assert_eq!(color(100, 100), [0, 0, 0]);
        assert_ne!(color(5, 100), [0, 0, 0]);
    }
}
