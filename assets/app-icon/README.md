# Tinta Presenta app icon

<img src="deckcraft.svg" alt="Tinta Presenta app icon: an ivory azulejo tile with amber corners and a rounded play triangle" width="128">

**Design:** the Tinta Office "azulejo" tile. An ivory rounded square with a quarter circle in each
corner, like a glazed wall tile, and the app's glyph in the middle: for Tinta Presenta, a rounded play triangle. The four
Tinta Office apps (Tinta PDF, Tinta Texto, Tinta Calculo, Tinta Presenta) share the tile and differ by
colour and glyph.

## Palette

| Colour | Hex | Used for |
|---|---|---|
| Ivory | `#F3EDE1` | The tile |
| Corner shading | derived | Each corner quarter shades from 12% darker at the corner to 35% lighter at the rim; the tile has no outline |
| Tinta Presenta (app colour) | `#C7780F` | The corners and the glyph |

## Geometry

A 512 × 512 viewBox, a rounded square with `rx=112`, full bleed. Windows uses the full tile.
The Linux icon theme (`hicolor/`, PNGs and scalable SVG) puts it on a transparent margin, the body
13/16 of the canvas (1 px at 16 px), so it is as large as other apps' icons in menus and panels.
The macOS icons (`.icns`, `-macos-512.png`) sit on Apple's grid: an 824/1024 body with a
transparent margin. At 32 px and below a simplified tile is drawn (smaller corners, bolder glyph)
so the icon stays legible at 16 px.

## Files

| File | Use |
|---|---|
| `deckcraft-1024.png` | 1024 px render of the full tile |
| `deckcraft.icns` | macOS bundle icon (Apple's grid) |
| `deckcraft.ico` | Windows exe icon, 16–256 px (embedded by `apps/deckcraft/build.rs`) |
| `deckcraft.svg` | Master vector, the full-bleed tile |
| `hicolor/scalable/apps/ai.storyteller.deckcraft.svg` | Linux scalable icon: the master with the Linux margin |
| `hicolor/<size>/apps/ai.storyteller.deckcraft.png` | Linux icon theme, 16–512 px, with the Linux margin; the 256 px one is also the runtime window icon on Windows and Linux |
| `LICENSE.txt` | MIT OR Apache-2.0 |

The app ID is `ai.storyteller.deckcraft`. It's used for the hicolor icon names, the Wayland app ID and
`packaging/linux/ai.storyteller.deckcraft.desktop`.

## Provenance and regenerating

Original artwork for Tinta Office, drawn in code by
[`packaging/tinta-icons.py`](../../packaging/tinta-icons.py); no third-party material.
Run `packaging/icons.sh` (python3 with cairosvg and Pillow) to rewrite every file here.
