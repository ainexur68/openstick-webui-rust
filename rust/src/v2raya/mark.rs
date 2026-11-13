//! Socket marking for the console's own proxy related sockets (latency tests,
//! subscription downloads) so TPROXY never captures them (v2raya_mark_linux.go).

use super::config::MARK;
use std::io;
use std::os::fd::RawFd;

/// Sets SO_MARK 255 on the socket. Needs CAP_NET_ADMIN, like in Go.
#[cfg(not(test))]
pub fn set_mark(fd: RawFd) -> io::Result<()> {
    let value: libc::c_int = MARK as libc::c_int;
    // SAFETY: fd is an open socket owned by the caller and value outlives the call.
    let rc = unsafe { libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_MARK, &value as *const _ as *const libc::c_void, std::mem::size_of::<libc::c_int>() as libc::socklen_t) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Unit tests run unprivileged, where SO_MARK would fail with EPERM.
#[cfg(test)]
pub fn set_mark(_fd: RawFd) -> io::Result<()> {
    let _ = MARK;
    Ok(())
}
