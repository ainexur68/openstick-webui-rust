//! Management listeners with optional `SO_BINDTODEVICE` (listener*.go).
//!
//! Device binding applies only to the management listeners, not to outbound
//! speed tests, DNS diagnostics, or local SSH/PAM authentication connections.

use crate::actions::valid_interface;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::os::fd::AsRawFd;
use tokio::net::{TcpListener, TcpSocket};

/// Go style address: `:443` listens on every interface, dual stack when possible.
fn resolve(address: &str) -> io::Result<Vec<SocketAddr>> {
    match address.strip_prefix(':') {
        Some(port) => {
            let port: u16 = port.parse().map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, format!("invalid port in {address:?}")))?;
            Ok(vec![SocketAddr::from(([0u16; 8], port)), SocketAddr::from(([0, 0, 0, 0], port))])
        }
        None => Ok(address.to_socket_addrs()?.collect()),
    }
}

fn bind_one(addr: SocketAddr, device: &str) -> io::Result<TcpListener> {
    let socket = if addr.is_ipv6() { TcpSocket::new_v6()? } else { TcpSocket::new_v4()? };
    socket.set_reuseaddr(true)?;
    if !device.is_empty() {
        // Fail closed: a missing interface or unavailable privilege must not
        // silently fall back to an unbound socket.
        let name = std::ffi::CString::new(device).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid management interface"))?;
        // SAFETY: valid fd, pointer and length for the option value.
        let rc = unsafe { libc::setsockopt(socket.as_raw_fd(), libc::SOL_SOCKET, libc::SO_BINDTODEVICE, name.as_ptr().cast(), name.as_bytes().len() as libc::socklen_t) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    socket.bind(addr)?;
    socket.listen(1024)
}

pub fn management_listener(address: &str, device: &str) -> io::Result<TcpListener> {
    if !device.is_empty() && !valid_interface(device) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid management interface"));
    }
    let mut last = io::Error::new(io::ErrorKind::InvalidInput, "no usable listen address");
    for addr in resolve(address)? {
        match bind_one(addr, device) {
            Ok(l) => return Ok(l),
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn loopback() {
        let l = management_listener("127.0.0.1:0", "").unwrap();
        assert!(l.local_addr().unwrap().port() != 0);
    }

    #[tokio::test]
    async fn rejects_invalid_device() {
        for device in ["-br0", "../br0", "br0;reboot", "interface-name-too-long"] {
            assert!(management_listener("127.0.0.1:0", device).is_err(), "invalid interface {device:?} accepted");
        }
    }

    #[tokio::test]
    async fn fails_closed() {
        assert!(management_listener("127.0.0.1:0", "no-such-iface").is_err(), "nonexistent interface must not fall back to a normal listener");
    }

    #[tokio::test]
    async fn linux_device_binding() {
        let l = match management_listener("127.0.0.1:0", "lo") {
            Ok(l) => l,
            Err(e) if matches!(e.raw_os_error(), Some(libc::EPERM) | Some(libc::EACCES)) => return, // needs permission to bind to a device
            Err(e) => panic!("{e}"),
        };
        let mut buf = [0 as libc::c_char; 16];
        let mut len = buf.len() as libc::socklen_t;
        // SAFETY: valid fd and buffers.
        let rc = unsafe { libc::getsockopt(l.as_raw_fd(), libc::SOL_SOCKET, libc::SO_BINDTODEVICE, buf.as_mut_ptr().cast(), &mut len) };
        assert_eq!(rc, 0);
        let name = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned();
        assert_eq!(name, "lo", "socket not actually device-bound");
    }
}
