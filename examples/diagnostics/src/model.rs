use super::probes;
use alloc::string::String;
use core::fmt::Write;
use orbis::pad::Buttons;
#[cfg(any(orbis, test))]
use orbis::pad::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultCode {
    Pending,
    Pass,
    Fail(&'static str),
}

impl ResultCode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Pass => "PASS",
            Self::Fail(_) => "FAIL",
        }
    }
}

#[cfg(any(orbis, test))]
#[derive(PartialEq, Eq, Debug)]
pub enum Action {
    None,
    Replay,
    Exit,
}

#[derive(Default)]
pub struct Input {
    #[cfg(any(orbis, test))]
    held: Buttons,
    seen: Buttons,
    // Four flags per stick, one per excursion on each side of each axis.
    range: [u8; 2],
    triggers: [u8; 2],
    pub connected: bool,
    pub connections: u32,
}

impl Input {
    pub fn checks(&self) -> [bool; 5] {
        [
            self.seen
                .contains(Buttons::UP | Buttons::LEFT | Buttons::RIGHT | Buttons::DOWN),
            self.range[0] == 15,
            self.range[1] == 15,
            self.triggers[0] >= 192,
            self.triggers[1] >= 192,
        ]
    }

    #[cfg(any(orbis, test))]
    fn update(&mut self, sample: Option<State>) -> Buttons {
        let Some(s) = sample else {
            self.connected = false;
            self.held = Buttons::default();
            return Buttons::default();
        };
        // Require release after connecting so a held button cannot confirm a test.
        let pressed = if self.connected {
            s.buttons.changes(self.held).pressed
        } else {
            self.connections += 1;
            Buttons::default()
        };
        self.connected = true;
        self.held = s.buttons;
        self.seen = self.seen | s.buttons;
        for (i, stick) in [s.left, s.right].into_iter().enumerate() {
            for (j, value) in stick.into_iter().enumerate() {
                let side = if value < 64 {
                    1
                } else if value >= 192 {
                    2
                } else {
                    0
                };
                self.range[i] |= side << (2 * j);
            }
            self.triggers[i] = self.triggers[i].max(s.triggers[i]);
        }
        pressed
    }
}

pub struct Session {
    pub auto: [ResultCode; probes::NAMES.len()],
    pub devices: [ResultCode; 3],
    pub input: Input,
    pub frames: u32,
    pub tones: u32,
    pub rounds: usize,
    pub events: String,
}

pub const VIDEO: usize = 0;
pub const SOUND: usize = 1;
pub const PAD: usize = 2;

impl Session {
    pub fn run(rounds: usize) -> Self {
        let mut auto = [ResultCode::Pending; probes::NAMES.len()];
        for _ in 0..rounds {
            for (i, result) in auto.iter_mut().enumerate() {
                #[cfg(orbis)]
                super::device::mark(format_args!("PROBE {i} BEGIN {}", probes::NAMES[i]));
                if let Err(reason) = probes::run(i) {
                    *result = ResultCode::Fail(reason);
                } else if *result == ResultCode::Pending {
                    *result = ResultCode::Pass;
                }
                #[cfg(orbis)]
                super::device::mark(format_args!("PROBE {i} {} {result:?}", probes::NAMES[i]));
            }
        }
        Self {
            auto,
            devices: [ResultCode::Pending; 3],
            input: Input::default(),
            frames: 0,
            tones: 0,
            rounds,
            events: String::new(),
        }
    }

    pub fn passed(&self) -> usize {
        self.auto.iter().filter(|&&s| s == ResultCode::Pass).count()
    }

    #[cfg(any(orbis, test))]
    pub fn update(&mut self, sample: Option<State>) -> Action {
        let pressed = self.input.update(sample);
        if self.input.checks().into_iter().all(|v| v) && self.devices[PAD] == ResultCode::Pending {
            self.devices[PAD] = ResultCode::Pass;
        }
        if pressed.contains(Buttons::OPTIONS) {
            return Action::Exit;
        }
        if pressed.contains(Buttons::TRIANGLE) && self.tones > 0 {
            return Action::Replay;
        }
        let confirm = pressed.contains(Buttons::CROSS);
        let reject = pressed.contains(Buttons::CIRCLE);
        if confirm == reject || self.frames == 0 {
            return Action::None;
        }
        let result = if confirm {
            ResultCode::Pass
        } else {
            ResultCode::Fail("OPERATOR")
        };
        if self.devices[VIDEO] == ResultCode::Pending {
            self.devices[VIDEO] = result;
        } else if self.devices[SOUND] == ResultCode::Pending && self.tones > 0 {
            self.devices[SOUND] = result;
        }
        Action::None
    }

    pub fn exit_code(&self, native: bool) -> i32 {
        let failed = self
            .auto
            .iter()
            .chain(&self.devices)
            .any(|s| matches!(s, ResultCode::Fail(_)));
        i32::from(failed) | (i32::from(native && self.devices.contains(&ResultCode::Pending)) << 1)
    }

    pub fn report(&self, native: bool) -> String {
        let mut out = String::new();
        let target = if !native {
            "HOST"
        } else if cfg!(shadps4) {
            "SHADPS4"
        } else {
            "ORBIS"
        };
        writeln!(
            out,
            "LostSDK {} / {target} / rounds={}\nHardware compatibility unverified.",
            env!("CARGO_PKG_VERSION"),
            self.rounds
        )
        .unwrap();
        for (name, status) in probes::NAMES
            .iter()
            .zip(self.auto)
            .chain(["VIDEO", "STEREO", "CONTROLLER"].iter().zip(self.devices))
        {
            let label = if !native && status == ResultCode::Pending {
                "UNTESTED"
            } else {
                status.label()
            };
            write!(out, "{label:<9} {name}").unwrap();
            if let ResultCode::Fail(why) = status {
                write!(out, " / {why}").unwrap();
            }
            out.push('\n');
        }
        writeln!(out,"frames={} tones={} connections={} buttons=0x{:04X} stick_masks={:?} trigger_peaks={:?}",
            self.frames,self.tones,self.input.connections,self.input.seen.bits(),self.input.range,self.input.triggers).unwrap();
        out.push_str(&self.events);
        writeln!(
            out,
            "automatic={}/{} test_flags={}",
            self.passed(),
            self.auto.len(),
            self.exit_code(native)
        )
        .unwrap();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(buttons: Buttons, value: u8) -> Option<State> {
        Some(State {
            buttons,
            left: [value; 2],
            right: [value; 2],
            triggers: [value; 2],
            timestamp: 0,
        })
    }
    fn session() -> Session {
        Session {
            auto: [ResultCode::Pass; 8],
            devices: [ResultCode::Pending; 3],
            input: Input::default(),
            frames: 0,
            tones: 0,
            rounds: 1,
            events: String::new(),
        }
    }

    #[test]
    fn no_false_confirmation_or_cross_device_carryover() {
        let mut s = session();
        assert_eq!(s.exit_code(false), 0);
        assert_eq!(s.exit_code(true), 2);
        assert_eq!(s.report(false).matches("UNTESTED").count(), 3);
        s.update(sample(Buttons::default(), 128));
        s.update(sample(Buttons::CROSS, 128));
        s.frames = 1;
        s.update(sample(Buttons::CROSS, 128));
        s.update(None);
        s.update(sample(Buttons::CROSS, 128));
        assert_eq!(s.devices[VIDEO], ResultCode::Pending);
        s.update(sample(Buttons::default(), 128));
        s.update(sample(Buttons::CROSS, 128));
        assert_eq!(s.devices[VIDEO], ResultCode::Pass);
        s.update(sample(Buttons::CIRCLE, 128));
        assert_eq!(s.devices[SOUND], ResultCode::Pending);
        s.tones = 1;
        s.update(sample(Buttons::default(), 128));
        s.update(sample(Buttons::CIRCLE, 128));
        assert_eq!(s.devices[SOUND], ResultCode::Fail("OPERATOR"));
        assert_eq!(s.exit_code(true), 3);
    }

    #[test]
    fn all_devices_must_be_confirmed_to_clear_native_flags() {
        let mut s = session();
        s.frames = 2;
        s.tones = 1;
        s.update(sample(Buttons::UP | Buttons::RIGHT, 0));
        s.update(sample(Buttons::DOWN | Buttons::LEFT, 255));
        s.update(sample(Buttons::CROSS, 128));
        assert_eq!(s.exit_code(true), 2);
        s.update(sample(Buttons::CROSS, 128));
        assert_eq!(s.exit_code(true), 2);
        s.update(sample(Buttons::default(), 128));
        s.update(sample(Buttons::CROSS, 128));
        assert_eq!(s.exit_code(true), 0);
        s.devices[SOUND] = ResultCode::Fail("AUDIO CLOSE");
        assert_eq!(s.exit_code(true), 1);
        assert!(s.report(true).contains("AUDIO CLOSE"));
    }

    #[test]
    fn input_requires_full_excursions_and_all_directions() {
        let mut s = session();
        s.update(sample(Buttons::UP | Buttons::RIGHT, 0));
        s.update(sample(Buttons::DOWN, 255));
        assert_eq!(s.devices[PAD], ResultCode::Pending);
        s.update(sample(Buttons::LEFT, 128));
        assert_eq!(s.devices[PAD], ResultCode::Pass);
        s.tones = 1;
        assert_eq!(s.update(sample(Buttons::TRIANGLE, 128)), Action::Replay);
        assert_eq!(s.update(sample(Buttons::OPTIONS, 128)), Action::Exit);
    }
}
