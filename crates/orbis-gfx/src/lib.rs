//! CPU drawing and native double-buffered linear RGBA presentation.
#![no_std]
#![forbid(unsafe_code)]

mod font;

/// Red, green, blue and alpha bytes in memory order.
pub type Rgba8 = [u8; 4];

pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;

#[cfg(orbis)]
pub use orbis_sys::video::Error as DisplayError;

/// Exclusive main display, two 1080p RGBA8 buffers and vblank-paced flips.
#[cfg(orbis)]
pub struct Display(orbis_sys::video::Video);

#[cfg(orbis)]
impl Display {
    pub fn open() -> Result<Self, DisplayError> {
        orbis_sys::video::Video::open().map(Self)
    }

    /// Borrow only the writable back buffer. Redraw each frame.
    pub fn surface(&mut self) -> Result<Surface<'_>, DisplayError> {
        let pixels = self.0.pixels()?;
        Ok(Surface {
            pixels,
            width: WIDTH,
            height: HEIGHT,
            stride: WIDTH,
        })
    }

    /// Submit and wait for the matching flip. A timeout keeps the frame pending.
    pub fn present(&mut self) -> Result<(), DisplayError> {
        self.0.present()
    }

    /// Retry waiting after a timeout or status failure, without another submission.
    pub fn wait(&mut self) -> Result<(), DisplayError> {
        self.0.wait()
    }

    pub fn close(self) -> Result<(), DisplayError> {
        self.0.close()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceError {
    Empty,
    StrideTooSmall,
    BufferTooSmall,
}

fn check_layout(
    len: usize,
    width: usize,
    height: usize,
    stride: usize,
) -> Result<(), SurfaceError> {
    if width == 0 || height == 0 {
        return Err(SurfaceError::Empty);
    }
    if stride < width {
        return Err(SurfaceError::StrideTooSmall);
    }
    let required = (height - 1)
        .checked_mul(stride)
        .and_then(|n| n.checked_add(width))
        .ok_or(SurfaceError::BufferTooSmall)?;
    if required > len {
        return Err(SurfaceError::BufferTooSmall);
    }
    Ok(())
}

/// Borrowed, top-down RGBA8 pixels with straight (unassociated) alpha.
#[derive(Clone, Copy, Debug)]
pub struct Sprite<'a> {
    pixels: &'a [Rgba8],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'a> Sprite<'a> {
    /// Dimensions and stride are in pixels. Final row padding is optional.
    pub fn new(
        pixels: &'a [Rgba8],
        width: usize,
        height: usize,
        stride: usize,
    ) -> Result<Self, SurfaceError> {
        check_layout(pixels.len(), width, height, stride)?;
        Ok(Self {
            pixels,
            width,
            height,
            stride,
        })
    }
}

// Return source offset, destination offset and visible length on one axis.
fn clip(origin: isize, extent: usize, limit: usize) -> (usize, usize, usize) {
    let src = origin.min(0).unsigned_abs();
    let dst = origin.max(0) as usize;
    (
        src,
        dst,
        extent.saturating_sub(src).min(limit.saturating_sub(dst)),
    )
}

fn over(dst: &mut Rgba8, src: Rgba8) {
    match src[3] {
        0 => return,
        255 => {
            *dst = src;
            return;
        }
        _ => (),
    }
    // Retain both alpha factors until the final divisions to avoid rounding twice.
    let alpha = u32::from(src[3]);
    let front = alpha * 255;
    let back = (255 - alpha) * u32::from(dst[3]);
    let total = front + back;
    for i in 0..3 {
        let value = u32::from(src[i]) * front + u32::from(dst[i]) * back;
        dst[i] = ((value + total / 2) / total) as u8;
    }
    dst[3] = ((total + 127) / 255) as u8;
}

/// A top-down framebuffer. All lengths and offsets are measured in pixels.
pub struct Surface<'a> {
    pixels: &'a mut [Rgba8],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'a> Surface<'a> {
    /// Requires nonzero dimensions and enough space through the last visible pixel.
    /// The final row need not include padding.
    pub fn new(
        pixels: &'a mut [Rgba8],
        width: usize,
        height: usize,
        stride: usize,
    ) -> Result<Self, SurfaceError> {
        check_layout(pixels.len(), width, height, stride)?;
        Ok(Self {
            pixels,
            width,
            height,
            stride,
        })
    }

    /// Access the visible part of one row without exposing padding.
    pub fn row_mut(&mut self, y: usize) -> Option<&mut [Rgba8]> {
        if y >= self.height {
            return None;
        }
        let start = y * self.stride;
        Some(&mut self.pixels[start..start + self.width])
    }

    /// Overwrite all visible pixels, leaving row padding intact.
    pub fn clear(&mut self, color: Rgba8) {
        self.fill_rect(0, 0, self.width, self.height, color);
    }

    /// Overwrite a rectangle clipped to the visible surface. Alpha is copied verbatim.
    pub fn fill_rect(&mut self, x: isize, y: isize, width: usize, height: usize, color: Rgba8) {
        let (_, left, width) = clip(x, width, self.width);
        let (_, top, height) = clip(y, height, self.height);
        if width == 0 {
            return;
        }
        for row in top..top + height {
            let start = row * self.stride + left;
            self.pixels[start..start + width].fill(color);
        }
    }

    /// Composite a clipped sprite over the destination using straight RGBA8
    /// channels. Blending uses stored channel values without gamma conversion.
    pub fn blit(&mut self, x: isize, y: isize, sprite: Sprite<'_>) {
        let (sx, dx, width) = clip(x, sprite.width, self.width);
        let (sy, dy, height) = clip(y, sprite.height, self.height);
        if width == 0 {
            return;
        }
        for row in 0..height {
            let src = (sy + row) * sprite.stride + sx;
            let dst = (dy + row) * self.stride + dx;
            for (pixel, &color) in self.pixels[dst..dst + width]
                .iter_mut()
                .zip(&sprite.pixels[src..src + width])
            {
                over(pixel, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLANK: Rgba8 = [0; 4];
    const INK: Rgba8 = [1, 2, 3, 4];

    #[test]
    fn validates_layout_before_drawing() {
        use SurfaceError::*;
        let mut pixels = [BLANK; 4];
        for (w, h, stride, error) in [
            (1, 0, 1, Empty),
            (0, 1, 1, Empty),
            (2, 2, 1, StrideTooSmall),
            (2, 2, 3, BufferTooSmall),
            (1, 2, usize::MAX, BufferTooSmall),
            (1, usize::MAX, 2, BufferTooSmall),
        ] {
            assert_eq!(Surface::new(&mut pixels, w, h, stride).err(), Some(error));
        }
    }

    #[test]
    fn respects_stride_and_last_short_row() {
        let mut pixels = [BLANK; 5];
        let mut surface = Surface::new(&mut pixels, 2, 2, 3).unwrap();
        surface.clear(INK);
        assert_eq!(surface.row_mut(1).unwrap(), &[INK, INK]);
        assert!(surface.row_mut(usize::MAX).is_none());
        assert_eq!(pixels, [INK, INK, BLANK, INK, INK]);
    }

    #[test]
    fn clips_each_edge_and_ignores_invisible_rectangles() {
        let mut pixels = [BLANK; 6];
        let mut surface = Surface::new(&mut pixels, 3, 2, 3).unwrap();
        surface.fill_rect(-1, -1, 2, 2, INK);
        surface.fill_rect(2, 1, usize::MAX, usize::MAX, INK);
        surface.fill_rect(isize::MAX, 0, 1, 2, INK);
        surface.fill_rect(0, isize::MIN, 3, 1, INK);
        surface.fill_rect(0, 0, 0, 2, INK);
        assert_eq!(pixels, [INK, BLANK, BLANK, BLANK, BLANK, INK]);
    }

    #[test]
    fn blit_clips_both_strides_without_padding_writes() {
        let red = [255, 0, 0, 255];
        let green = [0, 255, 0, 255];
        let data = [red, red, INK, red, green];
        assert_eq!(
            Sprite::new(&data[..4], 2, 2, 3).unwrap_err(),
            SurfaceError::BufferTooSmall
        );
        let sprite = Sprite::new(&data, 2, 2, 3).unwrap();
        let mut pixels = [BLANK; 5];
        let mut surface = Surface::new(&mut pixels, 2, 2, 3).unwrap();
        surface.blit(-1, -1, sprite);
        surface.blit(1, 0, sprite);
        surface.blit(isize::MIN, 0, sprite);
        surface.blit(0, isize::MAX, sprite);
        assert_eq!(pixels, [green, red, BLANK, BLANK, red]);
    }

    #[test]
    fn blit_preserves_straight_alpha() {
        let src = [255, 0, 0, 128];
        let inputs = [[255, 255, 255, 0], src, src, src];
        let mut pixels = [INK, BLANK, [0, 0, 255, 128], [0, 0, 255, 255]];
        Surface::new(&mut pixels, 4, 1, 4).unwrap().blit(
            0,
            0,
            Sprite::new(&inputs, 4, 1, 4).unwrap(),
        );
        assert_eq!(pixels, [INK, src, [170, 0, 85, 192], [128, 0, 127, 255]]);
    }
}
