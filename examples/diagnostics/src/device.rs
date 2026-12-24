use super::{
    model::{Action, PAD, ResultCode, SOUND, Session, VIDEO},
    ui,
};
use alloc::{ffi::CString, string::String};
use core::{
    ffi::CStr,
    fmt::{Arguments, Debug, Write},
};
use orbis::{
    audio::AudioOut, fs::File, gfx::Display, pad::Controller, rt::debug, thread::sleep_us,
};

pub(super) fn mark(message: Arguments<'_>) {
    let mut text = String::new();
    let _ = writeln!(text, "LostSDK DIAGNOSTICS {message}");
    announce(&text);
}

fn failure(s: &mut Session, device: usize, stage: &'static str, error: impl Debug) {
    mark(format_args!("{stage} FAIL {error:?}"));
    s.devices[device] = ResultCode::Fail(stage);
    let _ = writeln!(s.events, "{stage} / {error:?}");
}

fn attempt<T, E: Debug>(
    s: &mut Session,
    device: usize,
    stage: &'static str,
    call: impl FnOnce() -> Result<T, E>,
) -> Option<T> {
    mark(format_args!("{stage} BEGIN"));
    match call() {
        Ok(value) => {
            mark(format_args!("{stage} OK"));
            Some(value)
        }
        Err(err) => {
            failure(s, device, stage, err);
            None
        }
    }
}

fn play(audio: &mut AudioOut) -> Result<(), orbis::audio::AudioError> {
    for channel in 0..2 {
        for block in 0..48 {
            let samples = core::array::from_fn(|i| {
                let phase = (block * 256 + i + 24) % 96;
                let mut stereo = [0; 2];
                stereo[channel] = (phase.abs_diff(48) as i16 - 24) * 32;
                stereo
            });
            audio.write(&samples)?;
        }
    }
    Ok(())
}

fn announce(line: &str) {
    if let Ok(line) = CString::new(line) {
        let _ = debug(&line);
    }
}

fn persist(path: &CStr, report: &str, retry_collision: bool) -> Option<bool> {
    let file = File::create_new(path);
    // EEXIST from the pinned Orbis libc. Never replace a previous report.
    if retry_collision && matches!(file, Err(orbis::fs::Error::Io(Some(17)))) {
        return None;
    }
    Some(
        match file.and_then(|mut f| f.write_all(report.as_bytes())) {
            Ok(()) => {
                mark(format_args!("REPORT OK {path:?}"));
                true
            }
            Err(err) => {
                mark(format_args!("REPORT FAIL {path:?} {err:?}"));
                false
            }
        },
    )
}

fn save(report: &str) -> bool {
    if let Some(name) = option_env!("LOSTSDK_REPORT_FILE") {
        return CString::new(name).is_ok_and(|path| persist(&path, report, false) == Some(true));
    }
    let dir = if cfg!(shadps4) { "/temp/" } else { "" };
    let mut name = String::new();
    for index in 0..100 {
        name.clear();
        write!(name, "{dir}lostsdk-report-{index:02}.txt").unwrap();
        let path = CString::new(name.as_str()).unwrap();
        if let Some(saved) = persist(&path, report, true) {
            return saved;
        }
    }
    false
}

pub fn run() -> i32 {
    let _ = debug(c"LostSDK DIAGNOSTICS START\n");
    let test = cfg!(shadps4) && option_env!("LOSTSDK_TEST_MODE") == Some("shadps4");
    let limit = if test { 120 } else { 7200 };
    mark(format_args!("limit={limit} shadps4_test={test}"));
    let mut s = Session::run(1);
    if test {
        s.events
            .push_str("Test mode shadPS4 / 120 frame limit / no synthetic input\n");
    }
    // Acquire independently. An unavailable port must not hide other results.
    let mut pad = attempt(&mut s, PAD, "PAD OPEN", Controller::open);
    let mut video = attempt(&mut s, VIDEO, "VIDEO OPEN", Display::open);
    let mut audio = attempt(&mut s, SOUND, "AUDIO OPEN", AudioOut::open);
    let mut play_tone = true;
    let mut timed_out = true;
    'frames: for tick in 0..limit {
        if let Some(p) = pad.as_mut() {
            match p.poll_batch() {
                Ok(samples) => {
                    for (index, sample) in samples.enumerate() {
                        if (tick == 0 && index == 0) || sample.is_some() != s.input.connected {
                            mark(format_args!("PAD READ OK connected={}", sample.is_some()));
                        }
                        match s.update(sample) {
                            Action::Exit => {
                                timed_out = false;
                                break 'frames;
                            }
                            Action::Replay => play_tone = true,
                            Action::None => {}
                        }
                    }
                }
                Err(e) => {
                    failure(&mut s, PAD, "PAD READ", e);
                    s.update(None);
                    if let Some(p) = pad.take() {
                        attempt(&mut s, PAD, "PAD CLOSE", || p.close());
                    }
                }
            }
        }
        if let Some(screen) = video.as_mut() {
            let frame = screen
                .surface()
                .map(|surface| ui::draw(surface, &s, false))
                .and_then(|()| screen.present());
            if let Err(e) = frame {
                failure(&mut s, VIDEO, "PRESENT", e);
                if let Some(screen) = video.take() {
                    attempt(&mut s, VIDEO, "VIDEO CLOSE", || screen.close());
                }
            } else {
                s.frames += 1;
                if s.frames == 1 {
                    mark(format_args!("PRESENT OK"));
                }
            }
        }
        if play_tone {
            play_tone = false;
            if let Some(port) = audio.as_mut() {
                if attempt(&mut s, SOUND, "AUDIO WRITE", || play(port)).is_some() {
                    s.tones += 1;
                } else if let Some(port) = audio.take() {
                    attempt(&mut s, SOUND, "AUDIO CLOSE", || port.close());
                }
            }
        }
        // Keep a failed display from turning a headless check into a busy loop.
        if video.is_none() && (pad.is_none() || tick >= 300 || sleep_us(16_667).is_err()) {
            break;
        }
        if pad.is_none() && tick >= 600 {
            break;
        }
    }
    if timed_out {
        s.events.push_str("Stopped at the bounded run limit\n");
    }
    if let Some(port) = audio {
        attempt(&mut s, SOUND, "AUDIO CLOSE", || port.close());
    }
    if let Some(screen) = video {
        attempt(&mut s, VIDEO, "VIDEO CLOSE", || screen.close());
    }
    if let Some(p) = pad {
        attempt(&mut s, PAD, "PAD CLOSE", || p.close());
    }
    let report = s.report(true);
    for line in report.split_inclusive('\n') {
        announce(line);
    }
    let mut code = s.exit_code(true);
    if !save(&report) {
        let _ =
            debug(c"Report file unavailable. Check writable directory or LOSTSDK_REPORT_FILE.\n");
        code |= 4;
    }
    mark(format_args!(
        "EXIT code={code} frames={} tones={}",
        s.frames, s.tones
    ));
    code
}
