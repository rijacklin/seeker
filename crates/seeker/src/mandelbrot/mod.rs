//! The built-in Mandelbrot job type (roadmap M1, ADR-0003 §4).
//!
//! - [`View`] describes the image: its size, the region of the complex plane and the iteration limit.
//! - [`split`] cuts the image into tiles. Each tile is one task with an exact pixel rectangle.
//! - [`cpu`] renders a tile in f64; [`gpu`] renders it with a `wgpu` compute shader in f32.
//! - A tile's output is raw iteration counts, one `u32` per pixel, row by row. Coloring happens on
//!   the client ([`image`]), so the palette can change without recomputing.
//!
//! Step 1 of the M1 plan runs this locally only (`seeker dev mandelbrot`). It goes behind the
//! `JobType` trait once that exists (step 2).

pub mod cpu;
pub mod gpu;
pub mod image;

use std::fmt;

/// The highest `max_iterations` accepted. Keeps the shader's loop counter far from overflowing.
pub const MAX_ITERATIONS_LIMIT: u32 = 1 << 30;

/// The image to render.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub width: u32,
    pub height: u32,
    /// The point at the center of the image.
    pub center_re: f64,
    pub center_im: f64,
    /// 1.0 shows a region 4 units across the image's shorter side; 2.0 shows half that.
    pub zoom: f64,
    /// Pixels that haven't escaped after this many iterations count as inside the set.
    pub max_iterations: u32,
}

impl View {
    /// Checks the settings, so renderers can rely on them.
    pub fn validate(&self) -> Result<(), ViewError> {
        if self.width == 0 || self.height == 0 {
            return Err(ViewError("width and height must be at least 1".into()));
        }
        if !(1..=MAX_ITERATIONS_LIMIT).contains(&self.max_iterations) {
            return Err(ViewError(format!(
                "max iterations must be between 1 and {MAX_ITERATIONS_LIMIT}"
            )));
        }
        if !(self.zoom.is_finite() && self.zoom > 0.0) {
            return Err(ViewError("zoom must be a positive number".into()));
        }
        if !(self.center_re.is_finite() && self.center_im.is_finite()) {
            return Err(ViewError("the center must be a finite point".into()));
        }
        Ok(())
    }

    /// The distance between neighboring pixels in the complex plane. Pixels are square.
    pub fn pixel_size(&self) -> f64 {
        4.0 / (self.zoom * f64::from(self.width.min(self.height)))
    }

    /// The complex number at the center of pixel (`x`, `y`). `y` grows downward, so the imaginary
    /// part shrinks as `y` grows.
    pub fn point(&self, x: u32, y: u32) -> (f64, f64) {
        let size = self.pixel_size();
        let re = self.center_re + (f64::from(x) + 0.5 - f64::from(self.width) / 2.0) * size;
        let im = self.center_im - (f64::from(y) + 0.5 - f64::from(self.height) / 2.0) * size;
        (re, im)
    }

    /// The largest absolute coordinate any pixel's point has.
    fn max_abs_coordinate(&self) -> f64 {
        let half_width = f64::from(self.width) / 2.0 * self.pixel_size();
        let half_height = f64::from(self.height) / 2.0 * self.pixel_size();
        (self.center_re.abs() + half_width).max(self.center_im.abs() + half_height)
    }

    /// Whether f32 can still tell neighboring pixels apart. The GPU renders in f32 and refuses
    /// views where it can't, rather than return a blocky image.
    pub fn fits_f32(&self) -> bool {
        // Two steps of f32 spacing per pixel at the largest coordinate in the image.
        self.pixel_size() >= 2.0 * self.max_abs_coordinate() * f64::from(f32::EPSILON)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewError(String);

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ViewError {}

/// One task's share of the image: an exact pixel rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    /// Position in the grid, row by row from the top left.
    pub index: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Tile {
    pub fn pixel_count(&self) -> usize {
        self.width as usize * self.height as usize
    }
}

/// Cuts a `width` × `height` image into a grid of at most `columns` × `rows` tiles.
///
/// Tile sizes are rounded up, so the last column and row can be narrower. The grid shrinks when
/// the image has fewer pixels than the grid has cells, so no tile is ever empty. Every pixel
/// belongs to exactly one tile.
pub fn split(width: u32, height: u32, columns: u32, rows: u32) -> Vec<Tile> {
    let columns = columns.clamp(1, width.max(1));
    let rows = rows.clamp(1, height.max(1));
    let tile_width = width.div_ceil(columns);
    let tile_height = height.div_ceil(rows);

    let mut tiles = Vec::new();
    for y in (0..height).step_by(tile_height as usize) {
        for x in (0..width).step_by(tile_width as usize) {
            tiles.push(Tile {
                index: tiles.len() as u32,
                x,
                y,
                width: tile_width.min(width - x),
                height: tile_height.min(height - y),
            });
        }
    }
    tiles
}

/// The iteration count for one point: how many steps of z → z² + c it takes for |z| to pass 2,
/// or `max_iterations` if it never does. The CPU uses this directly; the GPU shader mirrors it in
/// f32.
pub fn escape_count(re: f64, im: f64, max_iterations: u32) -> u32 {
    let (mut z_re, mut z_im) = (0.0f64, 0.0f64);
    for iteration in 1..=max_iterations {
        let next_re = z_re * z_re - z_im * z_im + re;
        z_im = 2.0 * z_re * z_im + im;
        z_re = next_re;
        if z_re * z_re + z_im * z_im > 4.0 {
            return iteration;
        }
    }
    max_iterations
}

/// Compresses a tile's iteration counts for storage and transfer: little-endian `u32`s, then zstd.
pub fn encode_tile(counts: &[u32]) -> std::io::Result<Vec<u8>> {
    let bytes: Vec<u8> = counts.iter().flat_map(|c| c.to_le_bytes()).collect();
    zstd::encode_all(bytes.as_slice(), 3)
}

/// Reverses [`encode_tile`].
pub fn decode_tile(encoded: &[u8]) -> std::io::Result<Vec<u32>> {
    let bytes = zstd::decode_all(encoded)?;
    if bytes.len() % 4 != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "tile data is not a whole number of u32 counts",
        ));
    }
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&b| u32::from_le_bytes(b))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_encoding_round_trips() {
        let counts: Vec<u32> = (0..10_000).map(|i| i % 300).collect();
        let encoded = encode_tile(&counts).unwrap();
        assert!(encoded.len() < counts.len() * 4);
        assert_eq!(decode_tile(&encoded).unwrap(), counts);
        assert!(decode_tile(&zstd::encode_all(&[1u8, 2, 3][..], 3).unwrap()).is_err());
    }

    fn view(width: u32, height: u32, zoom: f64) -> View {
        View {
            width,
            height,
            center_re: -0.5,
            center_im: 0.0,
            zoom,
            max_iterations: 100,
        }
    }

    #[test]
    fn split_covers_every_pixel_exactly_once() {
        for (width, height, columns, rows) in [
            (1, 1, 16, 16),
            (7, 5, 16, 16),
            (100, 100, 16, 16),
            (101, 37, 16, 16),
            (4096, 4096, 16, 16),
            (17, 1, 4, 4),
            (640, 480, 3, 7),
        ] {
            let tiles = split(width, height, columns, rows);
            let mut covered = vec![0u8; width as usize * height as usize];
            for (i, tile) in tiles.iter().enumerate() {
                assert_eq!(tile.index as usize, i);
                assert!(tile.width > 0 && tile.height > 0, "empty tile {tile:?}");
                for y in tile.y..tile.y + tile.height {
                    for x in tile.x..tile.x + tile.width {
                        covered[(y * width + x) as usize] += 1;
                    }
                }
            }
            assert!(
                covered.iter().all(|&count| count == 1),
                "{width}x{height} in {columns}x{rows}"
            );
        }
    }

    #[test]
    fn default_grid_has_256_tiles() {
        assert_eq!(split(4096, 4096, 16, 16).len(), 256);
        assert_eq!(split(1000, 1000, 16, 16).len(), 256);
    }

    #[test]
    fn escape_counts_of_known_points() {
        assert_eq!(escape_count(0.0, 0.0, 500), 500); // inside
        assert_eq!(escape_count(-1.0, 0.0, 500), 500); // period-2 cycle, inside
        assert_eq!(escape_count(2.0, 2.0, 500), 1); // escapes on the first step
        assert_eq!(escape_count(1.0, 0.0, 500), 3); // 1, 2, 5
    }

    #[test]
    fn pixel_centers_are_symmetric_around_the_center() {
        let v = view(4, 2, 1.0);
        let (left, top) = v.point(0, 0);
        let (right, bottom) = v.point(3, 1);
        assert!((left + right - 2.0 * v.center_re).abs() < 1e-12);
        assert!((top + bottom - 2.0 * v.center_im).abs() < 1e-12);
        assert!(top > bottom, "imaginary part shrinks downward");
    }

    #[test]
    fn f32_limit_refuses_deep_zooms() {
        assert!(view(1024, 1024, 1.0).fits_f32());
        assert!(view(1024, 1024, 1_000.0).fits_f32());
        assert!(!view(1024, 1024, 1_000_000.0).fits_f32());
    }

    #[test]
    fn validate_rejects_bad_settings() {
        assert!(view(0, 10, 1.0).validate().is_err());
        assert!(view(10, 10, 0.0).validate().is_err());
        assert!(view(10, 10, f64::NAN).validate().is_err());
        let mut too_many = view(10, 10, 1.0);
        too_many.max_iterations = MAX_ITERATIONS_LIMIT + 1;
        assert!(too_many.validate().is_err());
        assert!(view(10, 10, 1.0).validate().is_ok());
    }
}
