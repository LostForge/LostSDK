//! Host preview of the diagnostic framebuffer, stored as a top-down 24-bit BMP.
use orbis::gfx::{HEIGHT, Rgba8, WIDTH};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};

const STRIDE: usize = (WIDTH * 3).next_multiple_of(4);

fn header() -> [u8; 54] {
    let mut bytes = [0; 54];
    let size = (STRIDE * HEIGHT) as u32;
    bytes[..2].copy_from_slice(b"BM");
    bytes[2..6].copy_from_slice(&(54 + size).to_le_bytes());
    bytes[10] = 54;
    bytes[14] = 40;
    bytes[18..22].copy_from_slice(&(WIDTH as i32).to_le_bytes());
    bytes[22..26].copy_from_slice(&(-(HEIGHT as i32)).to_le_bytes());
    bytes[26] = 1;
    bytes[28] = 24;
    bytes[34..38].copy_from_slice(&size.to_le_bytes());
    bytes
}

fn encode_row(src: &[Rgba8], dst: &mut [u8; STRIDE]) {
    for (&[r, g, b, _], pixel) in src.iter().zip(dst.as_chunks_mut::<3>().0) {
        *pixel = [b, g, r];
    }
}

pub fn save(path: &Path, pixels: &[Rgba8]) -> io::Result<()> {
    if pixels.len() != WIDTH * HEIGHT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid framebuffer size",
        ));
    }
    let mut out = BufWriter::new(File::create_new(path)?);
    out.write_all(&header())?;
    let mut row = [0; STRIDE];
    for src in pixels.as_chunks::<WIDTH>().0 {
        encode_row(src, &mut row);
        out.write_all(&row)?;
    }
    out.flush()
}

#[test]
fn top_down_bgr_without_alpha() {
    let bytes = header();
    assert_eq!(&bytes[22..26], &(-(HEIGHT as i32)).to_le_bytes());
    assert_eq!(&bytes[2..6], &((54 + HEIGHT * STRIDE) as u32).to_le_bytes());
    let mut row = [0; STRIDE];
    encode_row(&[[1, 2, 3, 4], [5, 6, 7, 8]], &mut row);
    assert_eq!(row[..6], [3, 2, 1, 7, 6, 5]);
}
