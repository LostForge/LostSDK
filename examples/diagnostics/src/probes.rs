//! Portable probes. Device-dependent observations belong to the interactive tests.
use alloc::{ffi::CString, vec::Vec};
use core::{
    ffi::CStr,
    hint::black_box,
    net::{Ipv4Addr, SocketAddrV4},
};
use orbis::{
    audio,
    fs::{self, File},
    gfx::Surface,
    memory,
    net::{self, UdpSocket},
    pad::{self, Buttons},
    thread::{Mutex, sleep_us},
};

pub const NAMES: [&str; 8] = [
    "MEMORIA",
    "EXCLUSAO MUTUA",
    "ARQUIVOS",
    "UDP LOOPBACK",
    "RECORTE GRAFICO",
    "BOTOES",
    "MIXAGEM PCM",
    "ESPERA",
];

type Check = Result<(), &'static str>;

pub fn run(index: usize) -> Result<(), &'static str> {
    match index {
        0 => heap(),
        1 => mutex(),
        2 => {
            let path = option_env!("LOSTSDK_SMOKE_FILE").unwrap_or(if cfg!(shadps4) {
                "/temp/lostsdk-diagnostics.tmp"
            } else {
                "lostsdk-diagnostics.tmp"
            });
            scratch(&CString::new(path).map_err(|_| "INVALID PATH")?)
        }
        3 => loopback(),
        4 => clipping(),
        5 => buttons(),
        6 => mixer(),
        7 => sleep_us(1_000).map_err(|_| "SLEEP FAILED"),
        _ => Err("UNKNOWN PROBE"),
    }
}

fn heap() -> Check {
    let mut bytes = memory::try_zeroed(16_385).map_err(|_| "ALLOC FAILED")?;
    if black_box(&bytes).iter().any(|&v| v != 0) {
        return Err("NOT ZEROED");
    }
    bytes[0] = 17;
    bytes[16_384] = 93;
    let observed = black_box(&bytes);
    if (observed[0], observed[16_384]) != (17, 93) {
        return Err("WRITE MISMATCH");
    }
    #[repr(align(64))]
    struct Block([u8; 64]);
    let mut blocks = Vec::new();
    blocks
        .try_reserve_exact(1)
        .map_err(|_| "ALIGNED ALLOC FAILED")?;
    blocks.push(Block([23; 64]));
    let addr = black_box(blocks[0].0.as_ptr()).addr();
    if !addr.is_multiple_of(64) {
        return Err("BAD ALIGNMENT");
    }
    Ok(())
}

fn mutex() -> Check {
    let lock = Mutex::new(0);
    let mut guard = lock.try_lock().ok_or("LOCK FAILED")?;
    *guard = 42;
    if lock.try_lock().is_some() {
        return Err("DOUBLE LOCK");
    }
    drop(guard);
    if *lock.try_lock().ok_or("RELOCK FAILED")? != 42 {
        return Err("VALUE LOST");
    }
    Ok(())
}

fn scratch(path: &CStr) -> Check {
    const DATA: &[u8; 8] = b"Lost\0SDK";
    let mut output = File::create_new(path).map_err(|_| "EXCLUSIVE CREATE")?;
    let write = output.write_all(DATA).map_err(|_| "WRITE FAILED");
    drop(output);
    // Close every handle before cleanup, even on short reads or write errors.
    let result = write.and_then(|_| {
        let mut input = File::open(path).map_err(|_| "REOPEN FAILED")?;
        let mut buf = [0; DATA.len()];
        input.read_exact(&mut buf).map_err(|_| "READ FAILED")?;
        if &buf != DATA || input.read(&mut buf) != Ok(0) {
            return Err("CONTENT MISMATCH");
        }
        Ok(())
    });
    fs::remove_file(path).map_err(|_| "CLEANUP FAILED")?;
    result
}

fn loopback() -> Check {
    let bind = || UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0));
    let tx = bind().map_err(|_| "BIND TX FAILED")?;
    let rx = bind().map_err(|_| "BIND RX FAILED")?;
    let src = tx.local_addr().map_err(|_| "TX ADDRESS")?;
    let dst = rx.local_addr().map_err(|_| "RX ADDRESS")?;
    let mut buf = [0; 8];
    if rx.recv_from(&mut buf) != Err(net::Error::WouldBlock) {
        return Err("EXPECTED WOULD BLOCK");
    }
    if tx.send_to(b"ping", dst) != Ok(4) {
        return Err("SEND FAILED");
    }
    for _ in 0..200 {
        match rx.recv_from(&mut buf) {
            Ok((4, from)) if from == src && &buf[..4] == b"ping" => return Ok(()),
            Ok(_) => return Err("PACKET MISMATCH"),
            Err(net::Error::WouldBlock) => sleep_us(1_000).map_err(|_| "RETRY SLEEP")?,
            Err(_) => return Err("RECEIVE FAILED"),
        }
    }
    Err("UDP TIMEOUT")
}

fn clipping() -> Check {
    let mut pixels = [[0; 4]; 8];
    let mut surface = Surface::new(&mut pixels, 3, 2, 4).map_err(|_| "SURFACE FAILED")?;
    let ink = [10, 20, 30, 255];
    surface.fill_rect(-1, 1, 3, 3, ink);
    let mut expected = [[0; 4]; 8];
    expected[4..6].fill(ink);
    if black_box(pixels) != expected {
        return Err("CLIP OR STRIDE");
    }
    Ok(())
}

fn buttons() -> Check {
    let held = Buttons::from_bits(black_box(0x4000));
    let changes = held.changes(Buttons::OPTIONS);
    if changes.pressed != Buttons::CROSS
        || changes.released != Buttons::OPTIONS
        || held.changes(held).pressed != Buttons::default()
    {
        return Err("BUTTON EDGES");
    }
    if pad::axis(132, 128, 4) != 0 || pad::axis(120, 128, 4) != -4 {
        return Err("STICK DEAD ZONE");
    }
    Ok(())
}

fn mixer() -> Check {
    let mut stereo = [[0; 2]; 2];
    audio::interleave(black_box(&[100, 32_760]), &[-200, -32_760], &mut stereo)
        .map_err(|_| "INTERLEAVE FAILED")?;
    audio::mix_into(&mut stereo, &[[10, -10]; 2], audio::UNITY_GAIN).map_err(|_| "MIX FAILED")?;
    if stereo != [[110, -210], [i16::MAX, i16::MIN]] {
        return Err("CHANNEL OR CLAMP");
    }
    Ok(())
}

#[cfg(all(test, not(orbis)))]
mod tests {
    use super::*;

    #[test]
    fn portable_probes_and_dispatch() {
        for (index, name) in NAMES.iter().enumerate() {
            assert!(name.is_ascii() && name.len() <= 15);
            if index != 2 {
                assert_eq!(run(index), Ok(()), "{name}");
            }
        }
        assert_eq!(run(NAMES.len()), Err("UNKNOWN PROBE"));
    }

    #[test]
    fn exclusive_scratch_preserves_existing_files_and_cleans_up() {
        let path = std::env::temp_dir().join(format!("lostsdk-probe-{}.tmp", std::process::id()));
        let cpath = CString::new(path.to_str().unwrap()).unwrap();
        File::create_new(&cpath)
            .unwrap()
            .write_all(b"keep")
            .unwrap();
        let collision = scratch(&cpath);
        let before = std::fs::read(&path).unwrap();
        fs::remove_file(&cpath).unwrap();
        assert_eq!(collision, Err("EXCLUSIVE CREATE"));
        assert_eq!(before, b"keep");
        assert_eq!(scratch(&cpath), Ok(()));
        assert!(!path.exists());
    }
}
