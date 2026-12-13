#![cfg(feature = "desktop")]
use serde_json::json;
use std::{
    fs,
    net::TcpListener,
    process::{Child, Command},
    thread,
    time::Duration,
};
use venom::{local_settings, protocol::Peer};

struct Host(Child, std::path::PathBuf);
impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = fs::remove_dir_all(&self.1);
    }
}

#[test]
fn idle_host_checks_deployment_rights_and_resumes_partial_uploads() {
    let home = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let root = home.join("venom/runtime");
    let addr = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    let secret = "b".repeat(64);
    let token = format!("{id}.{secret}");
    let configure = |allow: bool| {
        let publishers: Vec<_> = allow.then_some(&id).into_iter().collect();
        local_settings::write(
            &root.join("devices.json"),
            &json!({
                "enabled":true,"listen":addr,"address":"","code":"",
                "peers":{(id.clone()):["operator",secret,false]},
                "access":{(id.clone()):true},"publishers":publishers
            }),
        )
        .unwrap();
    };
    configure(false);
    let _host = Host(
        Command::new(env!("CARGO_BIN_EXE_venom-producer"))
            .arg("--host")
            .env("XDG_CONFIG_HOME", &home)
            .env("APPDATA", &home)
            .spawn()
            .unwrap(),
        home.clone(),
    );
    for _ in 0..200 {
        if root.join("host-status.json").is_file() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let call = |task: serde_json::Value, bytes: &[u8]| {
        let mut packet = b"manage:".to_vec();
        serde_json::to_writer(&mut packet, &task).unwrap();
        packet.push(0);
        packet.extend_from_slice(bytes);
        serde_json::from_slice::<Result<String, String>>(
            &Peer::call(addr, &token, &packet).unwrap(),
        )
        .unwrap()
    };
    assert_eq!(call(json!("Inspect"), &[]).unwrap(), "");
    let file = format!("{}.png", "a".repeat(64));
    let offset = json!({"Offset":[file,6]});
    assert!(call(offset.clone(), &[]).is_err());
    configure(true);
    assert!(call(json!({"Offset":["../escape",1]}), &[]).is_err());
    assert_eq!(call(offset.clone(), &[]).unwrap(), "0");
    let append = json!({"Append":[file,0]});
    assert_eq!(call(append.clone(), b"abc").unwrap(), "3");
    assert!(call(append.clone(), b"abc").is_err());
    assert_eq!(call(offset, &[]).unwrap(), "3");
    configure(false);
    assert!(call(json!({"Append":[file,3]}), b"def").is_err());
    assert!(!root.join("current.json").exists());
    assert!(!root.join("cache").join(file).exists());
}
