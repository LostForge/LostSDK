//! Nonblocking UDP over IPv4. The host backend uses the OS loopback stack in tests.

#![cfg_attr(orbis, no_std)]
#![forbid(unsafe_code)]

use core::net::SocketAddrV4;
#[cfg(orbis)]
use orbis_sys::udp::UdpSocket as Backend;
#[cfg(not(orbis))]
use std::net::UdpSocket as Backend;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Retry on a later tick.
    WouldBlock,
    /// Platform-specific error number, if available.
    Io(Option<i32>),
}

#[cfg(orbis)]
impl From<i32> for Error {
    fn from(code: i32) -> Self {
        match code {
            orbis_sys::udp::EWOULDBLOCK => Self::WouldBlock,
            _ => Self::Io(Some(code)),
        }
    }
}

#[cfg(not(orbis))]
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::WouldBlock => Self::WouldBlock,
            _ => Self::Io(error.raw_os_error()),
        }
    }
}

#[cfg(not(orbis))]
fn ipv4(addr: std::net::SocketAddr) -> Result<SocketAddrV4, Error> {
    match addr {
        std::net::SocketAddr::V4(addr) => Ok(addr),
        std::net::SocketAddr::V6(_) => Err(Error::Io(None)),
    }
}

/// An IPv4 datagram endpoint. Dropping it closes the socket.
pub struct UdpSocket(Backend);

impl UdpSocket {
    /// Bind to a local interface. Port zero asks the OS to select a port.
    pub fn bind(addr: SocketAddrV4) -> Result<Self, Error> {
        let socket = Backend::bind(addr)?;
        #[cfg(not(orbis))]
        socket.set_nonblocking(true)?;
        Ok(Self(socket))
    }

    pub fn local_addr(&self) -> Result<SocketAddrV4, Error> {
        let addr = self.0.local_addr()?;
        #[cfg(not(orbis))]
        let addr = ipv4(addr)?;
        Ok(addr)
    }

    /// Send one datagram without waiting for buffer space.
    pub fn send_to(&self, data: &[u8], dst: SocketAddrV4) -> Result<usize, Error> {
        Ok(self.0.send_to(data, dst)?)
    }

    /// Receive one datagram and its source, or return [`Error::WouldBlock`].
    /// Use a buffer large enough for a full datagram to avoid truncation or loss.
    pub fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddrV4), Error> {
        let (n, addr) = self.0.recv_from(buf)?;
        #[cfg(not(orbis))]
        let addr = ipv4(addr)?;
        Ok((n, addr))
    }
}

#[cfg(all(test, not(orbis)))]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;
    use std::time::{Duration, Instant};

    #[test]
    fn loopback_preserves_datagram_and_source() {
        let local = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0);
        let tx = UdpSocket::bind(local).unwrap();
        let rx = UdpSocket::bind(local).unwrap();
        let mut buf = [0; 8];
        assert_eq!(rx.recv_from(&mut buf), Err(Error::WouldBlock));
        assert_eq!(tx.send_to(b"ping", rx.local_addr().unwrap()), Ok(4));
        let deadline = Instant::now() + Duration::from_secs(2);
        let (n, src) = loop {
            match rx.recv_from(&mut buf) {
                Err(Error::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                result => break result.unwrap(),
            }
        };
        assert_eq!(src, tx.local_addr().unwrap());
        assert_eq!(&buf[..n], b"ping");
    }
}
