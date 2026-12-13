use std::{
    io,
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::mpsc,
    thread,
    time::Duration,
};

use crate::{model::Show, playback::MonotonicClock};

use super::server::{coordinator, serve_connection};

/// The local playback process owns this loopback Director for the lifetime of its local show.
pub struct LocalDirector {
    address: SocketAddr,
    _shutdown: mpsc::Sender<()>,
}

impl LocalDirector {
    pub fn start(show: Show, runner_id: &str, key: String) -> io::Result<Self> {
        Self::group(show, Some(runner_id), key, vec![])
    }
    pub fn group(
        show: Show,
        runner_id: Option<&str>,
        key: String,
        remotes: Vec<(String, bool)>,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let mut ids: Vec<_> = runner_id.into_iter().map(str::to_owned).collect();
        if ids.is_empty() && !remotes.iter().any(|(_, required)| *required) {
            return Err(io::Error::other(crate::localization::tr(
                "Select a required remote Runner",
            )));
        }
        ids.extend(remotes.iter().map(|(id, _)| id.clone()));
        let mut director = coordinator(show, ids)?;
        director.optional = remotes
            .into_iter()
            .filter_map(|(id, required)| (!required).then_some(id))
            .collect();
        let (shutdown, stop) = mpsc::channel();
        thread::Builder::new()
            .name("local-director".into())
            .spawn(move || {
                let clock = MonotonicClock::default();
                loop {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            if let Err(error) =
                                serve_connection(stream, &mut director, &clock, Some(&key))
                            {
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
