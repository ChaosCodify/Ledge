# Site template

One page, one file, no build step. Copy it into a repo, fill the parts in
brackets, add the workflow, and Pages serves it.

Every site in the family uses this: same colours, same card grid, same
"honest list", same footer. A visitor who lands on two of them sees one maker.

## How to use it

1. In the repo, make a folder named `site`.
2. Copy `index.html` into it.
3. Copy `pages.yml` to `.github/workflows/pages.yml` in that repo.
4. Put the pictures in `site/img/`:
   - `app.png` — the hero screenshot. Width 1000 to 1400 px is enough.
   - `icon.png` — 512 px square, for the browser tab.
   - `card-1280x640.png` — the share card, exactly 1280 by 640.
5. Replace every `{{...}}` in `index.html`. Search for `{{` to find them all.
   Delete the blocks you do not need: the numbers section, the gallery.
6. On GitHub: **Settings → Pages → Source: GitHub Actions**. Then push to
   `main`. The page goes live at `https://chaoscodify.github.io/<repo>/`.

## Rules that keep the pages the same class

- Say what it does in the first line. No adjectives that a rival could also use.
- The honest list is not optional. Every page has one.
- Real numbers, with a source you can check. File sizes, counts, versions.
- Every download button says the file size.
- Structure is fixed: the blocks, the order and the words. The colours are not.
  Use the app's own default theme, so the page and the program look like one thing.
- Use the app's own icon file for the header mark and the tab icon. Do not draw
  a new logo for the page. Slipstream: `docs/brand/icon.png`. SH.MD:
  `src-tauri/icons/icon-512.png`.
- No stock pictures, no fake screenshots, no invented quotes.
## The colours come from the app

Copy the `:root` block out of the app's own stylesheet, then map it like this:

| Page variable | App variable |
| --- | --- |
| `--paper` | the page background (`--bg`) |
| `--card` | a raised panel (`--panel`) |
| `--cream` | a low panel or a chip (`--panel-3`, `--accent-dim`) |
| `--ink` | the strong text colour (`--text-strong`) |
| `--muted` | the quiet text (`--muted-2`) |
| `--line` | the border colour (`--line`) |
| `--teal` | the accent (`--accent`) |
| `--radius` | the app's corner radius |
| `--font` | the app's font stack |

Then add a short block of overrides for the parts the app draws differently:
button fills, the headline colour, hover states. The two finished pages are the
worked examples: `site/index.html` in the slipstream repo, and in the shmd-v2
repo.

Current defaults, checked in the source:

| App | Default theme | Page |
| --- | --- | --- |
| Ledge | light: paper `#fbf8f1`, ink `#17262e`, teal `#2c6280` | cream and teal |
| Slipstream | `slipstream`: bg `#0e1016`, panel `#1a1d27`, accent `#ff7030`, radius 3 px | navy and orange |
| SH.MD | `matrix`: bg `#000`, panel `#060a08`, text `#c8f5d4`, accent `#00e676`, mono | black terminal |
- The footer says the licence, and that AI helped.

## Rebuild the share card

`tools/brand/make-graphics.ps1` in the Ledge repo draws the pictures with
Windows' own drawing calls, so the sizes are exact. Change the text in it, run
it in PowerShell, and copy the output.
