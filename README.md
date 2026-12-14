# Ledge

**Beta (0.3.0).** Not ready to be your only spreadsheet. It can lose or break a
file. Use it on copies, and keep a copy of important work.

- **Try it now:** https://chaoscodify.github.io/Ledge/app/ (no install)
- **Download:** https://github.com/ChaosCodify/Ledge/releases/latest
  (Windows installer, and the zip that runs offline from a folder)
- **The landing page:** https://chaoscodify.github.io/Ledge/

A local-first, offline spreadsheet compatible with `.xlsx` files. Vanilla TS + Canvas
frontend, Rust (Tauri v2) backend, reading/writing real `.xlsx` files. No
telemetry, no accounts, no phone home.

## How this was made

Most of the code and text came from an AI coding tool. A person set the goals,
chose what to keep, and tested the result on real files. AI makes mistakes, so
treat the app as a beta: keep a copy of important work.

## Goal

> I want to build an app that does **fully-offline `.xlsx` spreadsheet editing**
> to solve **being locked out of your own data without a cloud/telemetry-heavy
> app** for privacy-focused, offline-first users.

## What it needs

| | |
|---|---|
| System | 64-bit Windows 10, version 1809 (October 2018) or newer, or Windows 11. Linux: a 64-bit desktop with WebKitGTK 4.1 |
| WebView2 | Already part of Windows 10 (1803 and later) and Windows 11. The installer adds it on an older build |
| Memory | 2 GB works. 4 GB is comfortable |
| Disk | About 15 MB for the app, plus your files |
| Network | None. It opens, edits and saves with the network off |
| Account | None |

Windows 7 and 8.1 are **not** supported: Tauri dropped Windows 7 in 2.12
(September 2026), and Microsoft no longer ships WebView2 for it.

There is no GPU or driver requirement: the grid is one canvas, drawn with the
plain 2D API that every Windows 10 machine has.

## Quick start

```bash
npm install          # frontend deps
npm run tauri dev    # run the desktop app (Windows/Linux)
npm run build        # type-check + bundle the frontend
npm run tauri build  # installers for this computer

npm run build:web    # the installable web version, into dist-web
npm run preview:web  # try the web version at http://localhost:4173/
```

## Build on Linux or macOS

```bash
bash scripts/build.sh          # the app for this computer
bash scripts/build.sh --web    # and the browser zip
bash scripts/build.sh --test   # run the Rust tests first
bash scripts/build.sh --check  # only report tools and libraries
```

The script checks the tools and the system libraries first, then builds. It
names what is missing, with the command that installs it.

- **Linux:** an AppImage and a `.deb`, in `src-tauri/target/release/bundle/`.
  The AppImage is one file: `chmod +x` it, then start it. It needs FUSE; without
  FUSE, run it with `--appimage-extract-and-run`.
- **macOS:** a `.app` and a `.dmg`, for the processor of the Mac that builds
  them (Apple silicon or Intel).

Windows is unchanged: `npm run tauri build`.

## The web version

Ledge also runs in a browser, as an installable app that opens offline. It is
the same frontend with the same Rust engine, compiled to WebAssembly. Serve the
`dist-web` folder from any static host and install it from the browser.
Details, limits and the file map: `docs/WEB.md`.

## Portable use

`npm run tauri build` also leaves a plain executable at
`src-tauri/target/release/ledger.exe`. Copy it to a USB stick and run it there.
It uses the WebView2 runtime that Windows 10 and 11 already have; it needs no
installer and writes nothing outside its own folder except settings in your
user profile.

The Rust backend lives in `src-tauri/`. Source map:

- `src/grid/` — virtualized canvas grid (`Viewport`, `GridRenderer`, …)
- `src/logger/` + `src/core/DebugShell.ts` — framework-agnostic logger + debug shell
- `src-tauri/src/model/` — workbook / sheet / cell / undo-redo state
- `src-tauri/src/formula/` — tokenizer, parser, dependency graph, function registry
- `src-tauri/src/io/` — `.xlsx` reader/writer (umya-spreadsheet, calamine fallback),
  `file_health.rs`, which reports the parts a file holds, and `keep_parts.rs`,
  which puts charts, comments, tables and a macro back on save
- `src/core/themes.ts` — theme files (JSON), see `docs/THEMES.md`
- `web-core/` — the same model, formulas, `.xlsx` and keep-parts code as a
  WebAssembly crate
- `src/web/` — the browser stand-ins for Tauri (files, window, engine loader)
- `docs/WEB.md` — the web build · `docs/FILE-FORMAT.md` — what a file holds
- `docs/CHANGELOG.md` — what changed in each version

## Using the logger

The logger is a framework-agnostic singleton — drop-in for any JS/TS stack.

```ts
import { logger } from './logger/logger';

logger.info('loading'), logger.debug('trace'),
logger.warn('careful'), logger.success('saved'),
logger.error('boom'), logger.user('Saved!');           // -> toast
```

- `subscribe(cb)` to receive every entry (this drives the Debug Shell).
- Keeps the last 2000 entries, newest last.
- `toClipboard()` / `toText()` for a report.
- Mirrors to the devtools console.

### Debug Shell
- Press **Ctrl+`** (backtick) or click wherever a Debug Shell toggle button appears.
- Shows toast notifications for high-signal events, plus a filterable log panel
  with Copy / Clear.

## Pushing changes

Uses `scripts/push.sh` (bash):

```bash
./scripts/push.sh "commit message"
```

It will `git init` if needed, stage everything, commit, and push to `origin main`.
Run `./scripts/push.sh "your message"` with a real message (not default).

## Roadmap & feedback
- See `docs/BUILD-PLAN.md` for the phased build outline and the feature sign-off list.
- See `docs/ROADMAP.md` for the SLC-driven build plan.
- See `docs/FEEDBACK.md` for the F×Feasibility×Impact scoring backlog.

## Publishing

- `.github/workflows/release.yml` builds the Windows and Linux installers on a
  `v*` tag, as a draft release. Signing keys are repository secrets; without
  them the builds are unsigned.
- `.github/workflows/pages.yml` publishes two things to GitHub Pages, in one
  folder: the landing page from `site/` at `/`, and the web app from `dist-web`
  at `/app/`. The launcher files are removed from the public copy, because they
  belong in the zip. Turn Pages on in the repository settings, source "GitHub
  Actions"; the first push to `main` then publishes
  `https://chaoscodify.github.io/Ledge/`.
- The landing page's buttons are relative: `./app/` for the online copy, and
  `releases/latest` on GitHub for the downloads. A different host works without
  edits when it keeps the same two-folder layout.

## License / Transparency
Open source, no telemetry, no analytics. Files stay on your machine.