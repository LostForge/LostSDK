//! Pulse. Move a cursor, then press Cross to play a spatial percussion note.
#![cfg_attr(orbis, no_std, no_main)]
#![forbid(unsafe_code)]

use orbis::{
    audio::Stereo,
    gfx::{Rgba8, Surface},
    pad::{Buttons, State, axis},
};

orbis::entry!(run);

const LEFT: isize = 160;
const TOP: isize = 220;
const SPAN: isize = 1600;
const RANGE: isize = 640;
const CENTER: [isize; 2] = [LEFT + SPAN / 2, TOP + RANGE / 2];
const LIFE: isize = 32;
const MINT: Rgba8 = [84, 240, 197, 255];
const PEACH: Rgba8 = [255, 156, 104, 255];
const WHITE: Rgba8 = [234, 242, 246, 255];
const TEAL: Rgba8 = [27, 75, 87, 255];

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Idle,
    Pulse,
    Exit,
}

struct Scene {
    cursor: [isize; 2],
    origin: [isize; 2],
    age: isize,
    held: Buttons,
    connected: bool,
}

impl Scene {
    fn new() -> Self {
        Self {
            cursor: CENTER,
            origin: CENTER,
            age: LIFE,
            held: Buttons::default(),
            connected: false,
        }
    }

    #[cfg(not(orbis))]
    fn step(&mut self, sample: Option<State>) -> Event {
        self.step_batch([sample])
    }

    fn step_batch(&mut self, samples: impl IntoIterator<Item = Option<State>>) -> Event {
        self.age = (self.age + 1).min(LIFE);
        let mut sample = None;
        let mut pressed = Buttons::default();
        for next in samples {
            sample = next;
            let buttons = next.map(|s| s.buttons).unwrap_or_default();
            pressed = pressed | buttons.changes(self.held).pressed;
            self.held = buttons;
            if next.is_none() {
                pressed = Buttons::default();
            }
        }
        self.connected = sample.is_some();
        let Some(state) = sample else {
            self.held = Buttons::default();
            return Event::Idle;
        };
        if pressed.contains(Buttons::OPTIONS) {
            return Event::Exit;
        }
        if pressed.contains(Buttons::CIRCLE) {
            self.cursor = CENTER;
            self.age = LIFE;
            return Event::Idle;
        }
        let velocity = |raw, negative, positive| {
            let dpad = isize::from(self.held.contains(positive))
                - isize::from(self.held.contains(negative));
            (isize::from(axis(raw, 128, 18)) / 6 + dpad * 12).clamp(-18, 18)
        };
        self.cursor[0] = (self.cursor[0] + velocity(state.left[0], Buttons::LEFT, Buttons::RIGHT))
            .clamp(LEFT, LEFT + SPAN);
        self.cursor[1] = (self.cursor[1] + velocity(state.left[1], Buttons::UP, Buttons::DOWN))
            .clamp(TOP, TOP + RANGE);
        if pressed.contains(Buttons::CROSS) {
            self.pulse();
            return Event::Pulse;
        }
        Event::Idle
    }

    fn pulse(&mut self) {
        self.origin = self.cursor;
        self.age = 0;
    }

    // 512 frames at 48 kHz. A short attack and decay keep both ends at zero.
    // One new press costs at most two output submissions, never a full song loop.
    fn note(&self) -> [Stereo; 512] {
        let pan = (self.origin[0] - LEFT) as i32;
        let cycles = 5 + (TOP + RANGE - self.origin[1]) as i32 / 64;
        core::array::from_fn(|i| {
            let t = i as i32;
            let phase = t * cycles % 512;
            let triangle = (phase - 256).abs() - 128;
            let envelope = (t * 16).min(511 - t);
            let sample = triangle * envelope / 32;
            let right = sample * pan / SPAN as i32;
            [(sample - right) as i16, right as i16]
        })
    }

    fn draw(&self, mut s: Surface<'_>) {
        s.clear([9, 17, 31, 255]);
        s.draw_text(108, 76, "PULSE", 9, MINT);
        let (label, color) = if self.connected {
            ("PAD ONLINE", MINT)
        } else {
            ("CONECTE O CONTROLE", PEACH)
        };
        s.fill_rect(1312, 96, 18, 18, color);
        s.draw_text(1352, 94, label, 3, color);
        s.fill_rect(100, 164, 1720, 752, [14, 31, 48, 255]);
        let [x, y] = self.cursor;
        s.fill_rect(x, TOP, 2, RANGE as usize, TEAL);
        s.fill_rect(LEFT, y, SPAN as usize, 2, TEAL);
        for col in 0..=20 {
            for row in 0..=8 {
                let sz = if row == 4 || col == 10 { 6 } else { 3 };
                s.fill_rect(
                    LEFT + col * 80 - 1,
                    TOP + row * 80 - 1,
                    sz,
                    sz,
                    [48, 89, 106, 255],
                );
            }
        }
        if self.age < LIFE {
            let [ox, oy] = self.origin;
            let sz = (LIFE - self.age) as usize / 2 + 2;
            for (a, b) in [(5, 0), (5, 2), (4, 4), (2, 5)] {
                for (dx, dy) in [(a, b), (-b, a), (-a, -b), (b, -a)] {
                    let px = ox + dx * (self.age + 3);
                    let py = oy + dy * (self.age + 3);
                    if (110..1790).contains(&px) && (176..890).contains(&py) {
                        s.fill_rect(px, py, sz, sz, PEACH);
                    }
                }
            }
        }
        s.fill_rect(x - 21, y - 21, 42, 42, MINT);
        s.fill_rect(x - 14, y - 14, 28, 28, [9, 17, 31, 255]);
        s.fill_rect(
            x - 6,
            y - 6,
            12,
            12,
            if self.age < 8 { PEACH } else { WHITE },
        );
        s.draw_text(110, 972, "STICK / DPAD  MOVER", 4, WHITE);
        s.draw_text(700, 972, "X  TOCAR", 4, PEACH);
        s.draw_text(1010, 972, "O  CENTRAR", 4, WHITE);
        s.draw_text(1420, 972, "OPTIONS  SAIR", 4, WHITE);
    }
}

#[cfg(orbis)]
mod device;
#[cfg(orbis)]
use device::run;

#[cfg(not(orbis))]
fn input(buttons: Buttons, left: [u8; 2]) -> State {
    State {
        buttons,
        left,
        right: [128; 2],
        triggers: [0; 2],
        timestamp: 0,
    }
}

#[cfg(not(orbis))]
fn run() -> i32 {
    use orbis::gfx::{HEIGHT, WIDTH};
    let mut scene = Scene::new();
    let mut frame = vec![[0; 4]; WIDTH * HEIGHT];
    let center = CENTER[1] as usize * WIDTH + CENTER[0] as usize;
    for (sample, event, color) in [
        (None, Event::Idle, WHITE),
        (Some(input(Buttons::CROSS, [128; 2])), Event::Pulse, PEACH),
        (Some(input(Buttons::CIRCLE, [128; 2])), Event::Idle, WHITE),
    ] {
        assert_eq!(scene.step(sample), event);
        scene.draw(Surface::new(&mut frame, WIDTH, HEIGHT, WIDTH).unwrap());
        assert_eq!(frame[center], color);
    }
    assert!(scene.note().iter().any(|[l, r]| l == r && *l != 0));
    eprintln!("Host replay passed. No controller, display or audio device opened.");
    0
}

#[cfg(all(test, not(orbis)))]
mod tests {
    use super::*;

    #[test]
    fn between_frame_taps_fire_once_and_movement_stays_frame_based() {
        let mut scene = Scene::new();
        let held = Some(input(Buttons::RIGHT, [128; 2]));
        let pulse = Some(input(Buttons::RIGHT | Buttons::CROSS, [128; 2]));
        assert_eq!(scene.step_batch([held, pulse, held]), Event::Pulse);
        let mut expected = Scene::new();
        expected.step(held);
        assert_eq!(scene.cursor, expected.cursor);
        assert_eq!(scene.step(held), Event::Idle);
        assert_eq!(scene.step_batch([pulse, None, held]), Event::Idle);
        assert_eq!(
            scene.step_batch([Some(input(Buttons::OPTIONS, [128; 2])), held]),
            Event::Exit
        );
    }

    #[test]
    fn synthetic_pulse_does_not_synthesize_input() {
        let mut scene = Scene::new();
        scene.pulse();
        assert_eq!(scene.age, 0);
        assert!(!scene.connected);
        assert_eq!(scene.held, Buttons::default());
        assert_eq!(scene.step(None), Event::Idle);
        assert_eq!(
            scene.step(Some(input(Buttons::CROSS, [128; 2]))),
            Event::Pulse
        );
    }

    #[test]
    fn holds_clamp_and_reset() {
        let mut s = Scene::new();
        s.step(Some(input(Buttons::default(), [129, 126])));
        assert_eq!(s.cursor, CENTER);
        for _ in 0..100 {
            s.step(Some(input(Buttons::default(), [0, 255])));
        }
        assert_eq!(s.cursor, [LEFT, TOP + RANGE]);
        for _ in 0..160 {
            s.step(Some(input(Buttons::RIGHT | Buttons::UP, [128; 2])));
        }
        assert_eq!(s.cursor, [LEFT + SPAN, TOP]);
        s.step(Some(input(Buttons::CIRCLE, [128; 2])));
        assert_eq!(s.cursor, CENTER);
    }

    #[test]
    fn single_note_per_press_and_exit_priority() {
        let mut s = Scene::new();
        let fire = Some(input(Buttons::CROSS, [128; 2]));
        assert_eq!(s.step(fire), Event::Pulse);
        assert_eq!(s.step(fire), Event::Idle);
        assert_eq!(s.step(None), Event::Idle);
        assert!(!s.connected);
        assert_eq!(s.step(fire), Event::Pulse);
        assert_eq!(
            s.step(Some(input(Buttons::OPTIONS | Buttons::CROSS, [128; 2]))),
            Event::Exit
        );
    }

    #[test]
    fn panning_envelope_pitch_and_levels() {
        let mut s = Scene::new();
        for channel in [0, 1] {
            s.origin[0] = LEFT + SPAN * channel as isize;
            let note = s.note();
            assert_eq!((note[0], note[511]), ([0; 2], [0; 2]));
            assert!(
                note.iter()
                    .all(|p| p[1 - channel] == 0 && p[channel].abs() <= 2048)
            );
            assert!(note.iter().any(|p| p[channel] > 0));
            assert!(note.iter().any(|p| p[channel] < 0));
        }
        let mut crossings = |y| {
            s.origin[1] = y;
            s.note()
                .windows(2)
                .filter(|w| w[0][1] < 0 && w[1][1] >= 0)
                .count()
        };
        assert!(crossings(TOP) > crossings(TOP + RANGE));
    }

    #[test]
    fn cursor_feedback() {
        assert_eq!(run(), 0);
    }
}
