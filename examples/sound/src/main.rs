//! Quiet 500 Hz triangle wave, left then right, 256 ms per channel.
#![cfg_attr(orbis, no_std, no_main)]
#![forbid(unsafe_code)]

use orbis::audio::Stereo;

orbis::entry!(run);

fn block(index: usize) -> [Stereo; 256] {
    core::array::from_fn(|frame| {
        let phase = (index * 256 + frame + 24) % 96;
        let mut pair = [0; 2];
        pair[index / 48] = (phase.abs_diff(48) as i16 - 24) * 32;
        pair
    })
}

#[cfg(orbis)]
fn run() -> i32 {
    let Ok(mut port) = orbis::audio::AudioOut::open() else {
        return 1;
    };
    for index in 0..96 {
        if port.write(&block(index)).is_err() {
            return 2;
        }
    }
    if port.close().is_err() {
        return 3;
    }
    0
}

#[cfg(not(orbis))]
fn run() -> i32 {
    // Validate the generated samples only. The host opens no audio device.
    let mut peaks = [0; 2];
    let mut sums = [0i32; 2];
    for index in 0..96 {
        let channel = index / 48;
        for pair in block(index) {
            assert_eq!(pair[1 - channel], 0);
            peaks[channel] = peaks[channel].max(pair[channel].abs());
            sums[channel] += i32::from(pair[channel]);
        }
    }
    assert_eq!(peaks, [768, 768]);
    assert_eq!(sums, [0, 0]);
    0
}

#[test]
fn waveform_is_balanced_and_isolated() {
    assert_eq!(run(), 0);
}
