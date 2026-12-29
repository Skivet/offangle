//! Connects `Server` and `Link` to real UDP sockets.

use crate::link::Link;
use crate::protocol::MAX_PACKET;
use crate::server::Server;
use sim::TICK_RATE;
use std::io::{self, ErrorKind};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Reads one packet without waiting longer than the socket is set to. Errors
/// of single packets, such as "nobody listens there", are not failures.
fn read(socket: &UdpSocket, buffer: &mut [u8]) -> Option<(usize, SocketAddr)> {
    loop {
        match socket.recv_from(buffer) {
            Ok(packet) => return Some(packet),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::ConnectionReset | ErrorKind::Interrupted
                ) => {}
            Err(_) => return None,
        }
    }
}

/// Runs a server until `stop` is set.
pub fn serve(socket: &UdpSocket, server: &mut Server, stop: &AtomicBool) -> io::Result<()> {
    let tick = Duration::from_secs_f64(1.0 / TICK_RATE as f64);
    let mut buffer = [0; MAX_PACKET * 2];
    let mut next = Instant::now() + tick;
    while !stop.load(Ordering::Relaxed) {
        loop {
            let left = next.saturating_duration_since(Instant::now());
            if left < Duration::from_micros(20) {
                break;
            }
            socket.set_read_timeout(Some(left))?;
            if let Some((size, from)) = read(socket, &mut buffer) {
                let left = next.saturating_duration_since(Instant::now());
                let since = tick.saturating_sub(left).as_secs_f64();
                server.receive(from, &buffer[..size], since);
            }
        }
        server.advance();
        flush(socket, server);
        next += tick;
        // After a long pause, continue from now instead of catching up.
        if next + tick * 16 < Instant::now() {
            next = Instant::now() + tick;
        }
        for line in server.news.drain(..) {
            println!("{line}");
        }
    }
    server.close();
    flush(socket, server);
    Ok(())
}

fn flush(socket: &UdpSocket, server: &mut Server) {
    for (address, bytes) in server.outgoing.drain(..) {
        // A lost packet is handled like any other lost packet.
        let _ = socket.send_to(&bytes, address);
    }
}

/// A player's socket.
pub struct Line {
    socket: UdpSocket,
}

impl Line {
    /// `address` is a name or number, with or without a port.
    pub fn open(address: &str) -> io::Result<Self> {
        let address = address.trim();
        let has_port = address.parse::<SocketAddr>().is_ok()
            || address
                .rsplit_once(':')
                .is_some_and(|(host, port)| !host.contains(':') && port.parse::<u16>().is_ok());
        let found = if has_port {
            address.to_socket_addrs()
        } else {
            (address, crate::DEFAULT_PORT).to_socket_addrs()
        };
        // Nobody notices here if there is no server at an address. Those that
        // listen everywhere can be reached by IPv4, but not always by IPv6.
        let mut found: Vec<SocketAddr> = found?.collect();
        found.sort_by_key(SocketAddr::is_ipv6);
        let mut last = io::Error::new(ErrorKind::NotFound, "no such server");
        for address in found {
            let any = if address.is_ipv4() {
                "0.0.0.0:0"
            } else {
                "[::]:0"
            };
            let socket = UdpSocket::bind(any)?;
            socket.set_nonblocking(true)?;
            match socket.connect(address) {
                Ok(()) => return Ok(Self { socket }),
                Err(error) => last = error,
            }
        }
        Err(last)
    }

    pub fn receive(&self, link: &mut Link) {
        let mut buffer = [0; MAX_PACKET * 2];
        while let Some((size, _)) = read(&self.socket, &mut buffer) {
            link.receive(&buffer[..size]);
        }
    }

    pub fn send(&self, link: &mut Link) {
        for bytes in link.outgoing.drain(..) {
            let _ = self.socket.send(&bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "localhost" is often `::1` first, and servers listen on IPv4.
    #[test]
    fn a_name_with_several_addresses_finds_the_server() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let wait = Some(Duration::from_millis(500));
        server.set_read_timeout(wait).unwrap();
        let port = server.local_addr().unwrap().port();
        let line = Line::open(&format!("localhost:{port}")).unwrap();
        line.socket.send(b"hello").unwrap();
        let heard = server.recv_from(&mut [0; 16]);
        assert!(heard.is_ok(), "sent to {:?}", line.socket.peer_addr());
    }
}
