use super::*;

unsafe extern "C" {
    fn capsule_udp_open(ip: *const u8, port: u16) -> i32;
    fn capsule_udp_close(fd: i32);
    fn capsule_udp_send(fd: i32, bytes: *const u8, size: usize) -> i32;
    fn capsule_udp_receive(fd: i32, bytes: *mut u8, size: usize) -> i32;
}

pub(super) struct Socket(i32);
impl Socket {
    pub fn open(addr: SocketAddrV4) -> Result<Self> {
        let fd = unsafe { capsule_udp_open(addr.ip().octets().as_ptr(), addr.port()) };
        ensure!(fd >= 0, "UDP open failed: {fd:08x}");
        Ok(Self(fd))
    }
    pub fn receive(&self, packet: &mut [u8]) -> Result<usize> {
        let n = unsafe { capsule_udp_receive(self.0, packet.as_mut_ptr(), packet.len()) };
        ensure!(
            n >= 0 && n as usize <= packet.len(),
            "UDP receive failed: {n:08x}"
        );
        Ok(n as usize)
    }
    pub fn send(&self, packet: &[u8]) -> Result<()> {
        let n = unsafe { capsule_udp_send(self.0, packet.as_ptr(), packet.len()) };
        ensure!(n as usize == packet.len(), "UDP send failed: {n:08x}");
        Ok(())
    }
}
impl Drop for Socket {
    fn drop(&mut self) {
        unsafe { capsule_udp_close(self.0) }
    }
}
