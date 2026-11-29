//! The plugin process. OpenDeck (or the Stream Deck app) starts it with
//! `-port <p> -pluginUUID <uuid> -registerEvent <event> -info <json>`; it connects to the
//! WebSocket on that port, registers, and keeps the image of every visible key up to date from
//! the desktop app's snapshot file. Pressing a key brings the app to the front (or starts it).

// no console window when OpenDeck starts the plugin
#![windows_subsystem = "windows"]

use std::collections::HashMap;
use std::io::Write;
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use gllu_opendeck::{Kind, Lang, live, render};

/// The desktop app's single-instance port: sending "show" brings its window to the front.
const APP_PORT: u16 = 47613;
/// How often the snapshot file is checked.
const CHECK_EVERY: Duration = Duration::from_secs(2);

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// One line in `plugin.log` next to `manifest.json` (where OpenDeck users look for it).
fn log(msg: impl AsRef<str>) {
    if let Ok(mut file) = LOG.lock()
        && let Some(f) = file.as_mut()
    {
        let _ = writeln!(f, "{} {}", now(), msg.as_ref());
    }
}

fn init_log() {
    // bin/gllu-opendeck → the plugin folder (only when installed there, not from target/)
    let dir = std::env::current_exe().ok().and_then(|exe| exe.parent()?.parent().map(|p| p.to_path_buf()));
    if let Some(file) = dir.filter(|d| d.join("manifest.json").is_file()).and_then(|d| std::fs::File::create(d.join("plugin.log")).ok())
        && let Ok(mut log) = LOG.lock()
    {
        *log = Some(file);
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

struct Args {
    port: u16,
    uuid: String,
    register: String,
    info: Value,
}

fn parse_args() -> Option<Args> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |name: &str| args.iter().position(|a| a.eq_ignore_ascii_case(name)).and_then(|i| args.get(i + 1)).cloned();
    Some(Args {
        port: get("-port")?.parse().ok()?,
        uuid: get("-pluginUUID")?,
        register: get("-registerEvent")?,
        info: get("-info").and_then(|i| serde_json::from_str(&i).ok()).unwrap_or(Value::Null),
    })
}

struct Plugin {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
    lang: Lang,
    /// visible keys: context → kind
    keys: HashMap<String, Kind>,
    /// the SVG last sent per key, so unchanged keys are not redrawn
    shown: HashMap<String, String>,
}

impl Plugin {
    fn send(&mut self, msg: Value) -> tungstenite::Result<()> {
        self.ws.send(Message::text(msg.to_string()))
    }

    fn refresh(&mut self) -> tungstenite::Result<()> {
        if self.keys.is_empty() {
            return Ok(());
        }
        let snapshot = live::read();
        let now = now();
        let keys: Vec<(String, Kind)> = self.keys.iter().map(|(c, k)| (c.clone(), *k)).collect();
        for (context, kind) in keys {
            let svg = render::svg(kind, snapshot.as_ref(), now, self.lang);
            if self.shown.get(&context) == Some(&svg) {
                continue;
            }
            let Some(png) = render::png(&svg, render::KEY_SIZE) else {
                log(format!("could not render: {svg}"));
                continue;
            };
            self.send(json!({
                "event": "setImage",
                "context": context,
                "payload": { "image": render::data_url(&png), "target": 0 },
            }))?;
            self.shown.insert(context, svg);
        }
        Ok(())
    }

    fn handle(&mut self, text: &str) -> tungstenite::Result<()> {
        let Ok(msg) = serde_json::from_str::<Value>(text) else { return Ok(()) };
        let context = msg["context"].as_str().unwrap_or_default().to_string();
        match msg["event"].as_str().unwrap_or_default() {
            "willAppear" => {
                let kind = Kind::from_action(msg["action"].as_str().unwrap_or_default());
                self.keys.insert(context.clone(), kind);
                self.shown.remove(&context);
                self.refresh()?;
            }
            "willDisappear" => {
                self.keys.remove(&context);
                self.shown.remove(&context);
            }
            "keyUp" => {
                if !show_app() {
                    log("could not reach or start Genius LibreLinkUp");
                    self.send(json!({ "event": "showAlert", "context": context }))?;
                }
            }
            "systemDidWakeUp" => {
                self.shown.clear();
                self.refresh()?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// Brings the running app to the front, or starts it.
fn show_app() -> bool {
    if let Ok(mut s) = TcpStream::connect_timeout(&([127, 0, 0, 1], APP_PORT).into(), Duration::from_secs(1)) {
        return s.write_all(b"show").is_ok();
    }
    start_app()
}

#[cfg(windows)]
fn start_app() -> bool {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    // the default folder of the per-user installer
    let Some(exe) = std::env::var_os("LOCALAPPDATA")
        .map(|d| std::path::PathBuf::from(d).join("Programs").join("Genius LibreLinkUp").join("genius-librelinkup.exe"))
        .filter(|p| p.exists())
    else {
        return false;
    };
    std::process::Command::new(exe).creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP).spawn().is_ok()
}

#[cfg(unix)]
fn start_app() -> bool {
    use std::os::unix::process::CommandExt;
    // inside the OpenDeck Flatpak the app lives on the host
    let mut cmd = if std::path::Path::new("/.flatpak-info").exists() {
        let mut c = std::process::Command::new("flatpak-spawn");
        c.args(["--host", "genius-librelinkup"]);
        c
    } else {
        std::process::Command::new("genius-librelinkup")
    };
    cmd.process_group(0).spawn().is_ok()
}

fn run(args: Args) -> tungstenite::Result<()> {
    let (ws, _) = tungstenite::connect(format!("ws://localhost:{}", args.port))?;
    let lang = Lang::from_code(args.info["application"]["language"].as_str().unwrap_or("en"));
    let mut plugin = Plugin { ws, lang, keys: HashMap::new(), shown: HashMap::new() };
    // a short read timeout lets the loop look at the snapshot between events
    if let MaybeTlsStream::Plain(stream) = plugin.ws.get_mut() {
        stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    }
    plugin.send(json!({ "event": args.register, "uuid": args.uuid }))?;
    log(format!("registered; snapshot file: {}", live::path().map(|p| p.display().to_string()).unwrap_or("–".into())));

    let mut checked = Instant::now();
    loop {
        match plugin.ws.read() {
            Ok(Message::Text(text)) => plugin.handle(&text)?,
            Ok(Message::Close(_)) => return Ok(()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(e),
        }
        if checked.elapsed() >= CHECK_EVERY {
            checked = Instant::now();
            plugin.refresh()?;
        }
    }
}

/// The Windows setup renames a running plugin exe to `*.old` before it installs the new one.
fn remove_old_binaries() {
    let Some(bin) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) else { return };
    for entry in std::fs::read_dir(bin).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().ends_with(".old") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn main() {
    init_log();
    remove_old_binaries();
    let Some(args) = parse_args() else {
        log("started without -port/-pluginUUID/-registerEvent: this program is run by OpenDeck or the Stream Deck app");
        eprintln!("gllu-opendeck is started by OpenDeck or the Stream Deck app (see README)");
        std::process::exit(2);
    };
    match run(args) {
        Ok(()) => log("connection closed"),
        Err(e) => {
            log(format!("stopped: {e}"));
            std::process::exit(1);
        }
    }
}
