//! OpenDeck / Stream Deck plugin of Genius LibreLinkUp. The desktop app keeps the current value
//! in a local snapshot file ([`live`]); the plugin draws its keys from it ([`render`]).

/// The snapshot format, shared with the desktop app.
#[path = "../../src/live.rs"]
pub mod live;

pub mod render;

/// Plugin and action identifiers, as in `manifest.json`.
pub const PLUGIN_UUID: &str = "io.github.nucl3arn30n.genius-librelinkup";

/// The kinds of keys the plugin offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// value, unit, trend arrow and age
    Value,
    /// value and arrow above the last three hours
    Graph,
}

impl Kind {
    /// From an action UUID such as `io.github.nucl3arn30n.genius-librelinkup.graph`.
    pub fn from_action(action: &str) -> Kind {
        if action.ends_with(".graph") { Kind::Graph } else { Kind::Value }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub fn from_code(code: &str) -> Lang {
        if code.trim().to_ascii_lowercase().starts_with("de") { Lang::De } else { Lang::En }
    }
}
