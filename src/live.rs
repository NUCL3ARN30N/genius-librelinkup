//! Live snapshot for the OpenDeck / Stream Deck plugin (`opendeck/`): while the app runs it keeps
//! the current value in a small JSON file that only this user can read, and the plugin draws its
//! keys from it. Nothing is sent over the network and the plugin needs no LibreLinkUp account.
//!
//! The file lives in `$XDG_RUNTIME_DIR/genius-librelinkup/` on Linux (memory only, removed at
//! logout), next to the app logs in `%LOCALAPPDATA%` on Windows, or in `GLLU_HOME`.
//!
//! Kept free of crate-internal imports: the plugin includes this file with `#[path]`.

#![allow(dead_code)]

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const FORMAT: u32 = 1;
/// The app rewrites the snapshot at least this often while it runs (dashboard tick).
pub const REFRESH_SECONDS: i64 = 30;
/// An older snapshot means the app is not running (or hung).
pub const OFFLINE_AFTER_SECONDS: i64 = 120;
/// Readings older than this are shown as "signal lost", as in the app.
pub const STALE_AFTER_SECONDS: i64 = 15 * 60;
/// How much history the snapshot carries for the graph key.
pub const RECENT_SECONDS: i64 = 3 * 3600;

const FILE: &str = "live.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Snapshot {
    pub format: u32,
    /// Unix seconds when the app wrote the file.
    pub written: i64,
    /// "mg/dL" or "mmol/L"
    pub unit: String,
    /// Target range in mg/dL.
    pub target_low: f32,
    pub target_high: f32,
    pub current: Option<Current>,
    /// The last [`RECENT_SECONDS`], oldest first: (unix seconds, mg/dL).
    pub recent: Vec<(i64, f32)>,
    pub colors: Colors,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Current {
    /// Unix seconds of the measurement.
    pub time: i64,
    pub mg_dl: f32,
    /// 0 unknown, 1 falling quickly … 3 stable … 5 rising quickly
    pub trend: u8,
    /// The value as the app shows it: "6,2", "112", "LO", "HI".
    pub text: String,
    /// 0 unknown, 1 very low, 2 low, 3 target, 4 high, 5 very high
    pub level: i32,
}

/// The range colours of the app's appearance settings ("#rrggbb").
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Colors {
    pub very_low: String,
    pub low: String,
    pub target: String,
    pub high: String,
    pub very_high: String,
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            very_low: "#8e0e0e".into(),
            low: "#d32f2f".into(),
            target: "#2e7d32".into(),
            high: "#f9a825".into(),
            very_high: "#ef6c00".into(),
        }
    }
}

impl Colors {
    pub fn for_level(&self, level: i32) -> &str {
        match level {
            1 => &self.very_low,
            2 => &self.low,
            3 => &self.target,
            4 => &self.high,
            5 => &self.very_high,
            _ => "#757575",
        }
    }
}

/// Where the app writes the snapshot and the plugin looks for it.
pub fn path() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("GLLU_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(home).join(FILE));
    }
    #[cfg(unix)]
    if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(run).join("genius-librelinkup").join(FILE));
    }
    directories::ProjectDirs::from("io", "genius-librelinkup", "genius-librelinkup").map(|d| d.data_local_dir().join(FILE))
}

/// Writes the snapshot atomically (temp file + rename), readable by this user only.
pub fn write(snapshot: &Snapshot) -> std::io::Result<()> {
    let path = path().ok_or_else(|| std::io::Error::other("no home directory"))?;
    let dir = path.parent().ok_or_else(|| std::io::Error::other("no parent directory"))?;
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;

    let tmp = path.with_extension("json.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let json = serde_json::to_vec(snapshot).map_err(std::io::Error::other)?;
    std::io::Write::write_all(&mut options.open(&tmp)?, &json)?;
    std::fs::rename(&tmp, &path)
}

/// Removes the snapshot (app exit, sharing switched off), so the plugin shows "offline" at once.
pub fn remove() {
    if let Some(path) = path() {
        let _ = std::fs::remove_file(path.with_extension("json.tmp"));
        let _ = std::fs::remove_file(path);
    }
}

pub fn read() -> Option<Snapshot> {
    let text = std::fs::read(path()?).ok()?;
    serde_json::from_slice::<Snapshot>(&text).ok().filter(|s| s.format == FORMAT)
}

impl Snapshot {
    /// The app has not rewritten the file for a while: it was closed or killed.
    pub fn offline(&self, now: i64) -> bool {
        now - self.written > OFFLINE_AFTER_SECONDS
    }
}

impl Current {
    pub fn stale(&self, now: i64) -> bool {
        now - self.time > STALE_AFTER_SECONDS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_through_json() {
        let s = Snapshot {
            format: FORMAT,
            written: 1_700_000_000,
            unit: "mmol/L".into(),
            target_low: 70.0,
            target_high: 180.0,
            current: Some(Current { time: 1_699_999_940, mg_dl: 112.0, trend: 4, text: "6,2".into(), level: 3 }),
            recent: vec![(1_699_999_000, 100.0), (1_699_999_940, 112.0)],
            colors: Colors::default(),
        };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Snapshot>(&json).unwrap(), s);
        assert!(!s.offline(1_700_000_060) && s.offline(1_700_000_200));
        assert!(!s.current.as_ref().unwrap().stale(1_700_000_000));
        assert_eq!(s.colors.for_level(3), "#2e7d32");
        assert_eq!(s.colors.for_level(0), "#757575");
    }

    #[test]
    fn unknown_fields_and_missing_fields_are_tolerated() {
        let s: Snapshot = serde_json::from_str(r#"{"format":1,"written":5,"future":true}"#).unwrap();
        assert_eq!(s.written, 5);
        assert!(s.current.is_none());
    }
}
