# Theme files

A theme is one JSON file. Users can add their own colours and patterns without
touching the code.

## Where themes live

Windows: `%APPDATA%\com.nexus.ledger\themes\`

Open `Settings…` in the File menu, pick **Themes folder** to see it.

## How to use one

1. Settings… → **Import theme…** → pick a `.json` file. It is copied into the
   theme folder and used right away.
2. Settings… → **Export theme…** saves the theme you are using as a `.json`
   file, to share with someone else.
3. Settings… → the Theme list picks any installed theme.
4. The sun / moon button in the header always switches between the two
   built-in themes: Soft light and Dark.

## File format

```json
{
  "name": "Paper and ink",
  "base": "light",
  "colors": {
    "bg-dark": "#f6efdd",
    "panel-bg": "#efe6d2",
    "border-color": "#d8cbb0",
    "header-bg": "#e9dfc7",
    "text-main": "#332f26",
    "text-muted": "#6d6555",
    "accent-color": "#7a4b8c",
    "accent-light": "rgba(122, 75, 140, 0.14)",
    "grid-line": "#e2d7bd",
    "header-text": "#5b5446"
  },
  "canvas": {
    "bg": "#f6efdd",
    "gridLine": "#e2d7bd",
    "text": "#332f26",
    "headerBg": "#e9dfc7",
    "headerText": "#5b5446",
    "selectionBorder": "#7a4b8c"
  }
}
```

### Fields

- `name` (required): what the Settings list shows.
- `base` (required): `"light"` or `"dark"`. It sets the window frame and the
  starting colours. The lines on the sun/moon button follow the base.
- `colors` (optional): CSS variables for the app frame. Only these keys work:
  `bg-dark`, `panel-bg`, `border-color`, `header-bg`, `text-main`,
  `text-muted`, `accent-color`, `accent-light`, `selection-bg`,
  `selection-border`, `grid-line`, `header-text`.
- `canvas` (optional): colours of the grid itself: `bg`, `gridLine`, `headerBg`,
  `headerLine`, `headerText`, `headerTextSelected`, `headerSelected`,
  `cornerBg`, `activeRing`, `selectionFill`, `selectionBorder`, `text`,
  `errorText`.
- `images` (optional): pictures that tile behind the chrome. Keys: `header`,
  `toolbar`, `footer`, `grid`. Each value must be a data URL, for example
  `data:image/png;base64,iVBORw0KGgo...`. Web links are ignored on purpose: a
  theme must not make a network call.

Everything is optional except `name` and `base`, so a theme can change one
colour only.

## Patterns and pictures

Make a small tile (32×32 or 64×64 px) and turn it into a data URL:

```
python tools/tile_to_theme.py my-tile.png grid
```

That prints the `images` block to paste into the theme file. `grid` tiles the
sheet background; `header`, `toolbar` and `footer` tile the three bars.

A ready-made example is `docs/examples/paper-and-ink.json`. Import it to see how
the fields look.

Keep image data under 2 MB per theme: the whole file is read at start.

## Notes and limits

- Scrollbars belong to the grid, so they take the canvas colours
  (`headerBg`, `cornerBg`, `headerText`), not a picture.
- A theme cannot change the cell text colours that come from the file, and it
  cannot break the readable-text rule: a filled cell with no text colour still
  picks a light or dark ink from its fill.
- Bad or broken theme files are skipped and logged; the app falls back to
  Soft light.
