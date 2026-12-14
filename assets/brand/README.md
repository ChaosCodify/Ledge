# The pictures

All of these are made by `tools/brand/make-graphics.ps1`. Change the colours or
the words in that script, run it again, and every file here is rebuilt. It needs
Windows PowerShell and nothing else: no browser, no network, no packages.

```bash
powershell -NoProfile -ExecutionPolicy Bypass -File tools/brand/make-graphics.ps1
```

| File | Size | Where it goes |
|---|---|---|
| `card-1280x640.png` | 1280×640 | The GitHub social preview: repository, Settings, Social preview, Upload. Also the link preview on the site (`og:image`, copied to `site/img/`). |
| `banner-1500x500.png` | 1500×500 | Wide banner for a listing, a README header or a post. `README.md` shows it at the top. |
| `icon-1024.png` … `icon-32.png` | square | Store or listing icons, and anywhere that wants a larger mark than `public/favicon.ico`. The app's own icons stay in `src-tauri/icons/`. |

Rules that keep it looking the same:

- The cream is `#f5efe1` and the paper is `#fbf8f1`, the same as the site.
- The ink is `#17262e` and the teal is `#2c6280`, the same as the logo.
- The screenshot inside a picture is `site/img/app.png`. Replace that file with a
  newer screenshot, run the script, and both pictures update.
- Text is Segoe UI. It is on every Windows machine, and it is what the site uses.
