//! Joining a server, and running one for friends.

use net::socket::{Line, serve};
use net::{Link, Server, Settings};
use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::JoinHandle;

/// A connection to a server. Dropping it leaves the server.
pub struct Online {
    pub link: Link,
    line: Option<Line>,
    /// Looking up a name can take seconds, so another thread does it.
    opening: Option<Receiver<std::io::Result<Line>>>,
}

impl Online {
    pub fn join(address: &str, name: &str, password: &str) -> Self {
        let (sender, opening) = channel();
        let address = address.to_string();
        std::thread::spawn(move || sender.send(Line::open(&address)));
        Self {
            link: Link::new(name, password),
            line: None,
            opening: Some(opening),
        }
    }

    /// Takes in what has arrived. Fails if there is no such server.
    pub fn receive(&mut self) -> Result<(), String> {
        if let Some(opening) = &self.opening {
            match opening.try_recv() {
                Ok(Ok(line)) => self.line = Some(line),
                Ok(Err(error)) => return Err(error.to_string()),
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => return Err("no such server".into()),
            }
            self.opening = None;
        }
        if let Some(line) = &self.line {
            line.receive(&mut self.link);
        }
        Ok(())
    }

    pub fn send(&mut self) {
        if let Some(line) = &self.line {
            line.send(&mut self.link);
        }
    }

    pub fn is_open(&self) -> bool {
        self.line.is_some()
    }
}

impl Drop for Online {
    fn drop(&mut self) {
        self.link.leave();
        self.send();
    }
}

/// A server inside the game. Dropping it closes it.
pub struct Host {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Host {
    pub fn start(settings: Settings, address: &str, seed: u64) -> std::io::Result<Self> {
        let socket = UdpSocket::bind(address)?;
        let stop = Arc::new(AtomicBool::new(false));
        let told = stop.clone();
        let thread = std::thread::Builder::new()
            .name("server".into())
            .spawn(move || {
                let mut server = Server::new(settings, seed);
                if let Err(error) = serve(&socket, &mut server, &told) {
                    eprintln!("The server failed: {error}");
                }
            })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
