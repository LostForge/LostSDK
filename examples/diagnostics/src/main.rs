//! LostSDK diagnostics. Host runs never certify native devices.
#![cfg_attr(orbis, no_std, no_main)]
#![forbid(unsafe_code)]
extern crate alloc;

#[cfg(orbis)]
mod device;
mod model;
#[cfg(not(orbis))]
mod preview;
mod probes;
mod ui;

orbis::entry!(run);

#[cfg(orbis)]
fn run() -> i32 {
    device::run()
}

#[cfg(not(orbis))]
fn run() -> i32 {
    match host() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("diagnostics: {e}");
            4
        }
    }
}

#[cfg(not(orbis))]
fn host() -> std::io::Result<i32> {
    use orbis::gfx::{HEIGHT, Surface, WIDTH};
    use std::{
        env,
        fs::File,
        io::{self, Write},
        path::PathBuf,
    };
    const USAGE: &str = "diagnostics [--repeat 1..1000] [--report FILE.txt] [--preview FILE.bmp]";
    let mut args = env::args_os().skip(1);
    let (mut report, mut image) = (None, None);
    let mut rounds = 1usize;
    while let Some(arg) = args.next() {
        let mut next = || args.next().ok_or_else(|| io::Error::other(USAGE));
        match arg.to_str() {
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(0);
            }
            Some("--report") => report = Some(PathBuf::from(next()?)),
            Some("--preview") => image = Some(PathBuf::from(next()?)),
            Some("--repeat") => {
                rounds = next()?
                    .to_str()
                    .and_then(|n| n.parse().ok())
                    .filter(|n| (1..=1000).contains(n))
                    .ok_or_else(|| io::Error::other(USAGE))?
            }
            _ => return Err(io::Error::other(USAGE)),
        }
    }
    let session = model::Session::run(rounds);
    let out = session.report(false);
    print!("{out}");
    if let Some(path) = report {
        File::create_new(path)?.write_all(out.as_bytes())?;
    }
    if let Some(path) = image {
        let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
        let screen = Surface::new(&mut pixels, WIDTH, HEIGHT, WIDTH).unwrap();
        ui::draw(screen, &session, true);
        preview::save(&path, &pixels)?;
    }
    Ok(session.exit_code(false))
}
