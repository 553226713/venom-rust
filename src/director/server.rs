use std::{
    collections::BTreeSet,
    io,
    net::{SocketAddr, TcpListener, TcpStream},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    model::Show,
    playback::{Clock, MonotonicClock},
    protocol::{ClusterSnapshot, IO_TIMEOUT, Request, Response, read_message, write_message},
};

use super::coordinator::Director;

pub fn serve(address: SocketAddr, expected_nodes: Vec<String>, show: Show) -> io::Result<()> {
    if !address.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Use a loopback address for the local Director",
        ));
    }
    let listener = TcpListener::bind(address)?;
    let mut director = coordinator(show, expected_nodes)?;
    let clock = MonotonicClock::default();
    eprintln!("Director listening on {}", listener.local_addr()?);

    for stream in listener.incoming() {
        if let Err(error) = serve_connection(stream?, &mut director, &clock, None) {
            eprintln!("Director connection: {error}");
        }
    }
    Ok(())
}

pub(super) fn coordinator(show: Show, expected_nodes: Vec<String>) -> io::Result<Director> {
    let unique_nodes = expected_nodes.iter().collect::<BTreeSet<_>>();
    if expected_nodes.is_empty()
        || unique_nodes.len() != expected_nodes.len()
        || expected_nodes.iter().any(|id| id.trim().is_empty())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Provide distinct, nonempty Runner IDs",
        ));
    }

    let session = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos()
        .try_into()
        .map_err(io::Error::other)?;
    if show.timeline.program.is_some() {
        write_message(
            io::sink(),
            &Response::Snapshot(Box::new(ClusterSnapshot {
                session,
                show: show.clone(),
                server_time: std::time::Duration::ZERO,
                current: Default::default(),
                pending: Some(Default::default()),
            })),
        )
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("Cannot send programme to Runner: {error}"),
            )
        })?;
    }
    Ok(Director::new(session, show, expected_nodes))
}

pub(super) fn serve_connection(
    mut stream: TcpStream,
    director: &mut Director,
    clock: &MonotonicClock,
    key: Option<&str>,
) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let request: Request = if let Some(key) = key {
        let (provided, request): (String, Request) = read_message(&mut stream)?;
        if provided != key {
            return write_message(stream, &Response::Rejected("Access denied".into()));
        }
        request
    } else {
        read_message(&mut stream)?
    };
    let response = director.handle(request, clock.now());
    write_message(&mut stream, &response)
}
