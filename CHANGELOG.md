# Changelog

The app shows the entry of its own version under **About**. Release notes on GitHub are taken
from here as well.

## [1.5.0] – 2026-12-01

### Added
- Export a custom period: the export dialog on the Reports page has a third choice, **Custom period**, besides the report period and all data. Enter the first and the last day (`YYYY-MM-DD` or `DD.MM.YYYY`; prefilled with the report period); whole days in local time are exported. It applies to the PDF report, the CSV file and the encrypted ZIP for email, and the file names carry the chosen dates.

## [1.4.0] – 2026-11-30

### Added
- The tray can show the change over the last 5 minutes (the "delta", e.g. `+0.3` or `-12`) as another icon after the trend arrow – also on its own, without the arrow. Turn it on under Appearance → Tray icon → "Show the change over 5 minutes". It compares with the reading closest to 5 minutes earlier (scaled to 5 minutes when only an older one is there, up to 15 minutes back) and shows "-" when there is none or the reading is LO/HI.
- The tray tooltip shows the change as well, e.g. "6.2 mmol/L ↗ Rising (+0.3 in 5 min)".

## [1.3.0] – 2026-11-29

The first release since 1.0.0: it also brings everything from 1.1.0 and 1.2.0 below, which were not released on their own.

### Added
- OpenDeck / Stream Deck plugin: the **Glucose** key shows the current value, unit, trend arrow and the age of the reading, the **Glucose graph** key the value above the last three hours with the target band – coloured with your range colours, grey once the reading is older than 15 minutes, and "offline" when the app is not running. Pressing a key opens the app. Windows and Linux.
- The Windows installer can install the plugin into OpenDeck (preselected when OpenDeck is found) and updates it with the app. The installer, the `.deb` and every release also carry the plugin file for OpenDeck's *Plugins → Install from file*.
- The plugin needs no account: the app keeps the current value in a local file only you can read (on Linux in memory only) and deletes it when it quits. Settings → System → "OpenDeck / Stream Deck plugin" turns this off.

## [1.2.0] – 2026-11-02 (included in 1.3.0)

### Added
- Caching server: scheduled email reports. With `GLLU_SMTP_URL` set, `gllu-server` emails a daily (yesterday), weekly (last Monday to Sunday) and/or monthly (previous month) report with the PDF attached – daily emails also show time in range, average, GMI and the number of lows and highs. Optionally the PDF goes into an AES-256 ZIP and the email carries no glucose values. A restart never sends a report twice, and after downtime the latest missed report is sent once. `gllu-server report --send-now daily|weekly|monthly` tests the setup, `gllu-server report --preview FILE.pdf` writes a report. See the server README for all settings.
- The server's Docker image includes the time zone database (set `TZ`, e.g. `Europe/Vienna`).
- Smarter alerts (Settings → Notifications): **predicted low** – the trend of the last 20 minutes reaches the low threshold within 10–30 minutes (on by default); **falling fast** and **rising fast** – trend arrow straight down/up or faster than a rate you choose; **urgent low** below 3.0 mmol/L (54 mg/dL). Prediction and trend alerts are shown once per episode.
- Quiet hours: between two times (also across midnight) only urgent lows notify; what is suppressed is not shown afterwards either.
- Snooze: the tray menu mutes alerts for 30 minutes, 1 or 2 hours (or resumes them); on Linux notifications also have a "Snooze 30 min" button. Urgent lows are never snoozed, and the tray tooltip shows until when alerts are snoozed.
- German translation: the whole app, notifications, the tray menu, the PDF report, the export email and the server's email reports (`GLLU_LANG=de`). Settings → Display → Language chooses System, English or Deutsch and switches at once; German uses the decimal comma.

### Fixed
- The prompt to accept updated LibreLinkUp documents read "accept the an updated legal document".

## [1.1.0] – 2026-11-02 (included in 1.3.0)

### Added
- Printable PDF report: statistics, time in ranges, insulin & carbs, the AGP with pattern insights, the daily profiles (seven days per page, with note markers and daily totals) and the list of notes, on A4 pages. The font is built in, so the report looks the same everywhere.
- Export on the Reports page: the new **Export…** button saves the selected report period (or all data) as a PDF report or a CSV file, or packs the CSV, the PDF or both into a ZIP file encrypted with AES-256 and attaches it to a new email in your mail program (Outlook, Thunderbird and other programs that support Simple MAPI on Windows, the desktop's mail program on Linux). Tell the recipient the password another way; the file opens with 7-Zip, WinRAR or Keka.
- Insulin and carbs in notes: a note can record rapid-acting or long-acting insulin, or a treatment you name yourself, with the units given, and the carbohydrates eaten (a decimal comma works too). They are shown in the graph tooltips, included in the CSV export and import, and read from LibreView exports ("Rapid-Acting Insulin", "Long-Acting Insulin" and "Carbohydrates" columns).
- Note markers are coloured by what they record: blue for insulin, orange for carbs, grey for other notes – in the graphs and in the daily profiles calendar.
- Reports: a new "Insulin & carbs" card with the average daily rapid-acting, long-acting and total insulin, the carbs per day and a bar chart of every day of the period.
- Day details list the day's notes with its insulin and carbs totals; click a note to edit it.
- The demo mode (`--demo`) includes meals, insulin and notes.

### Changed
- Exporting readings moved from Settings → Import & export to the Reports page.
- Notes written by a newer version keep their extra information when they are edited here.

### Fixed
- Counts read correctly in the singular ("1 note" instead of "1 notes").

## [1.0.0] – 2026-10-31

First stable release. Includes everything from 0.2.0 below.

## [0.2.0] – 2026-10-29

### Added
- Notes: add a note at any time (meal, insulin, exercise, …) with the new "Add note" button or by clicking the graph. Notes appear as markers on the dashboard graph, in the day details and in the daily profile calendar, and pointing at a marker shows the note. Notes are stored next to the glucose log (encrypted together with it), merged between computers that share a synced log folder, and included in the CSV export and import – LibreView exports bring their notes along too.
- Hover the glucose graph to see the time and value under the pointer, in every graph style (line, dots, line + dots), in the day details and in the daily glucose profiles calendar.
- The trend arrow can be shown as a separate, second tray icon so the number keeps the full icon width and stays readable (Appearance → Tray icon, on by default).
- About page with the version, what's new, and links to the source code, issues, releases, documentation and licence.

### Fixed
- Windows autostart: when the app starts at sign-in before the taskbar is ready, the tray icon could fail to register and never appeared, so the app ran invisibly. The icon is now re-created until it is shown. Turning autostart on in the app also clears a "disabled" switch left in Task Manager → Startup apps.
- The value in the tray icon is centred on the actual glyphs of the installed font instead of an estimated width, horizontally and vertically.

## [0.1.0] – 2026-10-29

First release of Genius LibreLinkUp: tray readout with trend arrow, alerts, dashboard graph, encrypted glucose log with LibreView-style reports, caching server, built-in updater.
