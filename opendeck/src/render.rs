//! Key images: an SVG per key, rasterised with resvg and the built-in Noto Sans Bold.
//!
//! Keys are drawn on a 144×144 canvas (the @2x key size); OpenDeck scales them to the device.

use std::sync::OnceLock;

use base64::Engine;
use resvg::{tiny_skia, usvg};

use crate::live::{Current, Snapshot};
use crate::{Kind, Lang};

pub const KEY_SIZE: u32 = 144;
const FONT: &str = "Noto Sans";
const GREY: &str = "#616161";
const OFFLINE_BG: &str = "#1e2428";

fn options() -> &'static usvg::Options<'static> {
    static OPTIONS: OnceLock<usvg::Options<'static>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let mut opt = usvg::Options { font_family: FONT.into(), ..Default::default() };
        opt.fontdb_mut().load_font_data(include_bytes!("../../core/assets/fonts/NotoSans-Bold.ttf").to_vec());
        opt
    })
}

/// Width of `text` in em for Noto Sans Bold (close enough to fit text into a key).
fn em_width(text: &str) -> f32 {
    text.chars()
        .map(|c| match c {
            '0'..='9' => 0.572,
            '.' | ',' | ':' | 'i' | 'l' | 'I' | 'j' | '/' => 0.30,
            ' ' => 0.26,
            'm' | 'M' | 'W' | 'w' => 0.92,
            'O' | 'D' | 'H' | 'N' | 'U' => 0.76,
            'A'..='Z' => 0.62,
            _ => 0.58,
        })
        .sum::<f32>()
        .max(0.3)
}

/// Font size for `text` to fit `width` pixels, at most `max`.
fn fit(text: &str, width: f32, max: f32) -> f32 {
    (width / em_width(text)).min(max).floor()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// The background colour as "#rrggbb" (anything else falls back to grey).
fn background(hex: &str) -> String {
    match parse_hex(hex) {
        Some([r, g, b]) => format!("#{r:02x}{g:02x}{b:02x}"),
        None => GREY.into(),
    }
}

/// Black or white, whichever reads better on `bg`.
fn foreground(bg: &str) -> &'static str {
    let [r, g, b] = parse_hex(bg).unwrap_or([0x61, 0x61, 0x61]);
    if 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 > 160.0 { "#000000" } else { "#ffffff" }
}

/// Solid trend arrow (1 = falling quickly … 5 = rising quickly) centred at (cx, cy) in a
/// `size`×`size` box.
fn arrow(trend: u8, cx: f32, cy: f32, size: f32, color: &str) -> String {
    let angle: f32 = match trend {
        1 => 90.0,
        2 => 45.0,
        3 => 0.0,
        4 => -45.0,
        5 => -90.0,
        _ => return String::new(),
    };
    // a rotated shape needs more room
    let h = size / 2.0 * if angle % 90.0 == 0.0 { 1.0 } else { 0.84 };
    let s = h * 0.30;
    let neck = h * 0.08;
    format!(
        r#"<path transform="translate({cx:.1} {cy:.1}) rotate({angle})" fill="{color}" d="M{:.1} {:.1} L{neck:.1} {:.1} L{neck:.1} {:.1} L{h:.1} 0 L{neck:.1} {h:.1} L{neck:.1} {s:.1} L{:.1} {s:.1} Z"/>"#,
        -h, -s, -s, -h, -h
    )
}

fn text(x: f32, y: f32, size: f32, anchor: &str, color: &str, opacity: f32, content: &str) -> String {
    format!(
        r#"<text x="{x:.1}" y="{y:.1}" font-family="{FONT}" font-weight="700" font-size="{size:.0}" text-anchor="{anchor}" fill="{color}" fill-opacity="{opacity}">{}</text>"#,
        escape(content)
    )
}

fn open(bg: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{KEY_SIZE}" height="{KEY_SIZE}" viewBox="0 0 144 144"><rect width="144" height="144" fill="{bg}"/>"#
    )
}

/// "now", "4 min", "2 h", "3 d"
pub fn age(seconds: i64, lang: Lang) -> String {
    let s = seconds.max(0);
    if s < 60 {
        match lang {
            Lang::En => "now".into(),
            Lang::De => "jetzt".into(),
        }
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else if s < 48 * 3600 {
        format!("{} h", s / 3600)
    } else {
        match lang {
            Lang::En => format!("{} d", s / 86400),
            Lang::De => format!("{} T", s / 86400),
        }
    }
}

/// The SVG of a key. `None` (no snapshot) or an old snapshot means the app is not running.
pub fn svg(kind: Kind, snapshot: Option<&Snapshot>, now: i64, lang: Lang) -> String {
    let Some(snap) = snapshot.filter(|s| !s.offline(now)) else { return offline(lang) };
    let Some(cur) = &snap.current else { return no_data(snap, lang) };
    match kind {
        Kind::Value => value_key(snap, cur, now, lang),
        Kind::Graph => graph_key(snap, cur, now, lang),
    }
}

/// Red drop and "offline" on a dark key.
fn offline(_lang: Lang) -> String {
    let mut s = open(OFFLINE_BG);
    s += r##"<path fill="#d32f2f" d="M72 18 C72 18 48 50 48 66 A24 24 0 0 0 96 66 C96 50 72 18 72 18 Z"/>"##;
    s += r##"<path fill="none" stroke="#ffffff" stroke-width="4" stroke-linejoin="round" stroke-linecap="round" d="M58 70 H65 L70 60 L76 80 L80 70 H86"/>"##;
    s += &text(72.0, 124.0, 22.0, "middle", "#b0bec5", 1.0, "offline");
    s + "</svg>"
}

fn no_data(snap: &Snapshot, lang: Lang) -> String {
    let fg = foreground(GREY);
    let mut s = open(GREY);
    s += &text(72.0, 34.0, 17.0, "middle", fg, 0.8, &snap.unit);
    s += &text(72.0, 92.0, 62.0, "middle", fg, 1.0, "–");
    let label = match lang {
        Lang::En => "no data",
        Lang::De => "keine Daten",
    };
    s += &text(72.0, 126.0, fit(label, 128.0, 20.0), "middle", fg, 0.85, label);
    s + "</svg>"
}

/// Range colour, or grey when the reading is too old.
fn colours(snap: &Snapshot, cur: &Current, now: i64) -> (String, &'static str, bool) {
    let stale = cur.stale(now);
    let bg = if stale { GREY.to_string() } else { background(snap.colors.for_level(cur.level)) };
    let fg = foreground(&bg);
    (bg, fg, stale)
}

fn value_key(snap: &Snapshot, cur: &Current, now: i64, lang: Lang) -> String {
    let (bg, fg, stale) = colours(snap, cur, now);
    let mut s = open(&bg);
    s += &text(72.0, 32.0, 17.0, "middle", fg, 0.8, &snap.unit);
    let size = fit(&cur.text, 132.0, 64.0);
    // digits are about 0.71 em tall: centre them on y = 70
    s += &text(72.0, 70.0 + size * 0.357, size, "middle", fg, 1.0, &cur.text);

    let age = age(now - cur.time, lang);
    let age_size = 20.0;
    let age_w = em_width(&age) * age_size;
    let show_arrow = !stale && (1..=5).contains(&cur.trend);
    if show_arrow {
        let (arrow_w, gap) = (28.0, 8.0);
        let left = 72.0 - (arrow_w + gap + age_w) / 2.0;
        s += &arrow(cur.trend, left + arrow_w / 2.0, 119.0, arrow_w, fg);
        s += &text(left + arrow_w + gap, 126.0, age_size, "start", fg, 0.85, &age);
    } else {
        s += &text(72.0, 126.0, age_size, "middle", fg, 0.85, &age);
    }
    s + "</svg>"
}

fn graph_key(snap: &Snapshot, cur: &Current, now: i64, lang: Lang) -> String {
    let (bg, fg, stale) = colours(snap, cur, now);
    let mut s = open(&bg);

    // value top left, arrow (or the age once the reading is old) top right
    let size = fit(&cur.text, 84.0, 46.0);
    s += &text(10.0, 18.0 + size * 0.714, size, "start", fg, 1.0, &cur.text);
    if !stale && (1..=5).contains(&cur.trend) {
        s += &arrow(cur.trend, 120.0, 34.0, 30.0, fg);
    } else {
        let age = age(now - cur.time, lang);
        s += &text(134.0, 40.0, fit(&age, 48.0, 18.0), "end", fg, 0.85, &age);
    }

    // last three hours with the target band
    let (left, right, top, bottom) = (8.0f32, 136.0f32, 64.0f32, 134.0f32);
    let from = now - crate::live::RECENT_SECONDS;
    let mut points: Vec<(i64, f32)> = snap.recent.iter().copied().filter(|(t, _)| *t >= from && *t <= now).collect();
    if points.last().is_none_or(|(t, _)| *t < cur.time) && cur.time >= from {
        points.push((cur.time, cur.mg_dl));
    }
    let values = points.iter().map(|(_, v)| *v);
    let lo = values.clone().fold(snap.target_low, f32::min).max(40.0) - 10.0;
    let hi = values.fold(snap.target_high, f32::max).min(500.0) + 10.0;
    let x = |t: i64| left + (t - from) as f32 / crate::live::RECENT_SECONDS as f32 * (right - left);
    let y = |v: f32| bottom - (v.clamp(lo, hi) - lo) / (hi - lo) * (bottom - top);

    s += &format!(
        r#"<rect x="{left}" y="{:.1}" width="{:.1}" height="{:.1}" rx="3" fill="{fg}" fill-opacity="0.18"/>"#,
        y(snap.target_high),
        right - left,
        (y(snap.target_low) - y(snap.target_high)).max(1.0)
    );
    let mut d = String::new();
    let mut previous: Option<i64> = None;
    for (t, v) in &points {
        // a gap of more than 15 minutes breaks the line
        let cmd = if previous.is_some_and(|p| t - p <= 15 * 60) { 'L' } else { 'M' };
        d += &format!("{cmd}{:.1} {:.1} ", x(*t), y(*v));
        previous = Some(*t);
    }
    if !d.is_empty() {
        s += &format!(
            r#"<path d="{}" fill="none" stroke="{fg}" stroke-width="3.5" stroke-linejoin="round" stroke-linecap="round"/>"#,
            d.trim_end()
        );
    }
    if let Some((t, v)) = points.last() {
        s += &format!(r#"<circle cx="{:.1}" cy="{:.1}" r="5.5" fill="{fg}"/>"#, x(*t), y(*v));
    }
    s + "</svg>"
}

/// Rasterises an SVG to RGBA pixels at `size`×`size`.
pub fn rasterize(svg: &str, size: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_str(svg, options()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / tree.size().width().max(tree.size().height());
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(pixmap)
}

pub fn png(svg: &str, size: u32) -> Option<Vec<u8>> {
    rasterize(svg, size)?.encode_png().ok()
}

/// `data:image/png;base64,…` for the `setImage` event.
pub fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

/// A plausible snapshot for the preview images of the action list.
pub fn sample(now: i64) -> Snapshot {
    let values = [
        118.0, 124.0, 133.0, 141.0, 150.0, 156.0, 158.0, 155.0, 147.0, 138.0, 128.0, 119.0, 110.0, 104.0, 99.0, 96.0, 95.0, 97.0, 101.0,
        104.0, 106.0, 108.0, 109.0, 110.0, 112.0,
    ];
    let step = crate::live::RECENT_SECONDS / (values.len() as i64 - 1);
    let recent: Vec<(i64, f32)> =
        values.iter().enumerate().map(|(i, v)| (now - crate::live::RECENT_SECONDS + i as i64 * step, *v)).collect();
    Snapshot {
        format: crate::live::FORMAT,
        written: now,
        unit: "mmol/L".into(),
        target_low: 70.0,
        target_high: 180.0,
        current: Some(Current { time: now - 120, mg_dl: 112.0, trend: 4, text: "6.2".into(), level: 3 }),
        recent,
        colors: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(pixmap: &tiny_skia::Pixmap, bg: [u8; 3]) -> usize {
        pixmap
            .pixels()
            .iter()
            .filter(|p| {
                let c = p.demultiply();
                (c.red() as i32 - bg[0] as i32).abs() + (c.green() as i32 - bg[1] as i32).abs() + (c.blue() as i32 - bg[2] as i32).abs() > 60
            })
            .count()
    }

    #[test]
    fn every_state_renders_with_text() {
        let now = 1_800_000_000;
        let fresh = sample(now);
        let mut stale = sample(now);
        stale.current.as_mut().unwrap().time = now - 3600;
        let mut empty = sample(now);
        empty.current = None;
        let mut old = sample(now);
        old.written = now - 600;
        for kind in [Kind::Value, Kind::Graph] {
            for (snap, bg) in [
                (Some(&fresh), [0x2e, 0x7d, 0x32]),
                (Some(&stale), [0x61, 0x61, 0x61]),
                (Some(&empty), [0x61, 0x61, 0x61]),
                (Some(&old), [0x1e, 0x24, 0x28]),
                (None, [0x1e, 0x24, 0x28]),
            ] {
                let svg = svg(kind, snap, now, Lang::En);
                let pixmap = rasterize(&svg, KEY_SIZE).unwrap_or_else(|| panic!("svg does not parse: {svg}"));
                let corner = pixmap.pixel(0, 0).unwrap().demultiply();
                assert_eq!([corner.red(), corner.green(), corner.blue()], bg, "{kind:?} {svg}");
                assert!(ink(&pixmap, bg) > 800, "{kind:?} has hardly any content: {svg}");
            }
        }
    }

    #[test]
    fn text_is_drawn_with_the_built_in_font() {
        // the value alone, without arrow or graph: only text can produce ink
        let svg = format!("{}{}</svg>", open("#000000"), text(72.0, 92.0, 60.0, "middle", "#ffffff", 1.0, "6.2"));
        assert!(ink(&rasterize(&svg, KEY_SIZE).unwrap(), [0, 0, 0]) > 500);
    }

    #[test]
    fn values_fit_the_key() {
        for v in ["6.2", "10.4", "112", "LO", "HI", "–"] {
            let size = fit(v, 132.0, 64.0);
            assert!(size * em_width(v) <= 132.0 && size >= 30.0, "{v}: {size}");
        }
    }

    #[test]
    fn ages() {
        assert_eq!(age(10, Lang::En), "now");
        assert_eq!(age(10, Lang::De), "jetzt");
        assert_eq!(age(301, Lang::En), "5 min");
        assert_eq!(age(7300, Lang::En), "2 h");
        assert_eq!(age(3 * 86400, Lang::De), "3 T");
    }

    #[test]
    fn colours_follow_the_level() {
        assert_eq!(foreground("#f9a825"), "#000000");
        assert_eq!(foreground("#2e7d32"), "#ffffff");
        assert_eq!(background("nonsense"), GREY);
        let png = png(&svg(Kind::Value, Some(&sample(100)), 100, Lang::En), 72).unwrap();
        assert!(png.starts_with(b"\x89PNG") && data_url(&png).starts_with("data:image/png;base64,iVBOR"));
    }
}
