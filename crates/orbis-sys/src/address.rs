use core::net::{Ipv4Addr, SocketAddrV4};

pub(crate) const AF_INET: u8 = 2;
const EAFNOSUPPORT: i32 = 47;

#[repr(C)]
#[derive(Default)]
pub(crate) struct Address {
    len: u8,
    family: u8,
    port: u16,
    ip: u32,
    zero: [u8; 8],
}

pub(crate) const ADDR_LEN: u32 = size_of::<Address>() as u32;
const _: () = assert!(ADDR_LEN == 16 && align_of::<Address>() == 4);
const _: () =
    assert!(core::mem::offset_of!(Address, port) == 2 && core::mem::offset_of!(Address, ip) == 4);

impl Address {
    pub(crate) fn encode(addr: SocketAddrV4) -> Self {
        Self {
            len: ADDR_LEN as u8,
            family: AF_INET,
            port: addr.port().to_be(),
            ip: u32::from_ne_bytes(addr.ip().octets()),
            zero: [0; 8],
        }
    }

    pub(crate) fn decode(self, len: u32) -> Result<SocketAddrV4, i32> {
        if len != ADDR_LEN || self.family != AF_INET {
            return Err(EAFNOSUPPORT);
        }
        let ip = Ipv4Addr::from(self.ip.to_ne_bytes());
        Ok(SocketAddrV4::new(ip, u16::from_be(self.port)))
    }
}

#[test]
fn network_byte_order_and_bad_addresses() {
    let addr = SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 0x1234);
    let raw = Address::encode(addr);
    assert_eq!((raw.len, raw.family), (16, 2));
    assert_eq!(raw.port.to_ne_bytes(), [0x12, 0x34]);
    assert_eq!(raw.ip.to_ne_bytes(), [192, 0, 2, 1]);
    assert_eq!(raw.zero, [0; 8]);
    assert_eq!(raw.decode(16), Ok(addr));
    assert_eq!(Address::encode(addr).decode(15), Err(EAFNOSUPPORT));
    assert_eq!(Address::default().decode(16), Err(EAFNOSUPPORT));
}
