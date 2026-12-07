# gpui-astryx

[Astryx](https://github.com/meta/astryx), Meta's open source design system, as
native [GPUI](https://gpui.rs) components for Rust desktop apps.

> Unofficial. Not affiliated with or endorsed by Meta. Astryx is MIT licensed
> by Meta Platforms, Inc.; see [NOTICE](NOTICE).

Every bundled Astryx theme (astryx, butter, chocolate, gothic, matcha,
neutral, stone, y2k) in light and dark, with values resolved by Astryx core's
own resolver, so colors, spacing, radii, type and shadows match the web.

```rust
use gpui_astryx::*;

struct Hello;

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .astryx_page(cx)
            .p_4()
            .gap_2()
            .child(Heading::new(1, "Hello"))
            .child(Button::new("go", "Let's go").variant(ButtonVariant::Primary))
    }
}

fn main() {
    gpui_astryx::application().run(|cx| {
        gpui_astryx::init(cx);
        gpui_astryx::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Hello))
            .expect("failed to open window");
    });
}
```

```toml
[dependencies]
gpui-astryx = { git = "https://github.com/maelttt/gpui-astryx" }
```

`gpui-astryx` is the only dependency an app needs: GPUI is re-exported at the
root through [GPUI Kit](https://gpui-kit.com), which pins a matching GPUI
snapshot.

## Gallery

```sh
cargo run                                   # every component, theme picker, mode switch
cargo run -- --theme matcha --mode dark
```

## Components

| Component | Astryx options |
| --- | --- |
| `Button` | primary, secondary, ghost, destructive; sm, md, lg; elevation; selected; icon-only; children; tooltip |
| `Text` | body, large, label, supporting, code, display 1-3; primary, secondary, disabled, accent, inherit; weight |
| `Heading` | levels 1-6 |
| `Badge` | neutral, info, success, warning, error, nine hues |
| `Kbd` | shortcut strings joined by `+`; mod, ctrl, alt, shift, meta (⌘ ⌃ ⌥ ⇧ on macOS, Ctrl, Alt, Shift, Win elsewhere); enter, backspace, tab, escape, arrows, plus; spelled-out accessible name ("Command + K") |
| `Card` | default, transparent, muted, ten hues; elevation; padding |
| `Divider` | horizontal, vertical; subtle, strong; label |
| `Switch` | controlled; sm, md; disabled; hidden label |
| `Checkbox` | controlled; checked, indeterminate; sm, md; disabled; hidden label |
| `RadioList` | controlled; options with descriptions; vertical, horizontal; sm, md; disabled group or option; group description; hidden label; one Tab stop, arrow keys select and skip disabled options |
| `SegmentedControl` | controlled; sm, md, lg; hug, fill; icons, icon-only segments; disabled group or segment; disabled message tooltip; one Tab stop, arrow keys select and skip disabled segments; the selection slides between segments (reduced motion moves it at once) |
| `TabList`, `Tab` | controlled; sm, md, lg; hug, fill; divider; icons, selected icons, end content, icon-only tabs; disabled tab; the underline and label color fade to the new tab; arrow keys, Home and End move between tabs; overflow scrolls (auto, scroll) with edge fades and an arrow over each overflowing edge that pages the strip (reduced motion pages at once), the selected or focused tab scrolled into view, or shows past the list (visible) |
| `ProgressBar` | value, max; accent, success, warning, error, neutral; value label with custom format; indeterminate (reduced motion pulses); disabled; hidden label; marks, each a Tab stop named by its label, which a tooltip shows; the fill eases to a new value (reduced motion moves it at once) |
| `TextInput` | controlled; placeholder; description; sm, md, lg; disabled, read-only; password (masked); optional, required marker; error, warning, success status with message; width; hidden label; label tooltip (an info button that previews on hover and pins on a press); focus and blur callbacks, autofocus; start icon; clear button ("Clear" tooltip, focus returns to the field); loading spinner; on Enter |
| `Popover` | controlled or uncontrolled; above, below, start, end; start, center, end alignment; at least the trigger's width, or a fixed width; padding; light dismiss; Escape closes; focus moves in and back; fades and slides in from the trigger's side as it opens (at once under reduced motion) |
| `Tooltip` | above, below, start, end (mirrored right to left); any element or text as trigger, text underlined; shows after a 200 ms hover or on keyboard focus, hides on Escape or a press; controlled; delay; one tooltip per window, moving between triggers at once |
| `TextArea` | controlled; rows; placeholder; description; sm, md, lg; disabled, read-only; character counter with max length (graphemes, over-limit warning); optional, required marker; error, warning, success status with message; width; hidden label; label tooltip; focus and blur callbacks, autofocus; start icon; loading spinner; a resize grip in the corner that drags the height (down to one row), drawn as Chrome draws it; Tab moves focus |
| `Spinner` | sm, md, lg, xl; default, subtle, on media, inherit (the surrounding text color); label below; every spinner turns in step, once per the theme's slow duration (three seconds under reduced motion); a progress indicator named "Loading" or by its label |

Pointer, keyboard (Tab, Enter, Space), focus and accessibility labels come
from `gpui-base`, GPUI Kit's unstyled layer. Astryx's focus outline is drawn
only for keyboard focus, like `:focus-visible`.

## Theming

```rust
use gpui_astryx::{Theme, tokens::{Mode, themes}};

Theme::set_theme(&themes::NEUTRAL, cx); // keeps the mode
Theme::set_mode(Mode::Dark, cx);        // stops following the system
Theme::follow_system(cx);               // follow light/dark again
let t = cx.tokens();                    // typed tokens: t.color.accent, t.space.s4, ...
```

The default follows the system appearance; `gpui_astryx::open_window` keeps
it in sync. Changes also reach GPUI Kit's base theme, so scrollbars and other
foundation pieces match.

Themes also restyle single components (Astryx's `theme.components`): a
square Button in y2k, its own Badge and Card hues, a heading font. These rules
are exported with the tokens (`Tokens::component`) and each component applies
its own. The Rust crate carries the rules of ported components only;
`data/tokens.json` keeps every theme's full set. A rule that sets color
tokens, such as a Card's ink colors, applies to everything inside that
component. Each theme's status icons (core's solid icons, Lucide's outlines in
the published themes) are exported the same way, as path data in each tokens
theme's `icons`.

Every component matches Astryx web in all eight themes, light and dark, by
`cargo xtask parity`, which compares what each side paints and their
screenshots and runs in CI (see [parity/README.md](parity/README.md)).

Font stacks resolve like a browser: the first installed family in the theme's
CSS stack wins, and CSS generics (`system-ui`, `monospace`, `serif`) expand to
the platform's usual families. On Linux, `monospace` follows fontconfig, as
Chrome does. After adding fonts with
`cx.text_system().add_fonts`, call `Theme::refresh_fonts(cx)`.

## Layout

| Path | What |
| --- | --- |
| `crates/astryx-tokens` | `no_std`, zero-dependency typed tokens for every theme and mode, usable without GPUI |
| `crates/gpui-astryx` | the theme global and components |
| `crates/gallery` | the showcase app (`cargo run`) |
| `tools` | the Node tools, one pnpm workspace with one lockfile; the pinned `@astryxdesign/*` versions are its catalog (`pnpm-workspace.yaml`) |
| `tools/token-export` | Node exporter: Astryx core's resolver |
| `crates/parity` | the parity check against Astryx web, and `gallery-shot` (headless gallery screenshots) |
| `parity` | parity cases and `contracts.json`, Astryx's documented props per component |
| `tools/parity-web` | the web side of the parity check: headless Chrome and the DOM walker |
| `xtask` | `cargo xtask tokens` (Rust codegen), `export-tokens` (Node + codegen), `parity`, `shot`, `astryx` |

### Updating Astryx

1. Bump the `@astryxdesign/*` versions in the catalog in
   `tools/pnpm-workspace.yaml` and run `pnpm install` in `tools`.
2. Run `cargo xtask export-tokens`, review the diff of
   `crates/astryx-tokens/data/tokens.json` and `parity/contracts.json`, and
   commit them with the generated Rust.
3. Run `cargo test --workspace` (the contract test lists option values
   Astryx added) and `cargo xtask parity all`.

CI fails when the committed tokens, contracts or generated Rust drift from
the pinned packages.

## Known gaps

- GPUI's Linux text system does not apply a variable font's weight axis, so
  stacks prefer families that ship static faces. With only a variable family
  installed, every weight draws as regular.
- GPUI has no group opacity. A disabled Button's label blends with the
  faded fill under it, so it shows half the contrast it has on Astryx web.
  A disabled Switch's thumb, checkbox's checkmark and radio's dot paint
  opaque in the color Astryx's faded control shows, worked out over the
  surface under the control (the page, a `Card` or a `Popover`); over
  anything else, such as an image, they keep that surface's tone.
- GPUI cannot transform an element, so a pressed `Button` does not shrink
  to 98% as on Astryx web; it looks as Astryx's does under reduced motion
  (the pressed overlay alone). Its parity cases press it with reduced motion.
- `SegmentedControl` has no "← → to navigate" hint (Astryx shows it in a
  top-layer popover), and a disabled group leaves the tab order (Astryx web
  keeps its selected segment focusable), so its `disabled_message` tooltip
  shows on hover only. Touch drags and their spring are not ported.
- `Kbd`'s accessible name and labels are English only. GPUI has no
  `aria-hidden`, so a screen reader may also reach the key caps' text
  inside the named element, which Astryx web hides. A key whose glyph the body font lacks (⌫ ⇥ ↵)
  falls back to another font as in Chrome, but parity only moves GPUI's
  baseline onto Chrome's for a case drawn with one font, so each parity case
  holds keys of one font. The arrow keys have no parity case:
  Chrome spreads an arrow's one-pixel shaft over two device rows and GPUI
  snaps it to one, which moves the measured ink bounds by up to 5px.
- `TabList`'s overflow menu (`TabMenu`) is not ported. GPUI cannot mask
  an element, so the edge fades are painted over the tabs in the color of
  the surface beneath: the page, a `Card` or a `Popover`. Over anything
  else (an image, a gradient) a fade shows as a band of that color. The
  scroll arrows take pointer presses only, as on the web, and do not
  mirror for right-to-left layouts. Full-bleed lists (`isFullBleed`),
  link tabs (`href`), the panel link (`panelId`), the navigation role and
  the "← → to navigate" hint are not ported either. A tab is disabled with
  `Tab::disabled`, which Astryx web has only as `aria-disabled`.
- `Banner` is controlled: a dismissed banner stays until the caller stops
  rendering it, and focus does not return to where it came from as on
  Astryx web. The labels and tooltips of the dismiss and expand buttons are
  English only. Edge compensation pulls in a ghost `Button` passed as
  `end_content` directly, not one wrapped in another element.
- GPUI does not apply a font's kerning between a space and the letter after
  it (Liberation Sans Bold kerns "A" and a space by -0.5px), so text after
  such a pair sits up to a pixel right of Chrome's; parity cases avoid those
  pairs. The trailing-space wrap described under `TextArea` below affects
  every wrapping text, `Banner`'s included.
- `Popover` places itself with GPUI Kit's popup anchors, which have no
  corner beside the trigger: `start` and `end` placements are always
  centered on the trigger (Astryx lines them up by `alignment`, `start` by
  default), and the parity mapping rejects other alignments there. There
  is no bottom-sheet presentation, and the entrance does not scale up
  from 95% as Astryx's does (GPUI cannot scale an element); it fades each
  painted piece on its own (see group opacity above) and has no exit
  motion, as on Astryx web with a mouse. There is no
  accessible label (`label`, `role`, `isModal`), no hidden close button
  for screen readers, and no separate anchor (`anchorRef`); Escape always
  closes it (`hasEscapeDismiss`), opening always moves focus into it
  (`hasAutoFocus`), and `isEnabled` is not ported.
- `List` has no reordering (`reorderable`), layout animation
  (`animatedLayout`), swipe actions (`swipe`), nested-control ownership
  (`interactiveRef`) or item keys, and link rows open with the platform, so
  `target` and `rel` are not ported. A disabled button or link row leaves the
  tab order, where Astryx web keeps it reachable with `aria-disabled`, and
  the header is not tied to the list for screen readers (`aria-labelledby`).
  GPUI trims trailing spaces and punctuation before a truncation ellipsis
  where Chrome keeps them, so a cut label can end a character earlier than
  on Astryx web; the `truncate` parity case cuts mid-word.
- `TextInput` has no disabled message, or detached and tooltip status
  variants, and does not join an `InputGroup`. Its busy state is not
  announced to screen readers (Astryx's live-region announcement), and the
  value is not shown optimistically while a `changeAction` runs.
  Touch-keyboard and autofill hints (`inputMode`, `enterKeyHint`,
  `autoCapitalize`, `autoComplete`, autocorrect, spellcheck) have no GPUI
  counterpart.
- `TextArea` has the same gaps as `TextInput`. Its resize grip has no
  keyboard or accessibility counterpart (neither has Chrome's), and the
  height it sets is kept per field for as long as the field is shown, not
  reported. A word that fills a line exactly, followed by a space, wraps
  to the next line in GPUI, where CSS lets the space hang past the edge. The counter groups digits English-style
  (`2,000`) in every locale. `htmlMaxLength`, paste and spellcheck are
  not ported.

### Coverage

<!-- coverage: generated by the readme_coverage_is_current test in crates/parity; refresh with UPDATE_README=1 cargo test -p astryx-parity readme_coverage -->
23 of 205 Astryx components are ported. For each, the Astryx props its
parity cases can set, and its other documented props, which are either not
ported (see above) or ported without a parity mapping yet:

| Component | Checked by parity | Other Astryx props |
| --- | --- | --- |
| `Button` | `label`, `variant`, `size`, `elevation`, `isDisabled`, `icon`, `isIconOnly`, `tooltip` | `type`, `name`, `value`, `form`, `isLoading`, `isInterruptible`, `width`, `children`, `endContent`, `onClick`, `clickAction`, `href`, `as`, `ref`, `target`, `rel` |
| `Badge` | `variant`, `label` | `icon` |
| `Kbd` | `keys` | `xstyle`, `className`, `style`, `ref` |
| `Banner` | `status`, `title`, `description`, `icon`, `isDismissable`, `dismissLabel`, `endContent`, `container`, `elevation`, `children`, `collapsible` | `onDismiss`, `xstyle` |
| `Card` | `width`, `children`, `variant`, `elevation` | `height`, `maxWidth`, `minHeight`, `padding` |
| `Text` | `type`, `children`, `color`, `display` | `size`, `weight`, `as`, `maxLines`, `hasTruncateTooltip`, `wordBreak`, `textWrap`, `justify`, `hasCapsize`, `hasStrikethrough`, `hasTabularNumbers`, `id`, `xstyle` |
| `Heading` | `level`, `children` | `type`, `weight`, `accessibilityLevel`, `color`, `display`, `maxLines`, `hasTruncateTooltip`, `wordBreak`, `textWrap`, `justify`, `hasCapsize`, `hasStrikethrough`, `id`, `xstyle`, `className`, `style`, `ref` |
| `Switch` | `label`, `value`, `isLabelHidden`, `isDisabled`, `size` | `ref`, `onChange`, `changeAction`, `isLoading`, `description`, `htmlName`, `disabledMessage`, `isOptional`, `isRequired`, `status`, `onFocus`, `onBlur`, `labelIcon`, `labelTooltip`, `labelPosition`, `labelSpacing`, `width` |
| `CheckboxInput` | `label`, `isLabelHidden`, `value`, `isDisabled`, `size` | `ref`, `description`, `onChange`, `changeAction`, `isLoading`, `htmlName`, `disabledMessage`, `isReadOnly`, `isOptional`, `isRequired`, `onFocus`, `onBlur`, `labelIcon`, `status`, `width` |
| `Divider` | `orientation`, `label`, `variant` | `isFullBleed`, `xstyle` |
| `RadioList` | `label`, `value`, `children`, `isLabelHidden`, `description`, `orientation`, `isDisabled`, `size` | `onChange`, `htmlName`, `disabledMessage`, `isRequired`, `isOptional`, `status`, `labelTooltip`, `width`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `ProgressBar` | `label`, `value`, `max`, `isLabelHidden`, `hasValueLabel`, `variant`, `isIndeterminate`, `marks`, `isDisabled` | `formatValueLabel`, `xstyle` |
| `SegmentedControl` | `value`, `label`, `size`, `layout`, `isDisabled`, `disabledMessage`, `children` | `onChange`, `xstyle` |
| `TabList` | `value`, `size`, `layout`, `hasDivider`, `overflow`, `children` | `onChange`, `isFullBleed`, `role`, `xstyle` |
| `List` | `children`, `density`, `hasDividers`, `edge`, `header`, `listStyle`, `start` | `animatedLayout`, `reorderable`, `edgeCompensation`, `xstyle` |
| `TextInput` | `type`, `label`, `value`, `size`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `isReadOnly`, `isLoading`, `placeholder`, `labelTooltip`, `startIcon`, `status`, `hasClear`, `width` | `onChange`, `changeAction`, `onEnter`, `onKeyDown`, `disabledMessage`, `statusVariant`, `hasAutoFocus`, `htmlName`, `autoComplete`, `enterKeyHint`, `inputMode`, `autoCapitalize`, `hasAutoCorrect`, `hasSpellCheck`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `TextArea` | `label`, `value`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `isReadOnly`, `isLoading`, `placeholder`, `rows`, `maxLength`, `status`, `labelTooltip`, `startIcon`, `size`, `width` | `ref`, `onChange`, `changeAction`, `disabledMessage`, `htmlMaxLength`, `statusVariant`, `hasSpellCheck`, `hasAutoFocus`, `onPaste`, `htmlName`, `onFocus`, `onBlur`, `autoComplete`, `enterKeyHint`, `inputMode`, `autoCapitalize`, `hasAutoCorrect`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `Popover` | `children`, `content`, `placement`, `alignment`, `isOpen`, `width` | `anchorRef`, `onOpenChange`, `isEnabled`, `padding`, `label`, `role`, `isModal`, `hasCloseButton`, `closeButtonLabel`, `hasAutoFocus`, `hasLightDismiss`, `hasEscapeDismiss`, `presentation`, `xstyle` |
| `Tooltip` | `children`, `content`, `placement`, `alignment`, `hasHoverIndication`, `isOpen` | `anchorRef`, `delay`, `hideDelay`, `focusTrigger`, `touchTrigger`, `isEnabled`, `onOpenChange`, `isDefaultOpen` |
| `Spinner` | `size`, `shade`, `label`, `aria-label` | `xstyle` |
| `RadioListItem` | `label`, `value`, `description`, `isDisabled` | `aria-label`, `align`, `startContent`, `endContent` |
| `SegmentedControlItem` | `value`, `label`, `isLabelHidden`, `isDisabled` | `icon` |
| `Tab` | `value`, `label` | `isLabelHidden`, `href`, `panelId`, `as`, `icon`, `selectedIcon`, `endContent`, `xstyle` |
| `ListItem` | `label`, `description`, `startContent`, `endContent`, `href`, `align`, `isDisabled`, `isSelected` | `onClick`, `interactiveRef`, `target`, `rel`, `itemKey`, `swipe`, `swipeActions`, `swipeBehavior` |
<!-- coverage end -->

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Astryx-derived material is MIT,
© Meta Platforms, Inc.; see [NOTICE](NOTICE).
