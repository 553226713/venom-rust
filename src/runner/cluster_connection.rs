use std::{
    io,
    net::SocketAddr,
    num::NonZeroU32,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use crate::protocol::{Request, Response, exchange_with_key};

use super::{
    ClusterAudio, ClusterView, clock_sample::ClockSample, cluster_state::ClusterState,
    media_preloader::MediaPreloader,
};

const POLL_INTERVAL: Duration = Duration::from_millis(40);

pub struct ClusterConnection {
    state: Arc<Mutex<ClusterState>>,
    _shutdown: mpsc::Sender<()>,
    black: Arc<std::sync::atomic::AtomicBool>,
}

impl ClusterConnection {
    pub fn start(
        address: SocketAddr,
        id: String,
        cache: PathBuf,
        audio_rate: Option<NonZeroU32>,
    ) -> io::Result<Self> {
        let state = Arc::new(Mutex::new(ClusterState::default()));
        let black = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_black = black.clone();
        let worker_state = state.clone();
        let (shutdown, shutdown_rx) = mpsc::channel();
        thread::Builder::new()
            .name(format!("director-{id}"))
            .spawn(move || {
                let key = std::env::var("VENOM_LOCAL_KEY").ok();
                let mut preloader = MediaPreloader::new(cache.clone(), audio_rate);
                let mut staged_loader = MediaPreloader::new(cache, audio_rate);
                let pair = std::env::var("VENOM_PAIR").ok();
                preloader.peer = pair.clone().map(|code| (address, code));
                staged_loader.peer = preloader.peer.clone();
                loop {
                    let report = {
                        let mut state = worker_state.lock().unwrap();
                        state.activate_due(Instant::now());
                        // Staging another show must not stop the active playhead's prefetch.
                        if let Some((key, result)) = preloader.step(state.missing_media()) {
                            state.complete_media(key, result);
                        }
                        let staging = state.staging().is_some();
                        let missing = state.staging().and_then(ClusterState::missing_media);
                        if let Some((key, result)) = staged_loader.step(missing)
                            && let Some(next) = state.staging()
                        {
                            next.complete_media(key, result);
                        }
                        let mut report = state.incoming().report(&id, Instant::now());
                        if staging {
                            staged_loader.report(&mut report);
                        } else {
                            preloader.report(&mut report);
                        }
                        report
                    };
                    let request = Request::Poll(report);
                    let sent = Instant::now();
                    let mut staging = false;
                    let mut outputs = vec![];
                    let response = if let Some(code) = &pair {
                        crate::protocol::Peer::exchange(address, code, &request).map(
                            |(black, switching, program, response)| {
                                staging = switching;
                                outputs = program;
                                worker_black.store(black, std::sync::atomic::Ordering::Relaxed);
                                response
                            },
                        )
                    } else {
                        exchange_with_key(address, &request, key.as_deref())
                    };
                    let received = Instant::now();
                    {
                        let mut state = worker_state.lock().unwrap();
                        match response {
                            Ok(Response::Snapshot(snapshot)) => {
                                let sample = ClockSample::new(sent, received, snapshot.server_time);
                                state.route(*snapshot, sample, staging, outputs);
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
            black,
            _shutdown: shutdown,
        })
    }

    pub fn output_state(&self, outputs: Vec<String>) -> Vec<String> {
        let mut state = self.state.lock().unwrap();
        state.outputs = outputs;
        state.program_outputs.clone()
    }
    pub fn black(&self) -> bool {
        self.black.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn audio(&self) -> ClusterAudio {
        ClusterAudio::new(self.state.clone())
    }

    pub fn staged_scene(&self) -> Option<(u64, super::ClusterScene)> {
        let mut state = self.state.lock().unwrap();
        let next = state.staging()?;
        if next.missing_media().is_some() {
            return None;
        }
        Some((next.session()?, next.view(Instant::now()).scene?))
    }
    pub fn prepared_outputs(
        &self,
        session: u64,
        outputs: Vec<String>,
        ready: bool,
        error: Option<String>,
    ) {
        if let Some(next) = self.state.lock().unwrap().staging()
            && next.session() == Some(session)
        {
            next.outputs = outputs;
            next.preparing_projection = !ready;
            next.output_error = error;
        }
    }
    pub fn view(&self) -> ClusterView {
        let mut state = self.state.lock().unwrap();
        let now = Instant::now();
        state.activate_due(now);
        state.view(now)
    }

    pub fn set_projection_ready(&self, ready: bool) {
        self.state.lock().unwrap().preparing_projection = !ready;
    }
    pub fn set_output_error(&self, error: Option<&str>) {
        let mut state = self.state.lock().unwrap();
        if state.output_error.as_deref() != error {
            state.output_error = error.map(str::to_owned);
        }
    }
}
