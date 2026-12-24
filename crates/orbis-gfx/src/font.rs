use super::{Rgba8, Surface};

// ASCII space through underscore. Each byte is one row, bit 4 at the left.
const FONT: [[u8; 7]; 64] = [
    [0, 0, 0, 0, 0, 0, 0],        // space
    [4, 4, 4, 4, 4, 0, 4],        // !
    [10, 10, 10, 0, 0, 0, 0],     // "
    [10, 10, 31, 10, 31, 10, 10], // #
    [4, 15, 20, 14, 5, 30, 4],    // $
    [24, 25, 2, 4, 8, 19, 3],     // %
    [12, 18, 20, 8, 21, 18, 13],  // &
    [4, 4, 8, 0, 0, 0, 0],        // '
    [2, 4, 8, 8, 8, 4, 2],        // (
    [8, 4, 2, 2, 2, 4, 8],        // )
    [0, 21, 14, 31, 14, 21, 0],   // *
    [0, 4, 4, 31, 4, 4, 0],       // +
    [0, 0, 0, 0, 0, 4, 8],        // ,
    [0, 0, 0, 31, 0, 0, 0],       // -
    [0, 0, 0, 0, 0, 6, 6],        // .
    [1, 1, 2, 4, 8, 16, 16],      // /
    [14, 17, 19, 21, 25, 17, 14], // 0
    [4, 12, 4, 4, 4, 4, 14],      // 1
    [14, 17, 1, 2, 4, 8, 31],     // 2
    [30, 1, 1, 14, 1, 1, 30],     // 3
    [2, 6, 10, 18, 31, 2, 2],     // 4
    [31, 16, 16, 30, 1, 17, 14],  // 5
    [6, 8, 16, 30, 17, 17, 14],   // 6
    [31, 1, 2, 4, 8, 8, 8],       // 7
    [14, 17, 17, 14, 17, 17, 14], // 8
    [14, 17, 17, 15, 1, 2, 12],   // 9
    [0, 6, 6, 0, 6, 6, 0],        // :
    [0, 6, 6, 0, 0, 4, 8],        // ;
    [1, 2, 4, 8, 4, 2, 1],        // <
    [0, 0, 31, 0, 31, 0, 0],      // =
    [16, 8, 4, 2, 4, 8, 16],      // >
    [14, 17, 1, 2, 4, 0, 4],      // ?
    [14, 17, 23, 21, 23, 16, 15], // @
    [14, 17, 17, 31, 17, 17, 17], // A
    [30, 17, 17, 30, 17, 17, 30], // B
    [15, 16, 16, 16, 16, 16, 15], // C
    [30, 17, 17, 17, 17, 17, 30], // D
    [31, 16, 16, 30, 16, 16, 31], // E
    [31, 16, 16, 30, 16, 16, 16], // F
    [15, 16, 16, 19, 17, 17, 15], // G
    [17, 17, 17, 31, 17, 17, 17], // H
    [14, 4, 4, 4, 4, 4, 14],      // I
    [7, 2, 2, 2, 2, 18, 12],      // J
    [17, 18, 20, 24, 20, 18, 17], // K
    [16, 16, 16, 16, 16, 16, 31], // L
    [17, 27, 21, 21, 17, 17, 17], // M
    [17, 25, 25, 21, 19, 19, 17], // N
    [14, 17, 17, 17, 17, 17, 14], // O
    [30, 17, 17, 30, 16, 16, 16], // P
    [14, 17, 17, 17, 21, 18, 13], // Q
    [30, 17, 17, 30, 20, 18, 17], // R
    [15, 16, 16, 14, 1, 1, 30],   // S
    [31, 4, 4, 4, 4, 4, 4],       // T
    [17, 17, 17, 17, 17, 17, 14], // U
    [17, 17, 17, 17, 17, 10, 4],  // V
    [17, 17, 17, 21, 21, 21, 10], // W
    [17, 17, 10, 4, 10, 17, 17],  // X
    [17, 17, 10, 4, 4, 4, 4],     // Y
    [31, 1, 2, 4, 8, 16, 31],     // Z
    [14, 8, 8, 8, 8, 8, 14],      // [
    [16, 16, 8, 4, 2, 1, 1],      // \
    [14, 2, 2, 2, 2, 2, 14],      // ]
    [4, 10, 17, 0, 0, 0, 0],      // ^
    [0, 0, 0, 0, 0, 0, 31],       // _
];

impl Surface<'_> {
    /// Draw 5×7 glyphs on transparent backgrounds. Foreground RGBA is copied as-is.
    /// Cells advance by 6×8 pixels times scale. Newlines return to the original x.
    /// ASCII lowercase maps to uppercase, unsupported characters to '?'. Scale 0
    /// draws nothing. Long lines clip at the right edge without wrapping.
    pub fn draw_text(&mut self, x: isize, y: isize, text: &str, scale: usize, color: Rgba8) {
        if scale == 0 {
            return;
        }
        let (mut col, mut line) = (x, y);
        for ch in text.chars() {
            if line >= self.height as isize {
                break;
            }
            match ch {
                '\n' => {
                    col = x;
                    line = line.saturating_add_unsigned(scale.saturating_mul(8));
                    continue;
                }
                '\r' => continue,
                _ if col >= self.width as isize => continue,
                _ => (),
            }
            let code = match ch.to_ascii_uppercase() {
                ch @ ' '..='_' => ch as u8,
                _ => b'?',
            };
            let mut top = line;
            for bits in FONT[(code - b' ') as usize] {
                let mut left = col;
                for bit in (0..5).rev() {
                    if bits & (1 << bit) != 0 {
                        self.fill_rect(left, top, scale, scale, color);
                    }
                    left = left.saturating_add_unsigned(scale);
                }
                top = top.saturating_add_unsigned(scale);
            }
            col = col.saturating_add_unsigned(scale.saturating_mul(6));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const INK: Rgba8 = [1, 2, 3, 255];
    const BG: Rgba8 = [8, 9, 10, 127];

    #[test]
    fn lowercase_and_newlines_preserve_spacing_and_background() {
        let mut p = [BG; 12 * 15];
        let mut s = Surface::new(&mut p, 11, 15, 12).unwrap();
        s.draw_text(0, 0, "aA\r\nA", 1, INK);
        assert_eq!(&p[..6], &[BG, INK, INK, INK, BG, BG]);
        for row in 0..7 {
            let i = row * 12;
            assert_eq!(p[i..i + 6], p[i + 6..i + 12]);
            assert_eq!(p[i..i + 6], p[i + 96..i + 102]);
        }
        assert_eq!(p[84..96], [BG; 12]);
    }

    #[test]
    fn clipped_scaling_and_unicode_replacement() {
        let mut p = [BG; 11 * 3];
        let mut s = Surface::new(&mut p, 11, 3, 11).unwrap();
        s.draw_text(-1, -1, "F", 2, INK);
        assert_eq!(
            s.row_mut(0).unwrap()[..10],
            [INK, INK, INK, INK, INK, INK, INK, INK, INK, BG]
        );
        assert_eq!(s.row_mut(1).unwrap()[..2], [INK, BG]);
        s.clear(BG);
        s.draw_text(0, 0, "é?", 1, INK);
        for row in p.as_chunks::<11>().0 {
            assert_eq!(row[..5], row[6..]);
        }
    }

    #[test]
    fn extreme_scales_do_bounded_work() {
        let mut p = [BG; 4];
        let mut s = Surface::new(&mut p, 2, 2, 2).unwrap();
        s.draw_text(0, 0, "E", 0, INK);
        s.draw_text(isize::MAX, isize::MAX, "E", usize::MAX, INK);
        assert_eq!(s.row_mut(0).unwrap(), &[BG, BG]);
        s.draw_text(isize::MIN, isize::MIN, "E", usize::MAX, INK);
        assert_eq!(p, [INK; 4]);
    }
}
