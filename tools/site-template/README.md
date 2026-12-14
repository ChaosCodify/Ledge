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
- No stock pictures, no fake screenshots, no invented quotes.
- One accent colour: `--teal: #2c6280`. The rest is ink, cream and paper.
- The footer says the licence, and that AI helped.

## Rebuild the share card

`tools/brand/make-graphics.ps1` in the Ledge repo draws the pictures with
Windows' own drawing calls, so the sizes are exact. Change the text in it, run
it in PowerShell, and copy the output.
