//! IPv4 datagrams via libkernel. Layout and flags from ps4-homebrew-dev/sdk
//! v0.11, `netinet/in.h`, `sys/socket.h` and `errno.h`.

use crate::{
    address::{ADDR_LEN, AF_INET, Address},
    errno,
    raw::close,
};
use core::net::SocketAddrV4;

const SOCK_DGRAM: i32 = 2;
const MSG_DONTWAIT: i32 = 0x80;
pub const EWOULDBLOCK: i32 = 35;
unsafe extern "C" {
    fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
    fn bind(fd: i32, addr: *const Address, len: u32) -> i32;
    #[cfg_attr(shadps4, link_name = "sceNetGetsockname")]
    fn getsockname(fd: i32, addr: *mut Address, len: *mut u32) -> i32;
    #[cfg(shadps4)]
    fn sceNetErrnoLoc() -> *mut i32;
    fn sendto(
        fd: i32,
        data: *const u8,
        size: usize,
        flags: i32,
        addr: *const Address,
        len: u32,
    ) -> SendSize;
    fn recvfrom(
        fd: i32,
        data: *mut u8,
        size: usize,
        flags: i32,
        addr: *mut Address,
        len: *mut u32,
    ) -> isize;
}

// shadPS4 0.21 registers sys_sendto with a 32-bit result.
#[cfg(shadps4)]
type SendSize = i32;
#[cfg(not(shadps4))]
type SendSize = isize;

/// Owns exactly one nonblocking IPv4 datagram endpoint.
pub struct UdpSocket(i32);

impl UdpSocket {
    pub fn bind(addr: SocketAddrV4) -> Result<Self, i32> {
        // SAFETY: supported domain/type and the default protocol for UDP.
        let fd = unsafe { socket(AF_INET.into(), SOCK_DGRAM, 0) };
        if fd < 0 {
            return Err(errno());
        }
        let sock = Self(fd);
        let addr = Address::encode(addr);
        // SAFETY: the descriptor is live and addr is initialized for ADDR_LEN bytes.
        if unsafe { bind(fd, &addr, ADDR_LEN) } < 0 {
            return Err(errno());
        }
        Ok(sock)
    }

    pub fn local_addr(&self) -> Result<SocketAddrV4, i32> {
        let mut addr = Address::default();
        let mut len = ADDR_LEN;
        // SAFETY: the two out-pointers are disjoint and len describes addr's capacity.
        if unsafe { getsockname(self.0, &mut addr, &mut len) } < 0 {
            #[cfg(shadps4)]
            // SAFETY: The failed Net call initialized the thread-local Net error cell.
            return Err(unsafe { *sceNetErrnoLoc() });
            #[cfg(not(shadps4))]
            return Err(errno());
        }
        addr.decode(len)
    }

    pub fn send_to(&self, data: &[u8], dst: SocketAddrV4) -> Result<usize, i32> {
        let addr = Address::encode(dst);
        // SAFETY: both inputs are readable for the specified lengths until return.
        let n = unsafe {
            sendto(
                self.0,
                data.as_ptr(),
                data.len(),
                MSG_DONTWAIT,
                &addr,
                ADDR_LEN,
            )
        };
        usize::try_from(n).map_err(|_| errno())
    }

    pub fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddrV4), i32> {
        let mut addr = Address::default();
        let mut len = ADDR_LEN;
        // SAFETY: all three outputs are disjoint, writable and sized as specified.
        let n = unsafe {
            recvfrom(
                self.0,
                buf.as_mut_ptr(),
                buf.len(),
                MSG_DONTWAIT,
                &mut addr,
                &mut len,
            )
        };
        let n = usize::try_from(n).map_err(|_| errno())?;
        Ok((n, addr.decode(len)?))
    }
}

impl Drop for UdpSocket {
    fn drop(&mut self) {
        // SAFETY: only this owner closes the descriptor, including on bind failure.
        unsafe { close(self.0) };
    }
}
