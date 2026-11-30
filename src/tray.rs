//! System tray icons (Windows notification area / StatusNotifierItem on Linux): the value,
//! optionally the trend arrow as a second icon and the change over 5 minutes as a third. Must be created and updated on the UI thread.

use std::cell::RefCell;
use std::sync::Arc;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::config::TrayStyle;
use gllu_core::tr;
use crate::trayicon::{self, Rgba};

pub enum TrayAction {
    Show,
    Refresh,
    /// minutes; 0 resumes the alerts
    Snooze(u32),
    Quit,
}

/// Everything that determines the icons' pixels; re-rendered only when it changes.
#[derive(Clone, PartialEq)]
pub struct TrayContent {
    pub text: String,
    pub trend: u8,
    /// change over the last 5 minutes, e.g. "+0.3"; "-" when unknown
    pub delta: String,
    pub color: Rgba,
    pub style: TrayStyle,
}

impl TrayContent {
    fn separate_arrow(&self) -> bool {
        self.style.arrow && self.style.arrow_separate
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Value,
    Arrow,
    Delta,
}

impl Kind {
    fn id(self) -> &'static str {
        match self {
            Kind::Value => "genius-librelinkup",
            Kind::Arrow => "genius-librelinkup-trend",
            Kind::Delta => "genius-librelinkup-delta",
        }
    }

    fn rgba(self, c: &TrayContent, size: u32) -> Vec<u8> {
        match self {
            Kind::Value => trayicon::render(&c.text, c.trend, c.color, &c.style, size),
            Kind::Arrow => trayicon::render_arrow(c.trend, c.color, &c.style, size),
            Kind::Delta => trayicon::render(&c.delta, 0, c.color, &TrayStyle { arrow: false, ..c.style.clone() }, size),
        }
    }
}

struct Slot {
    icon: TrayIcon,
    /// what the icon currently shows (content, pixel size)
    last: Option<(TrayContent, u32)>,
}

struct Tray {
    value: Option<Slot>,
    arrow: Option<Slot>,
    delta: Option<Slot>,
}

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

fn make_icon(kind: Kind, c: &TrayContent, size: u32) -> Option<tray_icon::Icon> {
    tray_icon::Icon::from_rgba(kind.rgba(c, size), size, size).ok()
}

/// Each icon gets its own menu with the same entries; the handler is global.
fn build(kind: Kind, content: &TrayContent, tooltip: &str) -> tray_icon::Result<Slot> {
    let menu = Menu::new();
    let show = MenuItem::with_id("show", tr!("Show Genius LibreLinkUp"), true, None);
    let refresh = MenuItem::with_id("refresh", tr!("Refresh now"), true, None);
    let snooze = Submenu::with_id_and_items(
        "snooze",
        tr!("Snooze alerts"),
        true,
        &[
            &MenuItem::with_id("snooze-30", tr!("30 minutes"), true, None),
            &MenuItem::with_id("snooze-60", tr!("1 hour"), true, None),
            &MenuItem::with_id("snooze-120", tr!("2 hours"), true, None),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("snooze-0", tr!("Resume alerts"), true, None),
        ],
    );
    let quit = MenuItem::with_id("quit", tr!("Quit"), true, None);
    let mut items: Vec<&dyn tray_icon::menu::IsMenuItem> = vec![&show, &refresh];
    if let Ok(s) = &snooze {
        items.push(s);
    }
    let separator = PredefinedMenuItem::separator();
    items.extend([&separator as &dyn tray_icon::menu::IsMenuItem, &quit]);
    let _ = menu.append_items(&items);

    let size = trayicon::tray_size();
    let mut builder = TrayIconBuilder::new()
        .with_id(kind.id())
        .with_tooltip(tooltip)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false);
    if let Some(icon) = make_icon(kind, content, size) {
        builder = builder.with_icon(icon);
    }
    let icon = builder.build()?;
    Ok(Slot { icon, last: Some((content.clone(), size)) })
}

/// Creates the tray icon. Returns false when the platform has no tray (e.g. GNOME without the
/// AppIndicator extension), in which case the window should not hide on close.
pub fn init(on_action: impl Fn(TrayAction) + Send + Sync + 'static) -> bool {
    let content = TrayContent {
        text: "-".into(),
        trend: 0,
        delta: String::new(),
        color: [0x75, 0x75, 0x75, 0xff],
        style: TrayStyle { arrow: false, ..TrayStyle::default() },
    };
    let value = match build(Kind::Value, &content, "Genius LibreLinkUp") {
        Ok(slot) => slot,
        Err(e) => {
            tracing::warn!("system tray unavailable: {e}");
            return false;
        }
    };

    let on_action = Arc::new(on_action);
    let a = on_action.clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| match e.id().as_ref() {
        "show" => a(TrayAction::Show),
        "refresh" => a(TrayAction::Refresh),
        "quit" => a(TrayAction::Quit),
        id => {
            if let Some(minutes) = id.strip_prefix("snooze-").and_then(|m| m.parse().ok()) {
                a(TrayAction::Snooze(minutes))
            }
        }
    }));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| match e {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
        | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => on_action(TrayAction::Show),
        _ => {}
    }));

    TRAY.with(|t| *t.borrow_mut() = Some(Tray { value: Some(value), arrow: None, delta: None }));
    true
}

/// Brings one icon up to date. On Windows a failed update means the icon is not in the
/// notification area at all: registering it fails while Explorer is still starting (autostart
/// at sign-in) and tray-icon only retries when the taskbar is re-created. The icon is then
/// built again, on every update until it succeeds.
fn sync_slot(slot: &mut Option<Slot>, kind: Kind, content: &TrayContent, tooltip: &str, wanted: bool) {
    if !wanted {
        *slot = None;
        return;
    }
    let size = trayicon::tray_size();
    let mut failed = false;
    if let Some(s) = slot.as_mut() {
        // the size changes when the user switches display scaling
        let key = (content.clone(), size);
        if s.last.as_ref() != Some(&key) {
            match s.icon.set_icon(make_icon(kind, content, size)) {
                Ok(()) => s.last = Some(key),
                Err(e) => {
                    tracing::warn!("tray icon update failed: {e}");
                    failed = true;
                }
            }
        }
        if let Err(e) = s.icon.set_tooltip(Some(tooltip)) {
            tracing::warn!("tray tooltip update failed: {e}");
            failed = true;
        }
    }
    if slot.is_none() || (failed && cfg!(windows)) {
        // drop first: the old icon must be unregistered before the new one is added
        *slot = None;
        match build(kind, content, tooltip) {
            Ok(s) => *slot = Some(s),
            Err(e) => tracing::warn!("could not create the tray icon: {e}"),
        }
    }
}

pub fn update(content: TrayContent, tooltip: &str) {
    TRAY.with(|t| {
        let mut t = t.borrow_mut();
        let Some(tray) = t.as_mut() else { return };
        let separate = content.separate_arrow();
        let with_delta = content.style.delta;
        // each icon only compares what it shows, so it is re-rendered only when that changes
        let mut value_content = TrayContent { delta: String::new(), ..content.clone() };
        if separate {
            // the arrow has its own icon, the number gets the full width
            value_content.style.arrow = false;
        }
        let arrow_content = TrayContent { text: String::new(), delta: String::new(), ..content.clone() };
        let delta_content = TrayContent { text: String::new(), trend: 0, ..content };
        if separate && tray.arrow.is_none() {
            // icons are placed in the order they are added: keep the change after the arrow
            tray.delta = None;
        }
        sync_slot(&mut tray.value, Kind::Value, &value_content, tooltip, true);
        sync_slot(&mut tray.arrow, Kind::Arrow, &arrow_content, tooltip, separate);
        sync_slot(&mut tray.delta, Kind::Delta, &delta_content, tooltip, with_delta);
    });
}

/// Drops the icons so the next [`update`] creates them again – with the menus in the language
/// that is selected now.
pub fn rebuild() {
    TRAY.with(|t| {
        if let Some(tray) = t.borrow_mut().as_mut() {
            tray.value = None;
            tray.arrow = None;
            tray.delta = None;
        }
    });
}

pub fn shutdown() {
    TRAY.with(|t| t.borrow_mut().take());
}
