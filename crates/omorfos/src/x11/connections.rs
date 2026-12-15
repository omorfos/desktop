//! Whether a change of compositor would cut off an X client (ADR 60).
//! Even a program with only Wayland windows can be one (#139, #263).

use std::io::{self, Read};

use super::{Compositor, Role, SOCKETS, X11};

impl Compositor {
    /// A sandbox in a different network namespace can have an X window
    /// even though its connection is absent from our socket list.
    pub(crate) fn has_x11_window(&self) -> bool {
        self.windows
            .iter()
            .any(|mapped| matches!(mapped.role, Role::X11(_)))
    }
}

/// Why Xwayland cannot safely be replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    /// An X client is still connected.
    Connected,
    /// The kernel's list was unavailable or incomplete.
    Unknown,
}

impl Wait {
    /// What to say on a request by hand, or for an update.
    pub(crate) fn message(self, update: bool) -> &'static str {
        match (self, update) {
            (Self::Connected, true) => "waits-for-x11",
            (Self::Connected, false) => "restart-uses-x11",
            (Self::Unknown, _) => "x11-check-failed",
        }
    }
}

impl X11 {
    /// Checked only when about to replace the compositor. Do not ask
    /// the X server itself: it may be waiting on this very turn.
    pub(crate) fn wait(&self) -> Option<Wait> {
        let number = self.server.as_ref()?.process.display_number();
        check(number, std::fs::File::open("/proc/net/unix"))
    }
}

/// Bound the work even on a machine with many thousands of sockets.
const LIMIT: u64 = 512 * 1024;

fn check(number: u32, sockets: io::Result<impl Read>) -> Option<Wait> {
    let mut list = Vec::new();
    let read = sockets.and_then(|file| file.take(LIMIT).read_to_end(&mut list));
    if read.is_err() || list.len() as u64 == LIMIT {
        return Some(Wait::Unknown);
    }
    // Linux gives the accepted end the same name as the listener.
    // Smithay hands the window manager a private, unnamed socket pair.
    // Names need not be UTF-8. Match the whole name, including on X1
    // beside X10, and both forms Xwayland listens on.
    let path = format!("{SOCKETS}/X{number}");
    let mut listener = false;
    for line in list.split(|&byte| byte == b'\n') {
        let mut fields = line.split(|&byte| byte == b' ');
        let name = fields.next_back().unwrap_or_default();
        if name.strip_prefix(b"@").unwrap_or(name) != path.as_bytes() {
            continue;
        }
        let mut fields = fields.filter(|field| !field.is_empty());
        // Num RefCount Protocol Flags Type St Inode Path
        let flags = fields.nth(3);
        if fields.next() == Some(b"0001") {
            if flags != Some(b"00010000") {
                return Some(Wait::Connected);
            }
            listener = true;
        }
    }
    (!listener).then_some(Wait::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_streams_connected_to_our_display_hold_the_update_back() {
        let mut list = b"0: 2 0 00010000 0001 01 1 @/tmp/.X11-unix/X1\n\
                         0: 3 0 00000000 0001 03 2 /tmp/.X11-unix/X10\n\
                         0: 3 0 00000000 0002 03 3 @/tmp/.X11-unix/X1\n\
                         0: 3 0 00000000 0001 03 4 @\xff\n"
            .to_vec();
        assert_eq!(check(1, Ok(&list[..])), None);
        list.extend_from_slice(b"0: 3 0 00000000 0001 03 5 /tmp/.X11-unix/X1\n");
        let reason = check(1, Ok(&list[..])).unwrap();
        assert_eq!(reason, Wait::Connected);
        assert_eq!(reason.message(false), "restart-uses-x11");
        assert_eq!(reason.message(true), "waits-for-x11");
    }

    #[test]
    fn a_missing_or_incomplete_list_is_not_permission_to_close_the_x_server() {
        let missing = Err::<&[u8], _>(io::Error::from(io::ErrorKind::PermissionDenied));
        assert_eq!(check(1, missing), Some(Wait::Unknown));
        assert_eq!(check(1, Ok(io::empty())), Some(Wait::Unknown));
        assert_eq!(check(1, Ok(io::repeat(0))), Some(Wait::Unknown));
        assert_eq!(Wait::Unknown.message(false), "x11-check-failed");
        assert_eq!(Wait::Unknown.message(true), "x11-check-failed");
    }
}
