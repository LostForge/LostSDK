//! Local checks only. Requires a writable scratch path and initialized loopback.
#![cfg_attr(orbis, no_std, no_main)]
#![forbid(unsafe_code)]

extern crate alloc;
use core::net::{Ipv4Addr, SocketAddrV4};
use orbis::{
    fs::{self, File},
    memory,
    net::{self, UdpSocket},
    rt::debug,
    thread,
};

orbis::entry!(run);

fn run() -> i32 {
    let Ok(mut buf) = memory::try_zeroed(64) else {
        let _ = debug(c"allocation failed\n");
        return 1;
    };
    let _ = debug(c"heap ok\n");
    let mut status = 0;
    if file_check(&mut buf[..4]).is_ok() {
        let _ = debug(c"file ok\n");
    } else {
        let _ = debug(c"file check failed\n");
        status |= 2;
    }
    if loopback(&mut buf).is_ok() {
        let _ = debug(c"UDP ok\n");
    } else {
        let _ = debug(c"UDP check failed\n");
        status |= 4;
    }
    status
}

fn file_check(buf: &mut [u8]) -> Result<(), ()> {
    let scratch = option_env!("LOSTSDK_SMOKE_FILE").unwrap_or("lostsdk-smoke.tmp");
    let path = alloc::ffi::CString::new(scratch).map_err(|_| ())?;
    let scratch = path.as_c_str();
    let mut output = File::create_new(scratch).map_err(|_| ())?;
    let result = output.write_all(b"test");
    drop(output);
    let result = result.and_then(|_| File::open(scratch)?.read_exact(buf));
    fs::remove_file(scratch).map_err(|_| ())?;
    result.map_err(|_| ())?;
    if buf == b"test" { Ok(()) } else { Err(()) }
}

fn loopback(buf: &mut [u8]) -> Result<(), ()> {
    let bind = || UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).map_err(|_| ());
    let tx = bind()?;
    let rx = bind()?;
    let dst = rx.local_addr().map_err(|_| ())?;
    let src = tx.local_addr().map_err(|_| ())?;
    if tx.send_to(b"ping", dst) != Ok(4) {
        return Err(());
    }
    for _ in 0..200 {
        match rx.recv_from(buf) {
            Ok((4, from)) if from == src && &buf[..4] == b"ping" => return Ok(()),
            Err(net::Error::WouldBlock) => thread::sleep_us(1000).map_err(|_| ())?,
            _ => return Err(()),
        }
    }
    Err(())
}
