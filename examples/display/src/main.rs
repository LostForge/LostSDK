//! Red, green, blue and white bars with a black rectangle moving left to right.
//! Returns 1 on open failure, 2 on surface acquisition, 3 on present or 4 on close.
#![cfg_attr(orbis, no_std, no_main)]
#![forbid(unsafe_code)]

use orbis::gfx::{HEIGHT, Rgba8, Surface, WIDTH};

orbis::entry!(run);

const FRAMES: usize = 180;
const MARKER_WIDTH: usize = 130;
const BARS: [Rgba8; 4] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255; 4],
];
const BLACK: Rgba8 = [0, 0, 0, 255];

fn draw(mut surface: Surface<'_>, frame: usize) {
    let bar = WIDTH / BARS.len();
    for (i, color) in BARS.into_iter().enumerate() {
        surface.fill_rect((i * bar) as isize, 0, bar, HEIGHT, color);
    }
    let x = frame * (WIDTH - MARKER_WIDTH) / (FRAMES - 1);
    surface.fill_rect(
        x as isize,
        (HEIGHT / 2 - 40) as isize,
        MARKER_WIDTH,
        80,
        BLACK,
    );
}

#[cfg(orbis)]
fn run() -> i32 {
    let Ok(mut display) = orbis::gfx::Display::open() else {
        return 1;
    };
    for frame in 0..FRAMES {
        let Ok(surface) = display.surface() else {
            return 2;
        };
        draw(surface, frame);
        if display.present().is_err() {
            return 3;
        }
    }
    if display.close().is_err() { 4 } else { 0 }
}

#[cfg(not(orbis))]
fn run() -> i32 {
    // Exercise the renderer in ordinary RAM, without opening a display.
    let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
    let middle = HEIGHT / 2 * WIDTH;
    for (frame, x) in [(0, 0), (90, 900), (FRAMES - 1, WIDTH - MARKER_WIDTH)] {
        draw(
            Surface::new(&mut pixels, WIDTH, HEIGHT, WIDTH).unwrap(),
            frame,
        );
        for col in 0..WIDTH {
            let bar = BARS[col / (WIDTH / 4)];
            assert_eq!(pixels[col], bar);
            let expected = if (x..x + MARKER_WIDTH).contains(&col) {
                BLACK
            } else {
                bar
            };
            assert_eq!(pixels[middle + col], expected);
        }
    }
    0
}

#[cfg(all(test, not(orbis)))]
#[test]
fn bars_and_motion() {
    assert_eq!(run(), 0);
}
