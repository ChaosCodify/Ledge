# Ledge

![Ledge: spreadsheets that never call home](assets/brand/banner-1500x500.png)

[![Ko-fi](https://img.shields.io/badge/Ko--fi-Tip%20the%20maker-ff5e5b?logo=ko-fi&logoColor=white)](https://ko-fi.com/chaoscodify)

A spreadsheet that lives on your computer, not in someone else's.

Ledge opens and saves real `.xlsx` files. Excel opens what it makes. There is no
account to make, nothing is sent anywhere, and it keeps working with the network
off. I started it because opening a simple sheet should not need a sign-in and a
round trip to a server.

**It is a beta (0.3.0).** It can lose or break a file. Work on copies, and keep a
backup of anything that matters.

## Get it

- **Try it now**, no install: https://chaoscodify.github.io/Ledge/app/
- **Download** (Windows installer, and a zip for any system):
  https://github.com/ChaosCodify/Ledge/releases/latest
- **The download page**, with screenshots and the honest list of limits:
  https://chaoscodify.github.io/Ledge/
- **Spare address**, for the day GitHub is down:
  https://ledge-web-lg3wt5.freebuff.site/

## What it is

One canvas draws the grid. Plain TypeScript runs the window. A Rust core does the
real work: the workbook model, the formulas, and reading and writing `.xlsx`.

The bits people ask about:

- Formulas with Excel's error codes (`#NAME?`, `#DIV/0!`, that family).
- Charts, comments, tables, drawings and a macro stay in the file when you save.
- Insert a picture or a video on a cell. Double-click the video and it plays in a
  panel. The file stays where it is, up to 120 MB.
- Export the sheet as one HTML page that opens in any browser, values only, or as
  CSV. Nothing to install to read it.
- Undo and redo, autosave recovery, version history, and a compare of two files.
- About 15 MB installed, and 2 GB of RAM is enough.
- No GPU, no drivers, no fonts to fetch. A Windows 10 machine from 2018 is fine.

It does not run macros, and you cannot build a pivot table or a chart yet. Those
are the big two.

## What it needs

| | |
|---|---|
| Windows | 64-bit Windows 10, version 1809 (October 2018) or newer, or Windows 11 |
| WebView2 | Already on Windows 10 and 11. The installer adds it on an older build |
| Linux | A 64-bit desktop with WebKitGTK 4.1 |
| Memory | 2 GB works, 4 GB is comfortable |
| Disk | About 15 MB for the app, plus your files |
| Network | None. It opens, edits and saves with the network off |

Windows 7 and 8.1 do not work. Tauri dropped Windows 7 in 2.12, and Microsoft no
longer ships WebView2 for it.

## Build it

```bash
npm install          # frontend packages
npm run tauri dev    # run the desktop app while you work on it
npm run build        # type-check and bundle the frontend
npm run tauri build  # installers for this computer

npm run build:web    # the browser version, into dist-web
npm run preview:web  # look at it on http://localhost:4173/
```

### On Linux or macOS

```bash
bash scripts/build.sh          # the app for this computer
bash scripts/build.sh --web    # and the browser zip
bash scripts/build.sh --test   # run the Rust tests first
bash scripts/build.sh --check  # only say what is installed
```

The script looks at the tools and the system libraries before it starts, and
tells you the command that installs anything missing.

- **Linux** gives you an AppImage and a `.deb`. The AppImage is one file: `chmod
  +x` it and run it. It needs FUSE; on a machine without FUSE, add
  `--appimage-extract-and-run`.
- **macOS** gives you a `.app` and a `.dmg`, built for the Mac doing the build
  (Apple silicon or Intel).

Windows stays `npm run tauri build`.

## Two ways to run it

**On Windows**, the installer puts Ledge under your user folder and gives you a
Start menu entry. No administrator rights needed, and you can pick another folder.

**In a browser**, the same app and the same engine, compiled to WebAssembly. It
installs like an app and opens with the network off. You can use the online copy
above, or take the zip and run it from your own folder: nothing is fetched, and
the download works with no host at all. Steps, limits and the file map are in
[`docs/WEB.md`](docs/WEB.md).

**From a USB stick**: `npm run tauri build` also leaves a plain `ledge.exe` in
`src-tauri/target/release/`. Copy it anywhere and double-click it. It uses the
WebView2 that Windows already has.

## Where the code is

- `src/grid/` — the canvas grid: viewport, renderer, selection, number formats
- `src/logger/` and `src/core/DebugShell.ts` — the logger and the debug panel
- `src-tauri/src/model/` — workbook, sheets, cells, undo and redo
- `src-tauri/src/formula/` — tokens, parser, dependency graph, functions
- `src-tauri/src/io/` — `.xlsx` reading and writing (umya-spreadsheet, calamine as
  a fallback), `file_health.rs` for what a file holds, `keep_parts.rs` for putting
  charts, comments, tables and a macro back on save
- `web-core/` — the same model, formulas and file code as a WebAssembly crate
- `src/web/` — what the browser needs instead of Tauri
- `site/` — the download page
- `docs/` — `WEB.md` for the browser build, `FILE-FORMAT.md` for what a file
  holds, `THEMES.md` for theme files, `CHANGELOG.md` for what changed

### The logger

One logger, usable from anywhere, with no framework behind it.

```ts
import { logger } from './logger/logger';

logger.info('loading'), logger.debug('trace'),
logger.warn('careful'), logger.success('saved'),
logger.error('boom'), logger.user('Saved!');           // -> toast
```

It keeps the last 2000 entries, mirrors them to the devtools console, and
`toClipboard()` or `toText()` gives you a report to paste. `subscribe(cb)` gets
every new entry; that is what the debug panel listens to.

Press **Ctrl+`** to open the debug panel: toasts, plus a log you can filter and
copy.

## Publishing

- Tag `v0.3.0` (any `v*`) and `.github/workflows/release.yml` builds the Windows
  and Linux packages as a draft release. Add the signing secrets and the Windows
  build is signed; without them, Windows shows a SmartScreen warning.
- Every push to `main` runs `.github/workflows/pages.yml`. It puts the download
  page from `site/` at the repo's Pages address, and the web app from `dist-web`
  at `/app/`. The launcher files are left out of the public copy; they belong in
  the zip.
- The page's buttons are relative, so the same folder works on GitHub Pages, on
  Cloudflare, or in a folder on any server.

`scripts/push.sh "your message"` stages, commits and pushes in one go.

## Support

Ledge is free and stays free. If it saved you a subscription, you can
[tip the maker on Ko-fi](https://ko-fi.com/chaoscodify), or use the Sponsor
button on the repository page. The money pays for hosting, and one day for a
code-signing certificate so Windows stops showing a warning. Ko-fi is a separate
site: Ledge has no part in the payment and never sees it.

## Licence

**GNU Affero General Public License, version 3 (AGPL-3.0).** Copyright 2026
ChaosCodify. The full text is in [`LICENSE`](LICENSE).

What that means in plain words:

- You may run it, read it, change it, and give copies away.
- If you share a changed version, or run one as a service that other people use,
  you must let those people have its source, under this same licence.
- You cannot take this code and close it.

This is a copyleft licence on purpose. It keeps Ledge open, including when
someone puts a version of it on a server. The source is this repository:
https://github.com/ChaosCodify/Ledge

## How it was made

I set the goals and tested it on my own files. Most of the code and the words
came from an AI coding tool, in long sessions, with me choosing what to keep and
what to throw out. AI makes mistakes, which is why this is a beta and why the
"keep a copy" line is at the top instead of the bottom.

No telemetry, no analytics, no accounts. Your files stay on your disk.
