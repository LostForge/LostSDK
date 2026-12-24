//! Stereo PCM processing and native 48 kHz output through the main port.
#![no_std]
#![forbid(unsafe_code)]

#[cfg(orbis)]
pub use orbis_sys::audio::{AudioError, AudioOut};

/// One signed 16-bit PCM frame in left, right order.
pub type Stereo = [i16; 2];

/// An unsigned fixed-point gain with eight fractional bits. 256 represents 1.0.
pub const UNITY_GAIN: u16 = 256;

/// Frame counts differ. The destination has not been modified.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LengthMismatch;

/// Pack two mono channels into an equally long stereo buffer.
pub fn interleave(left: &[i16], right: &[i16], out: &mut [Stereo]) -> Result<(), LengthMismatch> {
    if left.len() != right.len() || left.len() != out.len() {
        return Err(LengthMismatch);
    }
    for ((frame, &l), &r) in out.iter_mut().zip(left).zip(right) {
        *frame = [l, r];
    }
    Ok(())
}

/// Add equally many source frames to the destination, scaling the source by
/// `gain_q8 / 256`. Fractional samples truncate toward zero before addition.
/// Only the final sum is clamped to the signed 16-bit range.
pub fn mix_into(dst: &mut [Stereo], src: &[Stereo], gain_q8: u16) -> Result<(), LengthMismatch> {
    if dst.len() != src.len() {
        return Err(LengthMismatch);
    }
    for (d, &s) in dst.as_flattened_mut().iter_mut().zip(src.as_flattened()) {
        let scaled = i32::from(s) * i32::from(gain_q8) / i32::from(UNITY_GAIN);
        *d = (i32::from(*d) + scaled).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_channel_order_and_signed_samples() {
        let mut out = [[0; 2]; 2];
        interleave(&[-3, 5], &[7, -9], &mut out).unwrap();
        assert_eq!(out, [[-3, 7], [5, -9]]);
        let mut mix = [[1; 2]; 2];
        mix_into(&mut mix, &out, UNITY_GAIN / 2).unwrap();
        assert_eq!(mix, [[0, 4], [3, -3]]);
    }

    #[test]
    fn clamps_after_mixing_even_at_full_gain() {
        let mut out = [[-10_000, 10_000]];
        mix_into(&mut out, &[[20_000, -20_000]], UNITY_GAIN * 2).unwrap();
        assert_eq!(out, [[30_000, -30_000]]);
        mix_into(&mut out, &[[i16::MIN, i16::MAX]], u16::MAX).unwrap();
        assert_eq!(out, [[i16::MIN, i16::MAX]]);
        mix_into(&mut out, &[[50, -50]], 0).unwrap();
        assert_eq!(out, [[i16::MIN, i16::MAX]]);
    }

    #[test]
    fn length_errors_leave_destination_intact() {
        let mut out = [[3, 4]; 2];
        assert_eq!(interleave(&[1], &[2], &mut out), Err(LengthMismatch));
        assert_eq!(interleave(&[1, 2], &[3], &mut out), Err(LengthMismatch));
        assert_eq!(
            mix_into(&mut out, &[[1, 2]], UNITY_GAIN),
            Err(LengthMismatch)
        );
        assert_eq!(out, [[3, 4]; 2]);
    }
}
