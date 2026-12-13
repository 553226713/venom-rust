use super::*;
use std::net::UdpSocket;
const PORT: u16 = 37321;
const QUERY: &[u8] = b"VENOM-DISCOVER-1";
const PREFIX: &str = "VENOM-HOST-1 ";
#[derive(Default)]
pub(super) struct Beacon(Option<UdpSocket>);
impl Beacon {
    pub(super) fn poll(&mut self, on: bool, addr: SocketAddr) -> io::Result<()> {
        if !on || !addr.is_ipv4() || addr.ip().is_loopback() {
            self.0 = None;
            return if on {
                Err(io::Error::other(tr(
                    "Choose a LAN IPv4 address for discovery",
                )))
            } else {
                Ok(())
            };
        }
        if self.0.is_none() {
            let socket = UdpSocket::bind(("0.0.0.0", PORT))?;
            socket.set_nonblocking(true)?;
            self.0 = Some(socket);
        }
        if let Some(socket) = &self.0 {
            let mut buf = [0; 64];
            if let Ok((n, source)) = socket.recv_from(&mut buf)
                && &buf[..n] == QUERY
            {
                let _ = socket.send_to(format!("{PREFIX}{}", addr.port()).as_bytes(), source);
            }
        }
        Ok(())
    }
}
pub(super) fn search() -> io::Result<Vec<SocketAddr>> {
    query(SocketAddr::from(([255, 255, 255, 255], PORT)))
}
fn query(destination: SocketAddr) -> io::Result<Vec<SocketAddr>> {
    let socket = UdpSocket::bind(("0.0.0.0", 0))?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(Duration::from_millis(150)))?;
    socket.send_to(QUERY, destination)?;
    let mut found = vec![];
    let start = Instant::now();
    let mut buf = [0; 64];
    while start.elapsed() < Duration::from_secs(1) {
        if let Ok((n, source)) = socket.recv_from(&mut buf)
            && let Ok(s) = std::str::from_utf8(&buf[..n])
            && let Some(port) = s
                .strip_prefix(PREFIX)
                .and_then(|v| v.parse::<u16>().ok())
                .filter(|v| *v != 0)
        {
            let addr = SocketAddr::new(source.ip(), port);
            if !found.contains(&addr) {
                found.push(addr)
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
#[test]
fn discovery_uses_sender_address_and_only_returns_the_service_port() {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let destination = socket.local_addr().unwrap();
    let mut beacon = Beacon(Some(socket));
    let client = thread::spawn(move || query(destination).unwrap());
    while !client.is_finished() {
        beacon.poll(true, "0.0.0.0:7321".parse().unwrap()).unwrap();
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        client.join().unwrap(),
        ["127.0.0.1:7321".parse::<SocketAddr>().unwrap()]
    );
    beacon.poll(false, "0.0.0.0:7321".parse().unwrap()).unwrap();
    assert!(beacon.0.is_none());
}
