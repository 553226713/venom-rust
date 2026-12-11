use std::{
    io,
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::mpsc,
    thread,
    time::Duration,
};

use crate::{model::Show, playback::MonotonicClock};

use super::server::{coordinator, serve_connection};

/// The Producer owns this loopback Director for the lifetime of its local show.
pub struct LocalDirector {
    address: SocketAddr,
    _shutdown: mpsc::Sender<()>,
}

impl LocalDirector {
    pub fn start(show: Show, runner_id: &str) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let mut director = coordinator(show, vec![runner_id.to_owned()])?;
        let (shutdown, stop) = mpsc::channel();
        thread::Builder::new()
            .name("local-director".into())
            .spawn(move || {
                let clock = MonotonicClock::default();
                loop {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            if let Err(error) = serve_connection(stream, &mut director, &clock) {
                                eprintln!("Director connection: {error}");
                            }
                            if matches!(
                                stop.try_recv(),
                                Err(mpsc::TryRecvError::Disconnected) | Ok(())
                            ) {
                                break;
                            }
                        }
                        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                            if !matches!(
                                stop.recv_timeout(Duration::from_millis(4)),
                                Err(mpsc::RecvTimeoutError::Timeout)
                            ) {
                                break;
                            }
                        }
                        Err(error) => {
                            eprintln!("Director listener: {error}");
                            break;
                        }
                    }
                }
            })?;
        Ok(Self {
            address,
            _shutdown: shutdown,
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }
}
