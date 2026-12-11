use std::{
    io,
    net::SocketAddr,
    num::NonZeroU32,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use crate::protocol::{Request, Response, exchange};

use super::{
    ClusterAudio, ClusterView, clock_sample::ClockSample, cluster_state::ClusterState,
    media_preloader::MediaPreloader,
};

const POLL_INTERVAL: Duration = Duration::from_millis(40);

pub struct ClusterConnection {
    state: Arc<Mutex<ClusterState>>,
    _shutdown: mpsc::Sender<()>,
}

impl ClusterConnection {
    pub fn start(
        address: SocketAddr,
        id: String,
        cache: PathBuf,
        audio_rate: Option<NonZeroU32>,
    ) -> io::Result<Self> {
        let state = Arc::new(Mutex::new(ClusterState::default()));
        let worker_state = state.clone();
        let (shutdown, shutdown_rx) = mpsc::channel();
        thread::Builder::new()
            .name(format!("director-{id}"))
            .spawn(move || {
                let mut preloader = MediaPreloader::new(cache, audio_rate);
                loop {
                    let missing = worker_state.lock().unwrap().missing_media();
                    if let Some((id, result)) = preloader.step(missing) {
                        worker_state.lock().unwrap().complete_media(id, result);
                    }
                    let request =
                        Request::Poll(worker_state.lock().unwrap().report(&id, Instant::now()));
                    let sent = Instant::now();
                    let response = exchange(address, &request);
                    let received = Instant::now();
                    {
                        let mut state = worker_state.lock().unwrap();
                        match response {
                            Ok(Response::Snapshot(snapshot)) => {
                                let sample = ClockSample::new(sent, received, snapshot.server_time);
                                state.receive(*snapshot, sample);
                            }
                            Ok(Response::Rejected(message)) => state.reject(message),
                            _ => state.connected = false,
                        }
                    }
                    if !matches!(
                        shutdown_rx.recv_timeout(POLL_INTERVAL),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            })?;
        Ok(Self {
            state,
            _shutdown: shutdown,
        })
    }

    pub fn audio(&self) -> ClusterAudio {
        ClusterAudio::new(self.state.clone())
    }

    pub fn view(&self) -> ClusterView {
        self.state.lock().unwrap().view(Instant::now())
    }

    pub fn set_output_error(&self, error: Option<&str>) {
        let mut state = self.state.lock().unwrap();
        if state.output_error.as_deref() != error {
            state.output_error = error.map(str::to_owned);
        }
    }
}
