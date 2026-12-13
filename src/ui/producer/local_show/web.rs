use super::*;
use std::io::Write;
use tiny_http::{Header, Method, Server};
use venom::{
    playback::PlaybackCommand,
    protocol::{CommandRequest, Peer},
};

pub fn relay(show: &LocalShow, id: &str, control: bool, bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mutable = control && !show.locked() && !Policy::load()?.maintenance;
    if bytes == b"status" {
        let Response::Status {
            revision,
            accepted_sequence,
            pending_at,
            playback,
            nodes,
            ..
        } = show.send(&Request::Status)?
        else {
            return Err(io::Error::other("No status"));
        };
        return Ok(serde_json::to_vec(&serde_json::json!({
            "name":show.name,"outputs":show.outputs,"session":show.session.to_string(),"revision":revision,
            "next":accepted_sequence.saturating_add(1),"control":mutable && pending_at.is_none(),"playback":playback,"nodes":nodes,
            "black":LocalShow::blackout()
        }))?);
    }
    if !mutable {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Read only"));
    }
    let (target, revision, sequence, command): (String, u64, u64, PlaybackCommand) =
        serde_json::from_slice(bytes)?;
    if target != show.session.to_string() || revision != show.revision {
        return Err(io::Error::other(tr("Live session changed")));
    }
    let mut audit = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(root()?.join("control.log"))?;
    let result = show.send(&Request::Command(CommandRequest {
        session: show.session,
        revision,
        sequence,
        command,
    }));
    writeln!(
        audit,
        "{} {id} {target} {revision} {sequence} {command:?} {result:?}",
        chrono::Utc::now()
    )?;
    Ok(serde_json::to_vec(&result?)?)
}

/// Browser clients connect only to a loopback proxy on the operator's PC.
/// Pairing secrets stay outside the browser. The session fragment is local.
pub fn open(address: SocketAddr, code: String) -> io::Result<String> {
    let server = Server::http("127.0.0.1:0").map_err(|e| io::Error::other(e.to_string()))?;
    let host = server.server_addr().to_string();
    let token = uuid::Uuid::new_v4().to_string();
    let link = format!("http://{host}/#{token}");
    thread::Builder::new().name("web-control".into()).spawn(move||{
        let deadline=Instant::now()+Duration::from_secs(8*3600);
        while Instant::now()<deadline{
            let Ok(Some(mut request))=server.recv_timeout(Duration::from_secs(5)) else{continue};
            let has=|name:&'static str,value:&str|request.headers().iter().any(|h|h.field.equiv(name)&& h.value.as_str()==value);
            let authorized=has("Authorization",&format!("Bearer {token}")) && has("Host",&host);
            let (status,body,mime)=if request.method()==&Method::Get && request.url()=="/" && has("Host",&host){
                (200,page().into_bytes(),"text/html; charset=utf-8")
            }else if authorized && request.method()==&Method::Post && request.url()=="/control" && request.body_length().is_some_and(|n|n<=512){
                let mut payload=vec![];
                match request.as_reader().read_to_end(&mut payload).and_then(|_|Peer::call(address,&code,&payload)){
                    Ok(data)=>(200,data,"application/json"),
                    Err(_)=>(403,vec![],"text/plain")
                }
            }else{(403,vec![],"text/plain")};
            let mut response=tiny_http::Response::from_data(body).with_status_code(status);
            for (key,value) in [("Content-Type",mime),("Cache-Control","no-store"),("X-Frame-Options","DENY"),("Referrer-Policy","no-referrer"),("Content-Security-Policy","default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'")]{
                response.add_header(Header::from_bytes(key,value).unwrap());
            }
            let _=request.respond(response);
        }
    })?;
    Ok(link)
}
fn page() -> String {
    let mut html = include_str!("control.html").to_string();
    for key in [
        "Live control",
        "Play",
        "Pause",
        "Stop playback",
        "GO",
        "Runner offline",
        "Ready",
        "Waiting",
        "Connection lost · last known status",
        "Blackout",
        "Playing",
        "Paused",
        "Stopped",
        "Ended",
        "WaitingForGo",
        "Command rejected",
        "Frame",
    ] {
        html = html.replace(&format!("[[{key}]]"), tr(key))
    }
    html
}
