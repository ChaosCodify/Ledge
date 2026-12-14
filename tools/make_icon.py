"""Draw the Ledge app icon and write app-icon.png (1024 px) for `tauri icon`.

The mark: a teal rounded square with five cream tiles in a 3x3 grid. The tiles
form the left column and the bottom row, so the mark reads as a capital L and
as spreadsheet cells at the same time. Shapes only, so it stays sharp at 16 px.

Run: python tools/make_icon.py
"""

from PIL import Image, ImageDraw

SCALE = 4                     # draw big, then shrink for smooth edges
SIZE = 1024
BIG = SIZE * SCALE

TEAL = (44, 98, 128, 255)     # matches --accent-color in the light theme
CREAM = (245, 239, 225, 255)

img = Image.new("RGBA", (BIG, BIG), (0, 0, 0, 0))
draw = ImageDraw.Draw(img)

# Rounded square badge.
draw.rounded_rectangle([0, 0, BIG - 1, BIG - 1], radius=228 * SCALE, fill=TEAL)

# 3x3 grid of cells: padding 148, gap 40, cell 216 (216*3 + 40*2 + 148*2 = 1024)
PAD = 148 * SCALE
GAP = 40 * SCALE
CELL = 216 * SCALE
RADIUS = 30 * SCALE

filled = {(0, 0), (1, 0), (2, 0), (2, 1), (2, 2)}   # the L
for row in range(3):
    for col in range(3):
        left = PAD + col * (CELL + GAP)
        top = PAD + row * (CELL + GAP)
        if (row, col) not in filled:
            continue
        box = [left, top, left + CELL, top + CELL]
        draw.rounded_rectangle(box, radius=RADIUS, fill=CREAM)

img.resize((SIZE, SIZE), Image.LANCZOS).save("app-icon.png")
print("wrote app-icon.png", SIZE)
