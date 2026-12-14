# The web version (PWA)

Ledge runs in a browser too. It installs like an app, opens with the network
off, and keeps no account. Servers only hand over the files; the sheet work
happens on the machine in front of you.

## Build it

```
npm run build:web
```

That does three things:

1. Compiles `web-core` to WebAssembly. It is the same Rust model, formula
   engine and `.xlsx` reader/writer as the desktop app.
2. Builds the page with `vite.config.web.ts`, which swaps the Tauri calls for
   the small stand-ins in `src/web/`.
3. Copies the engine next to the page as `dist-web/core.wasm`.

The result is a plain folder: `dist-web`. Serve it over http or https. A plain
`file://` open does not work, because browsers block WebAssembly and service
workers there.

## The one download for people

```
npm run pack:web
```

That builds the site and writes `release/Ledge-Web-0.3.0.zip`. The site files
sit at the top of the zip, so a host takes the zip as it is. The zip also holds:

- `Start Ledge.cmd`: double-click it on Windows. `serve.ps1` serves this folder
  on `127.0.0.1` and opens the browser, so a person who does not use web apps
  can start it. Nothing leaves the computer.
- `start-ledge.sh`: the same job on macOS and Linux. Run `sh start-ledge.sh`.
  It uses python3, node or php, whichever one really answers, and opens the
  browser once the server answers. A stub that only prints "install me" is
  skipped, not trusted.
- `README.txt`: the same steps in plain words, for Windows, macOS, Linux and
  phones.
- `favicon.ico`: the Ledge icon in the browser tab.

Keep `index.html` as it is. A web host looks for that name; `Start Ledge` is
the friendly way in. The release workflow makes the same zip and attaches it to
the draft release next to the Windows and Linux builds.

A copy in a subfolder also works: `http://127.0.0.1:8123/ledger/` shows
`ledger/index.html`, and `/ledger` redirects to `/ledger/`. The folder check in
`serve.ps1` compares whole paths, so it cannot serve a neighbour folder.

## Try it on this computer

```
npm run preview:web      # http://localhost:4173/
```

## Put it online

Any static host works: GitHub Pages, Netlify, a folder on your own server. Copy
`dist-web` as it is. The page uses relative paths, so a folder such as
`https://example.com/ledge/` works without a change. `dist-web/index.html` is
the entry point.

### GitHub Pages (the free host for the landing page)

One repository holds both parts. `.github/workflows/pages.yml` copies `site/`
to the artifact root and `dist-web` to `app/` inside it, then publishes the
whole thing:

| Address | Shows |
|---|---|
| `https://chaoscodify.github.io/Ledge/` | the landing page, from `site/` |
| `https://chaoscodify.github.io/Ledge/app/` | the web app, from `dist-web` |

The buttons on the page are relative (`./app/`), so the same page works on
GitHub Pages, on Cloudflare Pages, or in a folder on any server.

Steps, once the repository is public:

1. Push to `main`.
2. Settings → Pages → Source: **GitHub Actions**.
3. Wait for the "Site and web build to Pages" run. The address above then
   works.
4. In the repository page, use the gear next to "About" and set **Website** to
   the landing page address. That is the link that shows on the repository.

GitHub Pages is free for public repositories. No card, no second account, and
no page-view script of its own.

### The Cloudflare copy

| | |
|---|---|
| Address (production) | https://ledge-web-lg3wt5.freebuff.site |
| Address (preview) | https://ledge-web-lg3wt5-preview.freebuff.site |
| Site id | `b3f1c2d4-5a6e-4f70-9b21-8c0d3e9a1f55` |
| Host | Cloudflare, through Freebuff Sites |

`host/worker.js` only hands out the files; `host/manifest.json` points at
`dist-web`. Deploy with the Sites tool, environment `preview` first and
`production` when the owner says so.

One thing the host adds: Cloudflare puts its own page-count script
(`static.cloudflareinsights.com/beacon.min.js` and `/cdn-cgi/rum`) on the page.
It counts page views. It does not see a file. A self-hosted copy, or GitHub
Pages, has no such script.

Install it: open the site in Chrome or Edge, then use the install button in the
address bar (or the browser menu, "Install Ledge"). On a phone, "Add to Home
Screen".

## What the web build does

- Opens `.xlsx` from the file picker, and a dropped file.
- Edits values and formulas, undo and redo, sheets, formats, merges, freeze,
  widths, page breaks.
- Saves with the browser's own "Save as" window on Chromium, or as a download
  elsewhere.
- Keeps an autosave copy in the browser (IndexedDB), so a closed tab does not
  lose the work. The next start offers it, like the desktop app.
- Notes, self-checks, linked data tables, themes and JavaScript cells are kept
  in browser storage, next to the sheet.
- Installs and opens offline after the first visit. The service worker
  (`public/sw.js`) holds the page, the styles and the engine.

## What it cannot do yet

- No version history, no workbook diff, no backups folder: those need files on
  disk. The autosave copy is the safety net.
- A save keeps the charts, the drawings that hold them, their pictures, cell
  comments and Excel tables of the file the user opened. The browser engine
  runs the same merge as the desktop app (`keep_parts.rs`, compiled into
  `core.wasm`), and the status line names what it kept.
- A macro needs a `.xlsm` name. The browser cannot save one yet, so the macro
  stays in the old file and the save says so. Conditional formats, data
  validation and Excel 365 comments are still dropped: they live inside the
  sheet XML that a save rebuilds.
- Media cells and widgets read a file path. In the browser they only work with a
  file picked in the same session.
- No `.csv` choice of delimiter, and a CSV opens as a new sheet.
- The engine is about 4 MB (`core.wasm`), 1.2 MB over the wire when the server
  gzips it. It is cached after the first visit.

## How it is put together

| Part | File | Job |
|------|------|-----|
| Engine | `web-core/src/lib.rs` | One `ledger_call` entry point; every command is a JSON request and answer. |
| Loader | `src/web/core.ts` | Fetches `core.wasm`, loads it, sends one command. |
| Tauri stand-in | `src/web/tauri-core.ts` | The same `invoke` names the app already uses. |
| Window stand-in | `src/web/tauri-window.ts`, `tauri-webview.ts`, `tauri-dpi.ts` | Title, drag and drop, sizes. |
| Files | `src/web/files.ts` | Picker, download, IndexedDB. |
| Build | `vite.config.web.ts`, `tools/build-web.mjs` | Aliases, relative base, engine copy. |
| Install | `public/manifest.webmanifest`, `public/sw.js` | Name, icons, offline cache. |

The desktop build does not use any of the `src/web` files as a whole module
except the file picker, which loads them only when Tauri is absent.

## No network, by design

The page makes no request except its own files. There is no telemetry, no
analytics, no update check. The service worker caches what the page loads and
nothing else.
