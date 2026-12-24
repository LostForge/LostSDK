#![cfg_attr(orbis, no_std, no_main)]
#![forbid(unsafe_code)]

#[cfg(orbis)]
orbis::entry!(run);

#[cfg(orbis)]
fn run() -> i32 {
    use orbis::{
        pad::{Buttons, Controller},
        rt::debug,
        thread::sleep_us,
    };
    let Ok(mut pad) = Controller::open() else {
        return 1;
    };
    let mut held = Buttons::default();
    let mut connected = false;
    for _ in 0..600 {
        let Ok(sample) = pad.poll() else { return 2 };
        if sample.is_some() != connected {
            connected = sample.is_some();
            let _ = debug(if connected {
                c"Connected\n"
            } else {
                c"Disconnected\n"
            });
        }
        let buttons = sample.map_or(Buttons::default(), |s| s.buttons);
        let pressed = buttons.changes(held).pressed;
        if pressed.contains(Buttons::CROSS) {
            let _ = debug(c"Cross\n");
        }
        if pressed.contains(Buttons::OPTIONS) {
            break;
        }
        held = buttons;
        if sleep_us(16_667).is_err() {
            return 3;
        }
    }
    if pad.close().is_err() { 4 } else { 0 }
}

#[cfg(not(orbis))]
fn main() {
    eprintln!("Controller polling requires an Orbis device. Use cargo orbis verify controller.");
}
