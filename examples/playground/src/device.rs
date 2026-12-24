//! Bounded native loop. An explicit shadPS4 test build also exercises audio
//! once without simulating a controller connection or a button press.
extern crate alloc;

use super::{Event, Scene};
use alloc::{ffi::CString, string::String};
use core::fmt::{Arguments, Debug, Write};
use orbis::{audio::AudioOut, gfx::Display, pad::Controller, rt::debug};

fn mark(message: Arguments<'_>) {
    let mut line = String::new();
    let _ = writeln!(line, "LostSDK PLAYGROUND {message}");
    if let Ok(text) = CString::new(line) {
        let _ = debug(&text);
    }
}

fn failed(stage: &str, code: i32, error: impl Debug) -> i32 {
    mark(format_args!("{stage} FAIL {error:?}"));
    code
}

fn stage<T, E: Debug>(
    name: &str,
    code: i32,
    call: impl FnOnce() -> Result<T, E>,
) -> Result<T, i32> {
    mark(format_args!("{name} BEGIN"));
    let value = call().map_err(|e| failed(name, code, e))?;
    mark(format_args!("{name} OK"));
    Ok(value)
}

fn play(scene: &Scene, audio: &mut AudioOut, source: &str) -> Result<(), i32> {
    mark(format_args!("PULSE source={source}"));
    for block in scene.note().as_chunks::<256>().0 {
        audio
            .write(block)
            .map_err(|e| failed("AUDIO WRITE", 5, e))?;
    }
    mark(format_args!("AUDIO WRITE OK source={source}"));
    Ok(())
}

fn session(frames: &mut usize) -> Result<(), i32> {
    let test = option_env!("LOSTSDK_TEST_MODE") == Some("shadps4");
    let limit = if test { 120 } else { 3600 };
    mark(format_args!("limit={limit} synthetic={test}"));
    let mut pad = stage("PAD OPEN", 1, Controller::open)?;
    let mut display = match stage("VIDEO OPEN", 2, Display::open) {
        Ok(display) => display,
        Err(err) => {
            let _ = stage("PAD CLOSE", 10, || pad.close());
            return Err(err);
        }
    };
    let mut audio = match stage("AUDIO OPEN", 3, AudioOut::open) {
        Ok(audio) => audio,
        Err(err) => {
            let _ = stage("VIDEO CLOSE", 9, || display.close());
            let _ = stage("PAD CLOSE", 10, || pad.close());
            return Err(err);
        }
    };
    let result = (|| {
        let mut scene = Scene::new();
        if test {
            scene.pulse();
            play(&scene, &mut audio, "synthetic")?;
        }
        for frame in 0..limit {
            let states = pad.poll_batch().map_err(|e| failed("PAD READ", 4, e))?;
            let connected = scene.connected;
            let event = scene.step_batch(states);
            if frame == 0 || connected != scene.connected {
                mark(format_args!("PAD READ OK connected={}", scene.connected));
            }
            match event {
                Event::Exit => break,
                Event::Pulse => play(&scene, &mut audio, "controller")?,
                Event::Idle => (),
            }
            scene.draw(display.surface().map_err(|e| failed("SURFACE", 6, e))?);
            display.present().map_err(|e| failed("PRESENT", 7, e))?;
            *frames += 1;
            if frame == 0 {
                mark(format_args!("PRESENT OK"));
            }
        }
        Ok(())
    })();
    // Evaluate all cleanup calls even if an earlier operation failed.
    result
        .and(stage("AUDIO CLOSE", 8, || audio.close()))
        .and(stage("VIDEO CLOSE", 9, || display.close()))
        .and(stage("PAD CLOSE", 10, || pad.close()))
}

pub(super) fn run() -> i32 {
    let _ = debug(c"LostSDK PLAYGROUND START\n");
    let mut frames = 0;
    let code = session(&mut frames).err().unwrap_or(0);
    mark(format_args!("EXIT code={code} frames={frames}"));
    code
}
