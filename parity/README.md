# Parity with Astryx web

`cargo xtask parity <Component>` checks that a gpui-astryx component paints
what the Astryx React component paints, case by case, in every theme and mode.
It exits 0 only when every case matches.

```sh
cargo xtask parity Button                          # all 8 themes, light and dark
cargo xtask parity Badge --theme neutral --mode dark
cargo xtask parity all                             # every file in parity/cases
```

Requirements: Node with pnpm (dependencies install on first run). The web side
runs a pinned Chrome for Testing build (`CHROME_BUILD` in
`tools/parity-web/run.mjs`), downloaded into `target/parity-chrome` on first
use. Setting `$CHROME` to another binary overrides it, for debugging only:
layout rounding and text rasterization change between Chrome releases.

GPUI renders on any Vulkan or OpenGL adapter, including a software one: CI
runs the whole check on lavapipe (`mesa-vulkan-drivers`) with no GPU.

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
   `crates/parity/src/compare.rs`, and so are the two screenshots (below).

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
- `<theme>-<mode>/web-<n>.png`, `gpui-<n>.png`: each case's screenshots.
- `<theme>-<mode>/diff-<n>.png`: web, GPUI and the pixel diff side by side.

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
- GPUI fades each quad on its own where CSS `opacity` fades a group. A
  faded box with a border paints the border already blended over its fill
  (the web side records the box's `opacity` so the two can be compared).

## Screenshots

The structural records above miss what is only visible in the composited
result: paint order, the shape of a path inside its bounds, group opacity. So
each case's screenshots are compared too, at 2 device pixels per CSS pixel:

- A pixel differs when no pixel within one device pixel of it in the other
  screenshot is within 32 per channel. Edges a renderer antialiases a little
  differently do not count; a box half a CSS pixel off does.
- Text is left to the glyph checks: the two renderers rasterize the same
  glyph differently, so each glyph's area (from the web glyph ink and the
  GPUI ink paired with it, grown by a CSS pixel) is skipped. It shows gray in
  the diff image.
- Where a note accepts GPUI's text width rounding, the sideways allowance is
  a whole CSS pixel.
- A case passes with up to 100 differing pixels: what Chrome and GPUI
  antialias differently along curved edges stays well under that.

Each case starts on a whole pixel on both sides (the harness rounds each
case's slot up to a whole pixel), because both renderers snap paint to the
pixel grid by page position.

A case whose difference is a known limit declares it, as WPT reftests do,
with a `fuzzy` allowance and the reason. The report lists the reason
whenever the case relies on it:

```json
{"name": "disabled-on", "props": {"isDisabled": true, "value": true},
 "fuzzy": {"pixels": 1300, "reason": "GPUI has no group opacity: ..."}}
```

Captures are only comparable with the same fonts on both sides. The web side
uses whatever Chrome resolves on this machine; gpui-astryx resolves the same
stack the same way (`font_stack` in `theme.rs`). The `fonts` field of each case
records what each side used. Text a component draws that the case's props do
not spell out (a formatted value, say) goes in the case's `texts` list so its
font is recorded too:

```json
{"name": "label-hidden-value", "props": {"label": "Hidden", "value": 55,
 "isLabelHidden": true, "hasValueLabel": true}, "texts": ["55%"]}
```

Both sides report a box cut down to what an ancestor's overflow clip lets
show, so a fill slid partly out of its track compares by its visible part.
