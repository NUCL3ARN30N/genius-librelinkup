//! Runs the real plugin binary against a minimal stand-in for OpenDeck's WebSocket server.

use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tungstenite::Message;

fn next_event(ws: &mut tungstenite::WebSocket<std::net::TcpStream>) -> Value {
    loop {
        match ws.read().expect("plugin message") {
            Message::Text(t) => return serde_json::from_str(&t).expect("json"),
            Message::Close(_) => panic!("plugin closed the connection"),
            _ => {}
        }
    }
}

#[test]
fn registers_and_draws_keys_from_the_snapshot() {
    let home = std::env::temp_dir().join(format!("gllu-opendeck-test-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    let snapshot = json!({
        "format": 1, "written": now, "unit": "mmol/L", "target_low": 70.0, "target_high": 180.0,
        "current": { "time": now - 60, "mg_dl": 112.0, "trend": 4, "text": "6,2", "level": 3 },
        "recent": [[now - 600, 104.0], [now - 60, 112.0]],
    });
    std::fs::write(home.join("live.json"), snapshot.to_string()).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_gllu-opendeck"))
        .args(["-port", &port.to_string(), "-pluginUUID", "test-uuid", "-registerEvent", "registerPlugin"])
        .args(["-info", r#"{"application":{"language":"de"}}"#])
        .env("GLLU_HOME", &home)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let (stream, _) = listener.accept().unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut ws = tungstenite::accept(stream).unwrap();

    let register = next_event(&mut ws);
    assert_eq!(register["event"], "registerPlugin");
    assert_eq!(register["uuid"], "test-uuid");

    for (context, action) in [("key-1", "value"), ("key-2", "graph")] {
        let event = json!({
            "event": "willAppear",
            "action": format!("io.github.nucl3arn30n.genius-librelinkup.{action}"),
            "context": context,
            "device": "dev",
            "payload": { "settings": {}, "coordinates": { "column": 0, "row": 0 } },
        });
        ws.send(Message::text(event.to_string())).unwrap();
        let image = next_event(&mut ws);
        assert_eq!(image["event"], "setImage");
        assert_eq!(image["context"], context);
        assert!(image["payload"]["image"].as_str().unwrap().starts_with("data:image/png;base64,iVBOR"));
    }

    // the app quits: both keys switch to "offline" within a few seconds
    std::fs::remove_file(home.join("live.json")).unwrap();
    let mut updated = Vec::new();
    while updated.len() < 2 {
        let e = next_event(&mut ws);
        assert_eq!(e["event"], "setImage");
        updated.push(e["context"].as_str().unwrap().to_string());
    }
    updated.sort();
    assert_eq!(updated, ["key-1", "key-2"]);

    ws.close(None).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        let _ = ws.read();
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "plugin did not exit after the connection closed");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status}");
    let _ = std::fs::remove_dir_all(&home);
}
