//! Tells systemd how the service is doing, if it was started by systemd
//! (`Type=notify`, `WatchdogSec=`). See sd_notify(3).

use std::os::unix::net::UnixDatagram;

pub struct Notify(Option<(UnixDatagram, std::ffi::OsString)>);

impl Notify {
    pub fn from_environment() -> Self {
        let address = std::env::var_os("NOTIFY_SOCKET").filter(|a| !a.is_empty());
        let socket = UnixDatagram::unbound().ok();
        if let Some(socket) = &socket {
            // The watchdog must never wait for systemd.
            let _ = socket.set_nonblocking(true);
        }
        Self(socket.zip(address))
    }

    pub fn say(&self, what: &str) {
        let Some((socket, address)) = &self.0 else {
            return;
        };
        // If systemd does not hear it, it will do what it does with a frozen
        // service: end it. There is nobody else to tell.
        let _ = Self::send(socket, address, what);
    }

    fn send(
        socket: &UnixDatagram,
        address: &std::ffi::OsStr,
        what: &str,
    ) -> std::io::Result<usize> {
        #[cfg(target_os = "linux")]
        if let Some(name) = address.to_str().and_then(|a| a.strip_prefix('@')) {
            use std::os::linux::net::SocketAddrExt;
            let address = std::os::unix::net::SocketAddr::from_abstract_name(name)?;
            return socket.send_to_addr(what.as_bytes(), &address);
        }
        socket.send_to(what.as_bytes(), address)
    }
}
