use orbis::{
    audio,
    fs::{self, Error, File},
    gfx, memory,
    pad::Buttons,
    thread::Mutex,
};
use std::ffi::CString;

#[test]
fn allocation_file_round_trip_and_truncation() {
    let path = std::env::temp_dir().join(format!("lostsdk-{}.tmp", std::process::id()));
    let path = CString::new(path.to_str().unwrap()).unwrap();
    let mut output = File::create_new(&path).unwrap();
    core::fmt::Write::write_fmt(&mut output, format_args!("ab{}", "cd")).unwrap();
    std::io::Write::flush(&mut output).unwrap();
    drop(output);
    assert!(File::create_new(&path).is_err());
    let mut contents = memory::try_zeroed(4).unwrap();
    File::open(&path)
        .unwrap()
        .read_exact(&mut contents)
        .unwrap();
    assert_eq!(contents, b"abcd");
    let mut copied = Vec::new();
    std::io::copy(&mut File::open(&path).unwrap(), &mut copied).unwrap();
    assert_eq!(copied, contents);
    File::create(&path).unwrap().write_all(b"x").unwrap();
    assert_eq!(
        File::open(&path).unwrap().read_exact(&mut contents),
        Err(Error::UnexpectedEof)
    );
    assert_eq!(contents[0], b'x');
    fs::remove_file(&path).unwrap();
    assert!(File::open(&path).is_err());
}

#[test]
fn synthetic_button_edge_drives_one_frame_and_sample() {
    let previous = Mutex::new(Buttons::default());
    let mut pixels = [[0; 4]; 6];
    let mut screen = gfx::Surface::new(&mut pixels, 2, 2, 3).unwrap();
    let mut pcm = [[0; 2]];
    for sample in [Buttons::CROSS, Buttons::CROSS, Buttons::default()] {
        let mut last = previous.try_lock().unwrap();
        if sample.changes(*last).pressed.contains(Buttons::CROSS) {
            screen.fill_rect(1, 1, 1, 1, [255; 4]);
            audio::mix_into(&mut pcm, &[[256, -256]], audio::UNITY_GAIN).unwrap();
        }
        *last = sample;
    }
    assert_eq!(pixels[4], [255; 4]);
    assert_eq!(pixels[5], [0; 4]);
    assert_eq!(pcm, [[256, -256]]);
}
