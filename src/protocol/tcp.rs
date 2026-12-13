use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

use serde::{Serialize, de::DeserializeOwned};

use super::{Request, Response};

const VERSION: u16 = 1;
const MAX_MESSAGE_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const IO_TIMEOUT: Duration = Duration::from_millis(500);

pub fn exchange(address: SocketAddr, request: &Request) -> io::Result<Response> {
    exchange_with_key(address, request, None)
}
pub fn exchange_with_key(
    address: SocketAddr,
    request: &Request,
    key: Option<&str>,
) -> io::Result<Response> {
    let mut stream = TcpStream::connect_timeout(&address, IO_TIMEOUT)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    if let Some(key) = key {
        write_message(&mut stream, &(key, request))?
    } else {
        write_message(&mut stream, request)?
    }
    read_message(stream)
}

pub(crate) fn write_message(mut stream: impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(&(VERSION, message))?;
    if bytes.len() >= MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message exceeds size limit",
        ));
    }
    bytes.push(b'\n');
    stream.write_all(&bytes)
}

pub(crate) fn read_message<T: DeserializeOwned>(stream: impl Read) -> io::Result<T> {
    let mut line = Vec::new();
    BufReader::new(stream.take((MAX_MESSAGE_BYTES + 1) as u64)).read_until(b'\n', &mut line)?;
    if line.len() > MAX_MESSAGE_BYTES || line.last() != Some(&b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid message length",
        ));
    }
    let (version, message): (u16, T) = serde_json::from_slice(&line)?;
    if version != VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported protocol version",
        ));
    }
    Ok(message)
}
