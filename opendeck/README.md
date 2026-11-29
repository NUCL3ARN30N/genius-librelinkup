# OpenDeck / Stream Deck Plugin

Shows the current glucose value of the Genius LibreLinkUp desktop app on a key of an
[OpenDeck](https://github.com/nekename/OpenDeck) device (Elgato Stream Deck and compatible
decks, Windows and Linux).

| Action            | Key                                                                        |
| ----------------- | -------------------------------------------------------------------------- |
| **Glucose**       | Value, unit, trend arrow and the age of the reading, coloured by range     |
| **Glucose graph** | Value and trend arrow above the last three hours with the target band      |

Keys use the range colours from *Appearance*, turn grey when the reading is older than 15 minutes
and show **offline** when the app is not running. Pressing a key brings the app to the front (or
starts it).

> ⚠️ Unofficial, not affiliated with Abbott. Never make treatment decisions based on it.

## Install

The desktop app must run on the same computer with *Settings → System → OpenDeck / Stream Deck
plugin* switched on (the default).

| Way                    | How                                                                                                                                                                                   |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Windows installer**  | Tick *Install the OpenDeck plugin* (preselected when OpenDeck is found), then restart OpenDeck. Updates of the app update the plugin; OpenDeck loads the new version on its next start |
| **Install from file**  | OpenDeck → *Plugins* → *Install from file* → `genius-librelinkup-opendeck-<version>.streamDeckPlugin` from the [releases](https://github.com/NUCL3ARN30N/genius-librelinkup/releases) |
| **Bundled file**       | The Windows installer puts `genius-librelinkup.streamDeckPlugin` in the program folder, the `.deb` in `/usr/share/genius-librelinkup/` – import it the same way                           |

Then drag *Glucose* or *Glucose graph* from the *Genius LibreLinkUp* category onto a key.

**OpenDeck as Flatpak:** the plugin runs inside the sandbox and needs to read the app's file:

```bash
flatpak override --user --filesystem=xdg-run/genius-librelinkup:ro me.amankhanna.opendeck
```

## How It Gets the Value

The plugin never talks to LibreLinkUp and needs no account. While the app runs it keeps a small
snapshot – current value, trend, the last three hours, target range and colours – in a file only
your user can read:

| System  | File                                                                    |
| ------- | ----------------------------------------------------------------------- |
| Windows | `%LOCALAPPDATA%\genius-librelinkup\genius-librelinkup\data\live.json`  |
| Linux   | `$XDG_RUNTIME_DIR/genius-librelinkup/live.json` (in memory, gone at logout) |
| Both    | `$GLLU_HOME/live.json` when `GLLU_HOME` is set                         |

The app rewrites it every 30 seconds and deletes it when it quits or the switch is turned off.
The plugin checks it every 2 seconds and treats a snapshot older than two minutes as *offline*.
Its format is [`src/live.rs`](../src/live.rs) in the app, which the plugin includes.

The plugin logs to `plugin.log` in its folder (`%APPDATA%\opendeck\plugins\io.github.nucl3arn30n.genius-librelinkup.sdPlugin\`,
`~/.config/opendeck/plugins/…` on Linux).

## Building

```bash
cargo build --release -p gllu-opendeck   # the plugin and the packager
target/release/gllu-opendeck-package     # target/opendeck/<id>.sdPlugin/ and genius-librelinkup.streamDeckPlugin
```

Without arguments the packager packs this system's build. `--windows EXE --linux BIN` packs both
into one file (that is what the release does), `--out DIR` and `--file NAME` choose where it goes,
and `--preview DIR` writes every key state as a PNG.

Run the packager before `iscc` (the installer includes its output) and before `cargo deb`.

The plugin speaks the Stream Deck SDK's WebSocket protocol (`registerPlugin`, `willAppear`,
`willDisappear`, `keyUp`, `setImage`, `showAlert`); `manifest.json` adds OpenDeck's
`CodePathLin` for the native Linux binary. Keys are drawn as SVG and rasterised with resvg using
the built-in Noto Sans Bold, so they look the same on every system. `tests/protocol.rs` runs the
real binary against a minimal stand-in for OpenDeck.
