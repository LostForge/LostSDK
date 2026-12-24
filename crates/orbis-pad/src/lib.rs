//! Native initial-user controller polling and portable sample processing.
//! Masks follow [OpenOrbis OrbisPadButton](https://github.com/OpenOrbis/OpenOrbis-PS4-Toolchain/blob/0a1aaf9dd4a92695538bdeb09fb056d06dd11725/include/orbis/_types/pad.h#L14-L34).
#![no_std]
#![forbid(unsafe_code)]

use core::ops::BitOr;

/// A connected sample. Stick and trigger values retain the SDK's byte range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub buttons: Buttons,
    pub left: [u8; 2],
    pub right: [u8; 2],
    pub triggers: [u8; 2],
    pub timestamp: u64,
}

#[cfg(orbis)]
pub use orbis_sys::pad::Error;

/// The initial user's standard controller, index zero. Drop to close.
#[cfg(orbis)]
pub struct Controller(orbis_sys::pad::Pad);

#[cfg(orbis)]
impl Controller {
    pub fn open() -> Result<Self, Error> {
        orbis_sys::pad::Pad::open().map(Self)
    }

    /// A disconnected controller returns Ok(None). Failed reads retain the OS code.
    pub fn poll(&mut self) -> Result<Option<State>, Error> {
        Ok(self.0.read()?.map(Self::state))
    }

    /// Up to 16 queued reports in order, or the current state if the queue is empty.
    /// Use this instead of alternating with poll, which can leave old reports queued.
    /// A disconnected port yields None. No heap allocation is needed.
    pub fn poll_batch(&mut self) -> Result<impl Iterator<Item = Option<State>> + use<>, Error> {
        Ok(self.0.read_batch()?.map(|s| s.map(Self::state)))
    }

    fn state(s: orbis_sys::pad::Sample) -> State {
        State {
            buttons: Buttons::from_bits(s.buttons),
            left: s.left,
            right: s.right,
            triggers: s.triggers,
            timestamp: s.timestamp,
        }
    }

    pub fn close(self) -> Result<(), Error> {
        self.0.close()
    }
}

/// A set of digital buttons. The default set is empty.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Buttons(u32);

impl Buttons {
    pub const L3: Self = Self(0x0002);
    pub const R3: Self = Self(0x0004);
    pub const OPTIONS: Self = Self(0x0008);
    pub const UP: Self = Self(0x0010);
    pub const RIGHT: Self = Self(0x0020);
    pub const DOWN: Self = Self(0x0040);
    pub const LEFT: Self = Self(0x0080);
    pub const L2: Self = Self(0x0100);
    pub const R2: Self = Self(0x0200);
    pub const L1: Self = Self(0x0400);
    pub const R1: Self = Self(0x0800);
    pub const TRIANGLE: Self = Self(0x1000);
    pub const CIRCLE: Self = Self(0x2000);
    pub const CROSS: Self = Self(0x4000);
    pub const SQUARE: Self = Self(0x8000);
    pub const TOUCH_PAD: Self = Self(0x0010_0000);

    /// Decode `OrbisPadData.buttons`, dropping unassigned bits.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits & (0xfffe | Self::TOUCH_PAD.0))
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    /// True when every button in `mask` is held.
    pub const fn contains(self, mask: Self) -> bool {
        self.0 & mask.0 == mask.0
    }

    /// Compare consecutive samples. Use an empty current set on disconnect
    /// to release any held buttons.
    pub const fn changes(self, previous: Self) -> Changes {
        Changes {
            pressed: Self(self.0 & !previous.0),
            released: Self(previous.0 & !self.0),
        }
    }
}

impl BitOr for Buttons {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Digital transitions between two samples. Held buttons appear in neither set.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Changes {
    pub pressed: Buttons,
    pub released: Buttons,
}

/// Signed stick travel beyond an inclusive, per-axis dead zone.
/// Callers supply a calibrated center. Positive values follow increasing raw input.
pub const fn axis(raw: u8, center: u8, dead_zone: u8) -> i16 {
    let offset = raw as i16 - center as i16;
    let radius = dead_zone as i16;
    if offset > radius {
        offset - radius
    } else if offset < -radius {
        offset + radius
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_reserved_bits_and_checks_whole_chords() {
        assert_eq!(Buttons::from_bits(u32::MAX).bits(), 0x0010_fffe);
        let buttons = Buttons::from_bits(0x8010_4001);
        assert_eq!(buttons, Buttons::TOUCH_PAD | Buttons::CROSS);
        assert!(buttons.contains(Buttons::CROSS));
        assert!(!buttons.contains(Buttons::CROSS | Buttons::OPTIONS));
    }

    #[test]
    fn tracks_simultaneous_press_hold_and_release() {
        let before = Buttons::UP | Buttons::L1;
        let after = Buttons::UP | Buttons::R1;
        let edges = after.changes(before);
        assert_eq!(edges.pressed, Buttons::R1);
        assert_eq!(edges.released, Buttons::L1);
        assert_eq!(after.changes(after), Changes::default());
        assert_eq!(Buttons::default().changes(after).released, after);
    }

    #[test]
    fn dead_zone_is_inclusive_and_handles_full_byte_range() {
        assert_eq!(axis(116, 128, 12), 0);
        assert_eq!(axis(140, 128, 12), 0);
        assert_eq!(axis(115, 128, 12), -1);
        assert_eq!(axis(141, 128, 12), 1);
        assert_eq!(axis(0, 255, 0), -255);
        assert_eq!(axis(255, 0, 0), 255);
        assert_eq!(axis(255, 0, 255), 0);
    }
}
