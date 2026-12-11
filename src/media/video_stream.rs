use std::{
    collections::VecDeque,
    io,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::Duration,
};

use super::{VideoFrame, frame_buffer::FrameBuffer, native_decoder::NativeDecoder};

const FRAME_CACHE_BYTES: usize = 64 * 1024 * 1024;
const LOOKAHEAD_FRAMES: usize = 8;

pub struct VideoStream {
    state: Arc<(Mutex<FrameBuffer>, Condvar)>,
    pub(crate) origin_nanos: i128,
}

impl VideoStream {
    pub(crate) fn open(path: PathBuf) -> io::Result<Self> {
        let state = Arc::new((Mutex::new(FrameBuffer::default()), Condvar::new()));
        let worker_state = state.clone();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("native-video".into())
            .spawn(move || {
                let (buffer, wake) = &*worker_state;
                let initialized = NativeDecoder::open(&path).and_then(|mut decoder| {
                    let first = decoder
                        .next_frame()?
                        .ok_or_else(|| io::Error::other("video has no decodable frames"))?;
                    let frames = (FRAME_CACHE_BYTES / first.rgba.len()).clamp(2, LOOKAHEAD_FRAMES);
                    buffer.lock().unwrap().frames.push_back(Arc::new(first));
                    let origin = decoder.origin_nanos()?;
                    Ok((decoder, frames, origin))
                });
                let (mut decoder, frames) = match initialized {
                    Ok((decoder, frames, origin)) => {
                        if ready_tx.send(Ok(origin)).is_err() {
                            return;
                        }
                        (decoder, frames)
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                        return;
                    }
                };
                if let Err(error) = run(&mut decoder, buffer, wake, frames) {
                    buffer.lock().unwrap().error = Some(error.to_string());
                }
            })?;
        let origin_nanos = ready_rx
            .recv()
            .map_err(|_| io::Error::other("video worker exited during initialization"))??;
        Ok(Self {
            state,
            origin_nanos,
        })
    }

    pub(crate) fn frame_at(&self, target: Duration) -> Option<Arc<VideoFrame>> {
        let (buffer, wake) = &*self.state;
        let mut buffer = buffer.lock().unwrap();
        if buffer.target != target {
            buffer.target = target;
            wake.notify_one();
        }
        buffer.frame_at(target)
    }

    pub(crate) fn error(&self) -> Option<String> {
        self.state.0.lock().unwrap().error.clone()
    }
}

impl Drop for VideoStream {
    fn drop(&mut self) {
        let (buffer, wake) = &*self.state;
        buffer.lock().unwrap().closed = true;
        wake.notify_one();
    }
}

fn run(
    decoder: &mut NativeDecoder,
    buffer: &Mutex<FrameBuffer>,
    wake: &Condvar,
    capacity: usize,
) -> io::Result<()> {
    loop {
        let mut current = buffer.lock().unwrap();
        current.trim();
        if current.closed {
            return Ok(());
        }
        if current.should_seek() {
            let target = current.target;
            drop(current);
            let (frames, eof) = seek_frames(decoder, target)?;
            let mut current = buffer.lock().unwrap();
            current.window_start = target.min(frames[0].timestamp);
            current.frames = frames;
            current.eof = eof;
        } else if !current.eof && current.frames.len() < capacity {
            drop(current);
            let decoded = decoder.next_frame()?;
            let mut current = buffer.lock().unwrap();
            if let Some(frame) = decoded {
                current.frames.push_back(Arc::new(frame));
            } else {
                current.eof = true;
            }
        } else {
            drop(wake.wait(current).unwrap());
        }
    }
}

fn seek_frames(
    decoder: &mut NativeDecoder,
    target: Duration,
) -> io::Result<(VecDeque<Arc<VideoFrame>>, bool)> {
    let (previous, following) = decoder.seek_frames(target)?;
    let eof = following.is_none();
    let frames: VecDeque<_> = previous
        .into_iter()
        .chain(following)
        .map(Arc::new)
        .collect();
    if frames.is_empty() {
        return Err(io::Error::other("video seek did not return a frame"));
    }
    Ok((frames, eof))
}
