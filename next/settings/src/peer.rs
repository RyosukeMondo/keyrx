//! Who is at the other end of a connection from this computer.
//!
//! On Linux every user sees the arguments of every program, and the address of
//! the page, with its token, is one of the browser's. So the token alone does
//! not say that it is the same user; the kernel does.
#[cfg(not(target_os = "linux"))]
use std::net::TcpStream;

#[cfg(target_os = "linux")]
pub use linux::same_user;

/// The other systems have no such table: there the token alone decides.
#[cfg(not(target_os = "linux"))]
pub fn same_user(_: &TcpStream) -> bool {
    true
}

#[cfg(target_os = "linux")]
mod linux {
    use std::net::{SocketAddr, TcpStream};
    use std::os::unix::fs::MetadataExt;

    /// An address as `/proc/net/tcp` has it: the four bytes as one number of this
    /// computer.
    fn written(address: SocketAddr) -> Option<String> {
        let SocketAddr::V4(address) = address else {
            return None;
        };
        let ip = u32::from_ne_bytes(address.ip().octets());
        Some(format!("{ip:08X}:{:04X}", address.port()))
    }

    /// The user of the socket with these two ends.
    fn user_of(table: &str, this: &str, other: &str) -> Option<u32> {
        let row = table.lines().find_map(|line| {
            let mut fields = line.split_whitespace().skip(1);
            (fields.next() == Some(this) && fields.next() == Some(other)).then_some(fields)
        });
        row?.nth(4)?.parse().ok()
    }

    /// Whether the same user is at the other end. What cannot be read is a no.
    pub fn same_user(stream: &TcpStream) -> bool {
        let ask = || {
            let theirs = written(stream.peer_addr().ok()?)?;
            let ours = written(stream.local_addr().ok()?)?;
            let table = std::fs::read_to_string("/proc/net/tcp").ok()?;
            let me = std::fs::metadata("/proc/self").ok()?.uid();
            Some(user_of(&table, &theirs, &ours)? == me)
        };
        ask().unwrap_or(false)
    }

    #[cfg(test)]
    mod tests {
        #![allow(clippy::unwrap_used)]
        use super::*;
        use std::net::TcpListener;

        const TABLE: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 1 1 0 100 0 0 10 0\n\
   1: 0100007F:1F90 0100007F:C350 01 00000000:00000000 00:00000000 00000000  1000        0 2 1 0 20 4 30 10 -1\n\
   2: 0100007F:C350 0100007F:1F90 01 00000000:00000000 00:00000000 00000000  1001        0 3 1 0 20 4 30 10 -1\n";

        #[test]
        fn the_user_is_that_of_the_far_end_and_not_of_ours() {
            let [server, client] = ["0100007F:1F90", "0100007F:C350"];
            assert_eq!(user_of(TABLE, client, server), Some(1001));
            assert_eq!(user_of(TABLE, server, client), Some(1000));
            assert_eq!(user_of(TABLE, "0100007F:C351", server), None);
        }

        #[test]
        fn a_connection_of_this_process_is_one_of_this_user() {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, _) = listener.accept().unwrap();
            assert!(same_user(&server));
            drop(client);
        }
    }
}
