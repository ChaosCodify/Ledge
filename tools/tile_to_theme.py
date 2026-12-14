"""Turn a small picture into a data URL for a Ledge theme file.

Usage: python tools/tile_to_theme.py my-tile.png [region]

`region` is header, toolbar, footer or grid (default: grid).
The tool prints the `images` block to paste into the theme JSON.
"""

import base64
import sys
from pathlib import Path


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 1
    path = Path(sys.argv[1])
    region = sys.argv[2] if len(sys.argv) > 2 else "grid"
    if region not in {"header", "toolbar", "footer", "grid"}:
        print("region must be header, toolbar, footer or grid")
        return 1
    if not path.is_file():
        print(f"no such file: {path}")
        return 1

    mime = "png" if path.suffix.lower() == ".png" else path.suffix.lstrip(".").lower()
    data = base64.b64encode(path.read_bytes()).decode("ascii")
    if len(data) > 2_000_000:
        print("that picture is too big for a theme (over 2 MB as text)")
        return 1
    print('"images": {')
    print(f'  "{region}": "data:image/{mime};base64,{data}"')
    print("}")
    print(f"\n# {path.name}: {len(data)} characters of base64")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
