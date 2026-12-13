//! Paired connections use fresh Noise handshakes. Application messages are
//! sent only after mutual proof of possession of the random pairing secret.
use super::{Request, Response};
use sha2::{Digest, Sha256};
use snow::{Builder, TransportState};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

const MAX: usize = 4 * 1024 * 1024;
const PIECE: usize = 60 * 1024;
const TIMEOUT: Duration = Duration::from_secs(3);
pub struct Peer {
    socket: TcpStream,
    cipher: TransportState,
}
impl Peer {
    fn handshake(mut socket: TcpStream, secret: &str, client: bool) -> io::Result<Self> {
        socket.set_nodelay(true)?;
        socket.set_read_timeout(Some(TIMEOUT))?;
        socket.set_write_timeout(Some(TIMEOUT))?;
        if secret.len() != 64 || !secret.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(io::Error::other("Invalid pairing secret"));
        }
        let key = Sha256::digest(secret.as_bytes());
        let builder = Builder::new(
            "Noise_NNpsk0_25519_ChaChaPoly_SHA256"
                .parse()
                .map_err(io::Error::other)?,
        )
        .psk(0, &key);
        let mut handshake = if client {
            builder.build_initiator()
        } else {
            builder.build_responder()
        }
        .map_err(io::Error::other)?;
        let mut buffer = [0; 48];
        for send in [client, !client] {
            if send {
                let n = handshake
                    .write_message(&[], &mut buffer)
                    .map_err(io::Error::other)?;
                socket.write_all(&buffer[..n])?;
            } else {
                socket.read_exact(&mut buffer)?;
                handshake
                    .read_message(&buffer, &mut [])
                    .map_err(io::Error::other)?;
            }
        }
        Ok(Self {
            socket,
            cipher: handshake.into_transport_mode().map_err(io::Error::other)?,
        })
    }
    fn send(&mut self, data: &[u8]) -> io::Result<()> {
        if data.len() > MAX {
            return Err(io::Error::other("Message too large"));
        }
        let mut output = vec![0; PIECE + 16];
        for part in
            std::iter::once(&(data.len() as u32).to_be_bytes()[..]).chain(data.chunks(PIECE))
        {
            let n = self
                .cipher
                .write_message(part, &mut output)
                .map_err(io::Error::other)?;
            self.socket.write_all(&output[..n])?;
        }
        Ok(())
    }
    fn receive(&mut self) -> io::Result<Vec<u8>> {
        let mut input = vec![0; PIECE + 16];
        let mut read = |out: &mut [u8]| -> io::Result<()> {
            let buf = &mut input[..out.len() + 16];
            self.socket.read_exact(buf)?;
            self.cipher
                .read_message(buf, out)
                .map_err(io::Error::other)?;
            Ok(())
        };
        let mut size = [0; 4];
        read(&mut size)?;
        let size = u32::from_be_bytes(size) as usize;
        if size > MAX {
            return Err(io::Error::other("Message too large"));
        }
        let mut data = vec![0; size];
        for part in data.chunks_mut(PIECE) {
            read(part)?
        }
        Ok(data)
    }
    pub fn serve(
        mut stream: TcpStream,
        lookup: impl FnOnce(&str) -> io::Result<String>,
        handle: impl FnOnce(&str, &[u8]) -> io::Result<Vec<u8>>,
    ) -> io::Result<()> {
        stream.set_read_timeout(Some(TIMEOUT))?;
        let mut id = [0; 16];
        stream.read_exact(&mut id)?;
        let id = uuid::Uuid::from_bytes(id).to_string();
        let mut peer = Self::handshake(stream, &lookup(&id)?, false)?;
        let request = peer.receive()?;
        peer.send(&handle(&id, &request)?)
    }
    pub fn call(address: SocketAddr, token: &str, data: &[u8]) -> io::Result<Vec<u8>> {
        let (id, secret) = token
            .split_once('.')
            .ok_or_else(|| io::Error::other("Invalid pairing code"))?;
        let mut socket = TcpStream::connect_timeout(&address, TIMEOUT)?;
        socket.write_all(
            uuid::Uuid::parse_str(id)
                .map_err(io::Error::other)?
                .as_bytes(),
        )?;
        let mut peer = Self::handshake(socket, secret, true)?;
        if data.starts_with(b"manage:") {
            peer.socket
                .set_read_timeout(Some(Duration::from_secs(150)))?;
        }
        peer.send(data)?;
        peer.receive()
    }
    pub fn exchange(
        address: SocketAddr,
        token: &str,
        request: &Request,
    ) -> io::Result<(bool, bool, Vec<String>, Response)> {
        Ok(serde_json::from_slice(&Self::call(
            address,
            token,
            &serde_json::to_vec(request)?,
        )?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_channel_authenticates_before_dispatch_and_chunks_data() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let key = "a".repeat(64);
        let token = format!("{}.", uuid::Uuid::new_v4());
        let worker = std::thread::spawn(move || {
            for allowed in [false, true] {
                let result = Peer::serve(
                    listener.accept().unwrap().0,
                    |_| Ok(key.clone()),
                    |_, data| {
                        assert!(allowed);
                        Ok(data.to_vec())
                    },
                );
                assert_eq!(result.is_ok(), allowed);
            }
        });
        assert!(Peer::call(address, &format!("{token}{}", "b".repeat(64)), b"x").is_err());
        let payload = vec![71; PIECE * 2 + 13];
        assert_eq!(
            Peer::call(address, &format!("{token}{}", "a".repeat(64)), &payload).unwrap(),
            payload
        );
        worker.join().unwrap();
    }
}
