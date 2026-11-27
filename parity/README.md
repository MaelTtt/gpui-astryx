# Parity with Astryx web

`cargo xtask parity <Component>` checks that a gpui-astryx component paints
what the Astryx React component paints, case by case, in every theme and mode.
It exits 0 only when every case matches.

```sh
cargo xtask parity Button                          # all 8 themes, light and dark
cargo xtask parity Badge --theme neutral --mode dark
```

Requirements: Node with pnpm (dependencies install on first run) and Chrome or
Chromium (found automatically, or set `$CHROME`).

## How it works

1. `parity/cases/<component>.json` lists cases: Astryx props, an optional
   `state` (`hover`, `pressed`, `focus`), and optional `children`: text, a
   nested component (`{"component", "props", "children"}`), or a list of
   them.
2. `tools/parity-web` renders each case with the pinned `@astryxdesign/*`
   packages in headless Chrome and walks the DOM into `web.json`.
3. `crates/parity` (`astryx-parity`) renders the same cases with gpui-astryx
   in a headless GPUI window and reads GPUI's painted scene into `gpui.json`.
   `crates/parity/src/cases.rs` maps web props to builders. A prop it does not
   map is an error, so a case never passes by dropping something.
4. The two captures are compared within the tolerances in
   `crates/parity/src/compare.rs`.

Both sides record the same things in CSS pixels, relative to the case's
top-left corner:

- `boxes`: rect, background (gradients flattened), per-side border widths and
  color, corner radii.
- `shadows`: the cast rect, radii, blur (as a CSS blur radius), color, inset.
- `ink`: one rect and color per glyph or icon, in reading order. A glyph's
  rect is the device pixels its outline covers at the screenshot scale, as
  GPUI's glyph sprites are. An icon's rect is what its shapes paint: geometry
  grown by half the stroke on the web, the filled outline of each painted
  path in GPUI.
- `fonts`: the font families each side drew the case's text with, and how
  many characters each. A case whose two sides used different fonts fails.
- `warnings`: paint the extractor cannot measure, such as pseudo-element
  content. A warning does not fail a case, but read it.

Output goes to `target/parity/<component>/`:

- `report.md`: every finding and note, per case.
- `summary.json`: the same, machine-readable.
- `<theme>-<mode>/web.json`, `gpui.json`: the captures.
- `<theme>-<mode>/<case>.png`: web, GPUI and a pixel diff side by side.

## Reading findings

A finding names the case, theme and mode, what differs, and both values:

```text
destructive neutral-light: box <button> background: web #FFC4BEFF, gpui #C9303AFF
```

Fix the component, not the tolerance. Notes record differences that are
accepted because no port could remove them:

- GPUI rounds text width up to a whole pixel, so text-sized boxes can be up
  to 1px wider.
- GPUI does not grow a shadow's radii with its spread; a shadow matches when
  it uses the element's radii.
- Chrome rounds a font's ascent and descent to whole pixels before it centers
  a line, so its baseline can sit up to a pixel from GPUI's. GPUI glyphs are
  moved onto Chrome's baseline before they are compared, and the note gives
  the largest move.

Captures are only comparable with the same fonts on both sides. The web side
uses whatever Chrome resolves on this machine; gpui-astryx resolves the same
stack the same way (`font_stack` in `theme.rs`). The `fonts` field of each case
records what each side used.
