//! Builds the plugin folder `<uuid>.sdPlugin/` and the installable `.streamDeckPlugin` file
//! (a ZIP with that folder at its root, which OpenDeck's *Install from file* accepts).
//!
//! ```text
//! gllu-opendeck-package [--out DIR] [--windows EXE] [--linux BIN] [--file NAME]
//! gllu-opendeck-package --preview DIR     # every key state as PNG
//! ```
//!
//! Without `--windows`/`--linux` the release build of this platform
//! (`target/release/gllu-opendeck[.exe]`) is packed. Both together give one file for both systems.

#[allow(dead_code)]
#[path = "../../../src/icon.rs"]
mod icon;

use std::io::Write;
use std::path::{Path, PathBuf};

use gllu_opendeck::{Kind, Lang, PLUGIN_UUID, render};
use resvg::tiny_skia;
use serde_json::Value;

const MANIFEST: &str = include_str!("../../manifest.json");
const LICENSE: &str = include_str!("../../../LICENSE");
const FONT_LICENSE: &str = include_str!("../../../core/assets/fonts/OFL.txt");
const README: &str = "Genius LibreLinkUp – OpenDeck / Stream Deck plugin\n\
\n\
Shows the current glucose value of the Genius LibreLinkUp desktop app on a key. The app must be\n\
running on the same computer with Settings → System → \"OpenDeck / Stream Deck plugin\" switched on.\n\
Pressing a key opens the app.\n\
\n\
Unofficial, not affiliated with Abbott. Never make treatment decisions based on this plugin.\n\
\n\
https://github.com/NUCL3ARN30N/genius-librelinkup\n\
\n\
The plugin is licensed under the GPL-3.0 (LICENSE). It contains the Noto Sans font, licensed under\n\
the SIL Open Font License (fonts-OFL.txt).\n";

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let out = get("--out").unwrap_or_else(|| PathBuf::from("target/opendeck"));
    let file = get("--file").unwrap_or_else(|| PathBuf::from("genius-librelinkup.streamDeckPlugin"));
    if let Some(dir) = get("--preview") {
        return preview(&dir);
    }
    let (mut windows, mut linux) = (get("--windows"), get("--linux"));
    if windows.is_none() && linux.is_none() {
        let own = PathBuf::from("target/release").join(format!("gllu-opendeck{}", std::env::consts::EXE_SUFFIX));
        if cfg!(windows) { windows = Some(own) } else { linux = Some(own) }
    }
    for bin in windows.iter().chain(linux.iter()) {
        if !bin.is_file() {
            return Err(std::io::Error::other(format!("{} not found – build it first (cargo build --release -p gllu-opendeck)", bin.display())));
        }
    }

    let folder_name = format!("{PLUGIN_UUID}.sdPlugin");
    let folder = out.join(&folder_name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    std::fs::create_dir_all(folder.join("bin"))?;
    std::fs::create_dir_all(folder.join("imgs"))?;

    std::fs::write(folder.join("manifest.json"), manifest(windows.is_some(), linux.is_some()))?;
    std::fs::write(folder.join("LICENSE"), LICENSE)?;
    std::fs::write(folder.join("fonts-OFL.txt"), FONT_LICENSE)?;
    std::fs::write(folder.join("README.txt"), README)?;
    if let Some(exe) = &windows {
        std::fs::copy(exe, folder.join("bin/gllu-opendeck.exe"))?;
    }
    if let Some(bin) = &linux {
        std::fs::copy(bin, folder.join("bin/gllu-opendeck"))?;
    }
    write_images(&folder.join("imgs"))?;

    let zip_path = out.join(&file);
    zip_folder(&folder, &folder_name, &zip_path)?;
    println!("{}\n{}", folder.display(), zip_path.display());
    Ok(())
}

/// The manifest with this version and only the code paths of the included binaries.
fn manifest(windows: bool, linux: bool) -> String {
    let mut m: Value = serde_json::from_str(MANIFEST).expect("manifest.json is valid JSON");
    // Stream Deck expects four parts
    m["Version"] = format!("{}.0", env!("CARGO_PKG_VERSION")).into();
    let obj = m.as_object_mut().expect("manifest is an object");
    if !windows {
        obj.remove("CodePathWin");
        obj.insert("CodePath".into(), "bin/gllu-opendeck".into());
    }
    if !linux {
        obj.remove("CodePathLin");
    }
    if let Some(Value::Array(os)) = obj.get_mut("OS") {
        os.retain(|o| match o["Platform"].as_str() {
            Some("windows") => windows,
            Some("linux") => linux,
            _ => true,
        });
    }
    serde_json::to_string_pretty(&m).expect("manifest serialises") + "\n"
}

/// Icons in the sizes the SDK asks for (`name.png` and `name@2x.png`).
fn write_images(dir: &Path) -> std::io::Result<()> {
    let save = |name: &str, png: Vec<u8>| std::fs::write(dir.join(name), png);
    let fail = || std::io::Error::other("rendering an icon failed");

    // plugin icon: the app icon (compressed: icon::encode_png stores the pixels uncompressed)
    for (name, size) in [("plugin.png", 256), ("plugin@2x.png", 512)] {
        let img = icon::app_icon(size);
        let premultiplied: Vec<u8> = img
            .rgba
            .chunks(4)
            .flat_map(|p| {
                let a = p[3] as u32;
                [(p[0] as u32 * a / 255) as u8, (p[1] as u32 * a / 255) as u8, (p[2] as u32 * a / 255) as u8, p[3]]
            })
            .collect();
        let pixmap = tiny_skia::Pixmap::from_vec(premultiplied, tiny_skia::IntSize::from_wh(size, size).ok_or_else(fail)?).ok_or_else(fail)?;
        save(name, pixmap.encode_png().map_err(std::io::Error::other)?)?;
    }

    // monochrome white glyphs for the category and the action list
    let drop = r##"<path fill="none" stroke="#ffffff" stroke-width="2.6" stroke-linejoin="round" d="M14 2.5 C14 2.5 5.5 13 5.5 18.5 A8.5 8.5 0 0 0 22.5 18.5 C22.5 13 14 2.5 14 2.5 Z"/>"##;
    let category = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 28 28">{drop}</svg>"#);
    let value = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path fill="none" stroke="#ffffff" stroke-width="2" stroke-linejoin="round" d="M8 1.5 C8 1.5 2.5 8.5 2.5 12.5 A5.5 5.5 0 0 0 13.5 12.5 C13.5 8.5 8 1.5 8 1.5 Z"/><path fill="#ffffff" d="M13 7 L19 1 L19 6 Z M14.5 3.5 L16.5 5.5 L12.5 9.5 L10.5 7.5 Z"/></svg>"##;
    let graph = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><rect x="1" y="7" width="18" height="6" rx="1" fill="#ffffff" fill-opacity="0.35"/><path fill="none" stroke="#ffffff" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" d="M1.5 14 L5 8 L8.5 11 L12 4 L15 9 L18.5 7"/></svg>"##;
    for (name, svg, size) in [("category", category.as_str(), 28), ("action-value", value, 20), ("action-graph", graph, 20)] {
        save(&format!("{name}.png"), render::png(svg, size).ok_or_else(fail)?)?;
        save(&format!("{name}@2x.png"), render::png(svg, size * 2).ok_or_else(fail)?)?;
    }

    // default key images: what a key looks like with a reading
    let now = 1_800_000_000;
    let sample = render::sample(now);
    for (name, kind) in [("key-value", Kind::Value), ("key-graph", Kind::Graph)] {
        let svg = render::svg(kind, Some(&sample), now, Lang::En);
        save(&format!("{name}.png"), render::png(&svg, 72).ok_or_else(fail)?)?;
        save(&format!("{name}@2x.png"), render::png(&svg, 144).ok_or_else(fail)?)?;
    }
    Ok(())
}

/// `--preview DIR`: every state of both keys, for checking the design.
fn preview(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let now = 1_800_000_000;
    let fresh = render::sample(now);
    let variant = |f: &dyn Fn(&mut gllu_opendeck::live::Snapshot)| {
        let mut s = render::sample(now);
        f(&mut s);
        s
    };
    let states = [
        ("target", fresh.clone()),
        ("high", variant(&|s| {
            let c = s.current.as_mut().unwrap();
            (c.mg_dl, c.text, c.level, c.trend) = (214.0, "11.9".into(), 4, 5);
            s.recent.iter_mut().for_each(|p| p.1 += 100.0);
        })),
        ("low", variant(&|s| {
            let c = s.current.as_mut().unwrap();
            (c.mg_dl, c.text, c.level, c.trend) = (62.0, "3.4".into(), 2, 1);
            s.recent.iter_mut().for_each(|p| p.1 -= 50.0);
        })),
        ("mgdl", variant(&|s| {
            s.unit = "mg/dL".into();
            s.current.as_mut().unwrap().text = "112".into();
        })),
        ("lo", variant(&|s| {
            let c = s.current.as_mut().unwrap();
            (c.mg_dl, c.text, c.level, c.trend) = (39.0, "LO".into(), 1, 2);
        })),
        ("stale", variant(&|s| s.current.as_mut().unwrap().time = now - 25 * 60)),
        ("nodata", variant(&|s| s.current = None)),
    ];
    let fail = || std::io::Error::other("rendering failed");
    for kind in [Kind::Value, Kind::Graph] {
        for (name, snap) in &states {
            let svg = render::svg(kind, Some(snap), now, Lang::En);
            std::fs::write(dir.join(format!("{kind:?}-{name}.png")), render::png(&svg, 144).ok_or_else(fail)?)?;
        }
        std::fs::write(dir.join(format!("{kind:?}-offline.png")), render::png(&render::svg(kind, None, now, Lang::En), 144).ok_or_else(fail)?)?;
    }
    println!("{}", dir.display());
    Ok(())
}

/// ZIP with `root/` at the top. The Linux binary keeps its executable bit.
fn zip_folder(folder: &Path, root: &str, zip_path: &Path) -> std::io::Result<()> {
    use zip::write::SimpleFileOptions;
    let mut zip = zip::ZipWriter::new(std::fs::File::create(zip_path)?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut stack = vec![(folder.to_path_buf(), root.to_string())];
    while let Some((dir, name)) = stack.pop() {
        zip.add_directory(format!("{name}/"), options.unix_permissions(0o755)).map_err(std::io::Error::other)?;
        let mut entries: Vec<_> = std::fs::read_dir(&dir)?.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let entry_name = format!("{name}/{}", entry.file_name().to_string_lossy());
            if path.is_dir() {
                stack.push((path, entry_name));
            } else {
                let mode = if entry_name.ends_with("/bin/gllu-opendeck") { 0o755 } else { 0o644 };
                zip.start_file(entry_name, options.unix_permissions(mode)).map_err(std::io::Error::other)?;
                zip.write_all(&std::fs::read(&path)?)?;
            }
        }
    }
    zip.finish().map_err(std::io::Error::other)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_lists_only_included_binaries() {
        let both: Value = serde_json::from_str(&manifest(true, true)).unwrap();
        assert_eq!(both["CodePathWin"], "bin/gllu-opendeck.exe");
        assert_eq!(both["CodePathLin"], "bin/gllu-opendeck");
        assert_eq!(both["OS"].as_array().unwrap().len(), 2);
        assert_eq!(both["Version"].as_str().unwrap().split('.').count(), 4);

        let linux: Value = serde_json::from_str(&manifest(false, true)).unwrap();
        assert!(linux.get("CodePathWin").is_none());
        assert_eq!(linux["CodePath"], "bin/gllu-opendeck");
        assert_eq!(linux["OS"][0]["Platform"], "linux");

        let windows: Value = serde_json::from_str(&manifest(true, false)).unwrap();
        assert!(windows.get("CodePathLin").is_none());
        assert_eq!(windows["OS"].as_array().unwrap().len(), 1);
        for action in windows["Actions"].as_array().unwrap() {
            assert!(action["UUID"].as_str().unwrap().starts_with(PLUGIN_UUID));
        }
    }
}
