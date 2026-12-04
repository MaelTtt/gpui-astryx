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
| `Button` | primary, secondary, ghost, destructive; sm, md, lg; elevation; selected; loading; icon, icon-only; tooltip; link; children |
| `IconButton` | primary, secondary, ghost, destructive; sm, md, lg; elevation; selected; loading; label as accessible name; tooltip; link |
| `Spinner` | sm, md, lg, xl; default, on media, subtle, inherit shades; visible or accessible-only label |
| `Text` | body, large, label, supporting, code, display 1-3; primary, secondary, disabled, accent, inherit; weight |
| `Heading` | levels 1-6 |
| `Badge` | neutral, info, success, warning, error, nine hues |
| `Kbd` | shortcut strings joined by `+`; mod, ctrl, alt, shift, meta (⌘ ⌃ ⌥ ⇧ on macOS, Ctrl, Alt, Shift, Win elsewhere); enter, backspace, tab, escape, arrows, plus |
| `Avatar`, `AvatarStatusDot` | xsm, sm, md, lg, xl or pixel sizes; circle, rounded, square; image with fallback image, initials from the name or a person icon; success, neutral, error status dot with icon and label, sized to the avatar; name tooltip; link; click |
| `AvatarGroup`, `AvatarGroupOverflow` | overlapping avatars in a surface ring, the group's size and shape winning over each avatar's; "+N" count growing into a pill, custom content, clickable; arrow keys between clickable faces |
| `Card` | default, transparent, muted, ten hues; elevation; padding |
| `Layout`, `LayoutHeader`, `LayoutContent`, `LayoutFooter`, `LayoutPanel` | header, start panel, content, end panel, footer; fill or auto height; regions inset by the enclosing `Card` or `Dialog`'s padding, reaching its edges; dividers, per region or by default; content width; padding, header's bottom padding; panel width; scrolling content and panels |
| `Divider` | horizontal, vertical; subtle, strong; label |
| `Switch` | controlled; sm, md; disabled; hidden label |
| `Checkbox` | controlled; checked, indeterminate; sm, md; disabled; hidden label |
| `RadioList` | controlled; options with descriptions; vertical, horizontal; sm, md; disabled group or option; group description; hidden label |
| `SegmentedControl` | controlled; sm, md, lg; hug, fill; icons, icon-only segments; disabled group or segment; the selection slides between segments (reduced motion moves it at once) |
| `TabList`, `Tab` | controlled; sm, md, lg; hug, fill; divider; icons, selected icons, end content, icon-only tabs; disabled tab; the underline and label color fade to the new tab; arrow keys, Home and End move between tabs; tabs that do not fit scroll, with faded edges and arrows that page smoothly, and the selected or focused tab scrolls into view; full bleed in a `Card` |
| `ProgressBar` | value, max; accent, success, warning, error, neutral; value label with custom format; indeterminate (reduced motion pulses); disabled; hidden label; marks colored by what they sit on, which take Tab focus and show their label in a tooltip |
| `TextInput` | controlled; placeholder; description; sm, md, lg; disabled, read-only; password (masked); optional, required marker; error, warning, success status with message; width; hidden label; on Enter; autofocus; touch-keyboard Enter hint, capitalization, autocorrect |
| `Popover` | controlled or uncontrolled; above, below, start, end; start, center, end alignment; at least the trigger's width, or a fixed width; padding; light dismiss; Escape closes; focus moves in and back |
| `Tooltip` | controlled or uncontrolled; above, below, start, end; start, center, end alignment; flips and stays inside the window; show and hide delays; opens on hover and keyboard focus, hides on press and Escape; disabled; text triggers with a dashed underline |
| `Dialog`, `DialogHeader` | controlled; standard, fullscreen; required, form, info purposes (what may dismiss it); width, max height; header with subtitle, start and end content, close button, divider; composes with `Layout` (header, scrolling content, footer); slides in from the control that opened it; focus moves in, is trapped and comes back |
| `DropdownMenu` | controlled or uncontrolled; a `Button` or any trigger, with or without a chevron; items with icons, descriptions, end content, links, destructive and disabled; checkbox items; radio groups; titled groups; dividers; sm, md, lg from the trigger; menu width, max height; above, below, start, end; start, center, end alignment; arrow keys, Home, End and typeahead move between rows, hover follows the pointer; Enter, Space or a click activates; Escape and Tab close and focus goes back to the trigger |
| `Selector`, `SelectorOption` | controlled; input, secondary and ghost triggers; sm, md, lg; sections, dividers, disabled options, descriptions (stacked or inline), icons and end content; check mark at start or end; live search filtering; clear button and Backspace/Delete clear; loading spinner; optional, required, description and hidden label; attached, detached and tooltip validation status; arrow keys, Home, End, PageUp, PageDown and typeahead while open or closed |
| `TextArea` | controlled; rows; placeholder; description; sm, md, lg; disabled, read-only; character counter with max length (graphemes, over-limit warning); optional, required marker; error, warning, success status with message; width; hidden label; Tab moves focus; autofocus; focus, blur and paste callbacks; touch-keyboard Enter hint, capitalization, autocorrect |
| `Table`, `TableHeader`, `TableBody`, `TableFooter`, `TableRow`, `TableCell`, `TableHeaderCell` | data-driven (`columns` + `rows`) and children modes; compact, balanced, spacious density; rows, columns, grid, none dividers; zebra striping; row hover; pixel and proportional column widths with `min_width`; start, center, end alignment; middle, top, bottom vertical alignment; wrap and truncate overflow; default, custom and hidden empty states; sortable headers with single and Shift multi-sort; row selection checkboxes with select-all indeterminate; expandable detail panels; row status indicators; full bleed inside a `Card` |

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

## Localization

Built-in text, such as a banner's Expand and Dismiss, a field's Optional
marker, a key's Ctrl and a text area's counter, uses Astryx's message keys
and its English, exported from Astryx's `locales/en.json` with the tokens.
An app translates it with a translator that answers the keys it knows; the
rest stay in English:

```rust
gpui_astryx::i18n::set_translator(cx, |message, _| match message.key {
    "@astryx.banner.expand" => Some("Développer".into()),
    "@astryx.banner.collapse" => Some("Réduire".into()),
    _ => None,
});
```

A message's `args` hold the values its pattern names, and
`message.english_pattern()` gives Astryx's ICU MessageFormat pattern.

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

- GPUI's Linux text system (cosmic-text) picks the installed face nearest
  the requested weight and never sets a variable font's weight axis, so
  stacks prefer families that ship static faces. With only a variable family
  installed, every weight draws as the face's default, usually regular.
- GPUI has no group opacity: it fades each primitive on its own, where
  Astryx fades a disabled control as one group. Components paint what the
  faded group shows instead (a thumb, checkmark, dot or label over its fill
  is painted opaque, mixed with the color behind the control), which is
  exact when that color is the page or an enclosing Card's background. Over
  anything else, such as an image or a translucent panel, the tone is off.
  Elements a component cannot recolor still fade on their own: a disabled
  Button's extra children, a disabled SegmentedControl's icons and a
  disabled List row's end content (a Badge's label there shows less
  contrast than on Astryx web).
- GPUI cannot transform an element, so a pressed `Button` does not shrink
  to 98% as on Astryx web; it looks as Astryx's does under reduced motion
  (the pressed overlay alone). Its parity cases press it with reduced motion.
- `Button`'s loading state is set by the app (`loading`); Astryx's
  `clickAction` and `isInterruptible`, which load around an async action,
  are not ported. It has no form props (`type`, `name`, `value`, `form`) and
  no tooltip showing a cut label on keyboard focus. With an `href` it opens
  the link with the platform, so `target`, `rel` and `as` are not ported.
  Its `tooltip` does not describe it to screen readers, for the reason
  given under `Tooltip`.
- `RadioList` makes every enabled option a Tab stop. Astryx web gives the
  group one Tab stop and moves between options with the arrow keys;
  gpui-base's `RadioGroup` and `ToggleGroup` only set the group's role and
  orientation, and none of its primitives moves focus or selection within
  a radio group or toggle group with the arrow keys.
- `SegmentedControl` has the same Tab-stop gap as `RadioList`, so it has no
  arrow-key selection and no "← → to navigate" hint, and a disabled group
  leaves the tab order (Astryx web keeps its selected segment focusable). The
  selection slides for pointer and keyboard changes; touch drags and their
  spring, and the disabled message tooltip, are not ported.
- `Kbd` reaches screen readers ("Command + K", spelled out as on Astryx
  web) only when given an `id`: GPUI leaves elements without one out of its
  accessibility tree, and two identical shortcuts side by side would share a
  derived one, which GPUI rejects. A key whose glyph the body font lacks (⌫ ⇥ ↵)
  falls back to another font as in Chrome, but parity only moves GPUI's
  baseline onto Chrome's for a case drawn with one font, so each parity case
  holds keys of one font. The arrow keys have no parity case:
  Chrome spreads an arrow's one-pixel shaft over two device rows and GPUI
  snaps it to one, which moves the measured ink bounds by up to 5px.
- `TabList` paints its scrolled edges' fades over the tabs in what lies
  behind the list, since GPUI has no masks: over a backdrop that is not one
  flat color (an image, a gradient) the fade shows as a band of the
  nearest flat color. The arrows show whenever an edge is scrolled past;
  Astryx shows them only to a hovering pointer (`@media (hover: hover)`),
  which GPUI cannot query. Link tabs (`href`) and the navigation pattern
  (`role="navigation"`) are not ported: gpui-base's `Tab` sets its
  accessibility role itself, after the caller's, so a tab cannot become a
  link. The overflow menu (`TabMenu`), the panel link (`panelId`) and the
  "← → to navigate" hint are not ported either. A tab is disabled with
  `Tab::disabled`, which Astryx web has only as `aria-disabled`.
- `Banner`'s edge compensation pulls in a ghost `Button` passed as
  `end_content` directly, not one wrapped in another element.
- GPUI does not apply a font's kerning between a space and the letter after
  it (Liberation Sans Bold kerns "A" and a space by -0.5px), so text after
  such a pair sits up to a pixel right of Chrome's; parity cases avoid those
  pairs. The trailing-space wrap described under `TextArea` below affects
  every wrapping text, `Banner`'s included.
- `Popover` is placed by GPUI Kit's `Popover`, which takes only a corner
  anchor: it pins one corner or edge midpoint of the surface to the matching
  point of the trigger, then clamps the surface into the window with a fixed
  8px margin and never flips. (gpui-base's side positioning, which aligns
  beside a trigger and flips, serves its tooltips; `Popover` does not take
  it.) So `start` and `end` placements are always centered on the trigger
  (Astryx lines them up by `alignment`, `start` by default), and the
  parity mapping rejects other alignments there. Near a window edge it
  slides to stay 8px inside instead of flipping to the other side of the
  trigger and keeping Astryx's `--spacing-4` gutter, and a popover taller
  than the window is not capped to it. A fixed width keeps the
  gutter. It fades and slides in as Astryx's does, but does not grow from
  95% (GPUI cannot scale an element). There is no bottom-sheet
  presentation and no separate anchor (`anchorRef`). GPUI Kit's popover
  gives its content the dialog role itself and takes no label for it, so
  `label` and `role` are not ported, and GPUI's accessibility tree has no
  modal marker (`isModal`). Escape always
  closes it (`hasEscapeDismiss`), opening always moves focus into it
  (`hasAutoFocus`), and `isEnabled` is not ported.
- `DropdownMenu`'s surface is placed as `Popover`'s, with the same gaps
  near a window edge, and fades and slides in as it does. There are no
  submenus yet, no bottom-sheet presentation (`presentation`), no `items`
  data array (rows are passed as children), no menu header or footer, and
  no trigger click callback (`onClick`). Disabled rows stay reachable by
  arrow keys and typeahead, as Astryx's do.
- `Selector`'s popup is placed as `Popover`'s (defaulting below the trigger
  rather than overlaying the selected option over it) with no bottom-sheet
  presentation (`presentation`). `changeAction`, `renderOption`,
  `renderValue`, `labelTooltip`, `disabledMessage`, `htmlName`, and
  `InputGroup` integration are not ported, and `start_icon` takes an
  element rather than a semantic icon name.
- `Dialog` slides in from the control that opened it, as Astryx's does,
  but does not grow from 95% (GPUI cannot scale an element). GPUI reports
  no element's bounds, so the opener's place is known when it is a
  focused `Button`, which records its own; another opener counts as the
  pointer's position, or, opened from the keyboard, the dialog rises from
  below as Astryx's does without a trigger. `position`, `padding` and
  `isInline` are not ported. The dialog does not see the title of a
  `DialogHeader` it holds inside a `Layout` (Astryx links them through
  `aria-labelledby`, and GPUI has no relations), so `aria_label` names it.
- `Layout` has no resizable panels (`LayoutPanel`'s `resizable`, which
  needs Astryx's `ResizeHandle`), and its content and panels are not named
  scroll regions for screen readers (`label`, `role`). Its `padding`
  and the regions' are in pixels; parity checks only the spacing scale's
  step 0 of them, the one step a case can give without the theme.
- `Tooltip` fades and slides in as Astryx's does, but does not grow from
  95% (GPUI cannot scale an element). It does not describe its trigger to
  screen readers (`aria-describedby`): GPUI's accessibility tree has no
  relations between nodes, and the trigger is the app's element, whose node a
  wrapper cannot add a description to. Like Astryx's, it opens on keyboard
  (focus-visible) focus, not on focus from a click; but it opens for focus
  anywhere inside the trigger, which is Astryx's `focusTrigger="always"`:
  the `auto` and `never` choices are not ported. It has no touch behavior
  (`touchTrigger`) or separate anchor (`anchorRef`).
  A text trigger's dashed underline follows Chrome's dash pattern and
  antialiasing on Linux.
- `List` has no reordering (`reorderable`), layout animation
  (`animatedLayout`), swipe actions (`swipe`), nested-control ownership
  (`interactiveRef`) or item keys, and link rows open with the platform, so
  `target` and `rel` are not ported. A disabled button or link row leaves the
  tab order, where Astryx web keeps it reachable with `aria-disabled`. A text
  header names the list for screen readers; GPUI has no relations, so it is
  copied as the list's label rather than referenced (`aria-labelledby`), and
  a header built from other elements names nothing.
  A cut label keeps the spaces and punctuation before its ellipsis, as
  Chrome does; GPUI's own truncation drops them, so List and
  SegmentedControl draw their own.
- `ProgressBar` marks keep Astryx's default 2 by 8 pixel tick: no bundled
  theme sizes the `progress-bar-mark` target, so none is exported to read.
  The tooltip a focused mark shows has no parity case of its own; it is
  the ported `Tooltip`, which has its own.
- Astryx's translations (its `locales` catalogs in 31 languages) are not
  bundled: an app brings its own through `i18n::set_translator`, and
  Astryx's English applies English plural and digit-group rules.
- `TextInput` has no start icon, clear button, loading spinner, label
  tooltip, disabled message, or detached and tooltip status variants, and
  does not join an `InputGroup`. It passes `enterKeyHint`,
  `autoCapitalize` and `hasAutoCorrect` to a touch keyboard, but GPUI
  asks for no keyboard layout (`inputMode`), knows no autofill
  (`autoComplete`), and ties spellcheck to autocorrect (`hasSpellCheck`).
  Unset, GPUI Kit turns capitalization and autocorrect off, where a browser
  keeps its own defaults.
- `TextArea` has the same gaps as `TextInput`, and no resize grip
  (Astryx web lets users drag its height). A word that fills a line exactly,
  followed by a space, wraps to the next line in GPUI, where CSS lets the
  space hang past the edge. `on_paste` reports the pasted text but cannot
  stop the paste. `htmlMaxLength` is not ported: GPUI Kit's multi-line
  state has no length cap or edit validator, and refusing an edit after the
  fact would move the caret.
- `Avatar` draws `src` and `fallback_src` with GPUI's image element, falling
  back to the initials or icon while an image loads or when it fails; parity
  does not compare image pixels, so its cases cover initials, the icon, the
  status dot and shapes. A link avatar opens with the platform, so `as`,
  `target` and `rel` are not ported, and its tooltip does not describe it
  to screen readers, for the reason given under `Tooltip`. Parity gives the
  status dot's icon a `Spinner`: a text glyph there sits up to 1.5px above
  Chrome's in the themes on Liberation Sans, from the same font metric
  rounding as other text.
- `AvatarGroup` moves focus between clickable faces with GPUI Kit's
  `Toolbar`: the arrow keys wrap through them as in Astryx, but each
  clickable face (and a clickable overflow) is its own Tab stop where
  Astryx's group is one Tab stop with roving focus, Home and End do not
  jump to the ends, and such a group announces itself as a toolbar rather
  than a group. Astryx's keyboard hint is the toolbar's accessible
  description.
- `Table` implements data-driven and children modes, sorting (single and
  multi-sort), selection, row expansion and row status directly as builder
  options rather than Astryx's React hook plugin registry. Windowed
  virtualization (`useTableRowsVirtualization`,
  `useTableColumnsVirtualization`), sticky columns, column resizing, column
  settings, pagination, infinite scroll, filtering, grouped rows, tree data,
  `TableSelectionToolbar` and cell `contextMenuActions` are not ported.
  Children-mode tables approximate CSS `table-layout: auto` by measuring
  shaped text widths.

### Coverage

<!-- coverage: generated by the readme_coverage_is_current test in crates/parity; refresh with UPDATE_README=1 cargo test -p astryx-parity readme_coverage -->
57 of 205 Astryx components are ported. For each, the Astryx props its
parity cases can set, and its other documented props, which are either not
ported (see above) or ported without a parity mapping yet:

| Component | Checked by parity | Other Astryx props |
| --- | --- | --- |
| `Button` | `label`, `variant`, `size`, `elevation`, `isLoading`, `isDisabled`, `icon`, `isIconOnly`, `tooltip`, `href` | `type`, `name`, `value`, `form`, `isInterruptible`, `width`, `children`, `endContent`, `onClick`, `clickAction`, `as`, `ref`, `target`, `rel` |
| `IconButton` | `label`, `icon`, `variant`, `size`, `elevation`, `isLoading`, `isDisabled`, `tooltip`, `href` | `onClick`, `clickAction`, `isInterruptible`, `width`, `type`, `name`, `value`, `form`, `as`, `target`, `rel` |
| `Badge` | `variant`, `label` | `icon` |
| `Kbd` | `keys` | `xstyle`, `className`, `style`, `ref` |
| `Avatar` | `name`, `alt`, `size`, `shape`, `status`, `tooltip`, `href`, `onClick` | `src`, `fallbackSrc`, `as`, `target`, `rel` |
| `AvatarGroup` | `children`, `size`, `shape` | `ref`, `xstyle`, `data-testid` |
| `AvatarGroupOverflow` | `count`, `children`, `onClick` | `ref`, `xstyle` |
| `Banner` | `status`, `title`, `description`, `icon`, `isDismissable`, `dismissLabel`, `endContent`, `container`, `elevation`, `children`, `collapsible` | `onDismiss`, `xstyle` |
| `Card` | `width`, `children`, `variant`, `elevation` | `height`, `maxWidth`, `minHeight`, `padding` |
| `Text` | `type`, `children`, `color`, `display` | `size`, `weight`, `as`, `maxLines`, `hasTruncateTooltip`, `wordBreak`, `textWrap`, `justify`, `hasCapsize`, `hasStrikethrough`, `hasTabularNumbers`, `id`, `xstyle` |
| `Heading` | `level`, `children` | `type`, `weight`, `accessibilityLevel`, `color`, `display`, `maxLines`, `hasTruncateTooltip`, `wordBreak`, `textWrap`, `justify`, `hasCapsize`, `hasStrikethrough`, `id`, `xstyle`, `className`, `style`, `ref` |
| `Switch` | `label`, `value`, `isLabelHidden`, `isDisabled`, `size` | `ref`, `onChange`, `changeAction`, `isLoading`, `description`, `htmlName`, `disabledMessage`, `isOptional`, `isRequired`, `status`, `onFocus`, `onBlur`, `labelIcon`, `labelTooltip`, `labelPosition`, `labelSpacing`, `width` |
| `CheckboxInput` | `label`, `isLabelHidden`, `value`, `isDisabled`, `size` | `ref`, `description`, `onChange`, `changeAction`, `isLoading`, `htmlName`, `disabledMessage`, `isReadOnly`, `isOptional`, `isRequired`, `onFocus`, `onBlur`, `labelIcon`, `status`, `width` |
| `Divider` | `orientation`, `label`, `variant` | `isFullBleed`, `xstyle` |
| `RadioList` | `label`, `value`, `children`, `isLabelHidden`, `description`, `orientation`, `isDisabled`, `size` | `onChange`, `htmlName`, `disabledMessage`, `isRequired`, `isOptional`, `status`, `labelTooltip`, `width`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `ProgressBar` | `label`, `value`, `max`, `isLabelHidden`, `hasValueLabel`, `variant`, `isIndeterminate`, `marks`, `isDisabled` | `formatValueLabel`, `xstyle` |
| `Spinner` | `size`, `shade`, `label`, `aria-label` | `xstyle` |
| `SegmentedControl` | `value`, `label`, `size`, `layout`, `isDisabled`, `children` | `onChange`, `disabledMessage`, `xstyle` |
| `TabList` | `value`, `size`, `layout`, `hasDivider`, `isFullBleed`, `overflow`, `children` | `onChange`, `role`, `xstyle` |
| `List` | `children`, `density`, `hasDividers`, `edge`, `header`, `listStyle`, `start` | `animatedLayout`, `reorderable`, `edgeCompensation`, `xstyle` |
| `TextInput` | `type`, `label`, `value`, `size`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `isReadOnly`, `placeholder`, `status`, `hasAutoFocus`, `width`, `enterKeyHint`, `autoCapitalize`, `hasAutoCorrect` | `onChange`, `changeAction`, `onEnter`, `onKeyDown`, `disabledMessage`, `isLoading`, `labelTooltip`, `startIcon`, `statusVariant`, `hasClear`, `htmlName`, `autoComplete`, `inputMode`, `hasSpellCheck`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `TextArea` | `label`, `value`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `isReadOnly`, `placeholder`, `rows`, `maxLength`, `status`, `hasAutoFocus`, `size`, `width`, `enterKeyHint`, `autoCapitalize`, `hasAutoCorrect` | `ref`, `onChange`, `changeAction`, `disabledMessage`, `isLoading`, `htmlMaxLength`, `statusVariant`, `labelTooltip`, `startIcon`, `hasSpellCheck`, `onPaste`, `htmlName`, `onFocus`, `onBlur`, `autoComplete`, `inputMode`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `Popover` | `children`, `content`, `placement`, `alignment`, `isOpen`, `width`, `hasCloseButton`, `closeButtonLabel` | `anchorRef`, `onOpenChange`, `isEnabled`, `padding`, `label`, `role`, `isModal`, `hasAutoFocus`, `hasLightDismiss`, `hasEscapeDismiss`, `presentation`, `xstyle` |
| `Tooltip` | `children`, `content`, `placement`, `alignment`, `hasHoverIndication`, `isOpen` | `anchorRef`, `delay`, `hideDelay`, `focusTrigger`, `touchTrigger`, `isEnabled`, `onOpenChange`, `isDefaultOpen` |
| `Dialog` | `isOpen`, `onOpenChange`, `children`, `width`, `maxHeight`, `variant`, `purpose` | `position`, `padding`, `isInline` |
| `DialogHeader` | `title`, `subtitle`, `onOpenChange`, `hasDivider` | `startContent`, `endContent`, `endContentEdgeCompensation` |
| `DropdownMenu` | `button`, `isMenuOpen`, `menuWidth`, `menuMaxHeight`, `placement`, `alignment`, `hasChevron`, `children` | `renderTrigger`, `items`, `presentation`, `onOpenChange`, `header`, `footer`, `onClick` |
| `Selector` | `label`, `options`, `value`, `onChange`, `hasClear`, `hasSearch`, `searchPlaceholder`, `emptyText`, `emptySearchText`, `placeholder`, `size`, `variant`, `isDisabled`, `isReadOnly`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `status`, `statusVariant`, `indicatorPosition`, `placement`, `isDefaultOpen`, `width`, `isLoading` | `changeAction`, `htmlName`, `disabledMessage`, `labelTooltip`, `renderOption`, `renderValue`, `presentation`, `startIcon`, `onClick`, `onFocus`, `onKeyDown`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `Layout` | `content`, `header`, `footer`, `start`, `end`, `height`, `contentWidth`, `padding`, `children`, `defaultHasDividers` | `ref` |
| `LayoutHeader` | `children`, `hasDivider`, `height`, `padding`, `paddingBlockEnd` | `label`, `role`, `ref` |
| `LayoutContent` | `children`, `padding`, `isScrollable` | `label`, `role`, `ref` |
| `LayoutFooter` | `children`, `hasDivider`, `height`, `padding` | `label`, `role`, `ref` |
| `LayoutPanel` | `children`, `hasDivider`, `padding`, `isScrollable`, `width` | `label`, `role`, `resizable`, `ref` |
| `SideNav` | `header`, `topContent`, `children`, `footer`, `footerIcons`, `collapsible`, `resizable` | `handleRef`, `xstyle` |
| `SideNavHeading` | `heading`, `icon`, `headingHref`, `superheading`, `superheadingHref`, `subheading`, `subheadingHref`, `menu`, `headerEndContent` | none |
| `SideNavSection` | `title`, `subtitle`, `children`, `endContent`, `isHeaderHidden` | `xstyle` |
| `SideNavItem` | `label`, `icon`, `selectedIcon`, `isSelected`, `isDisabled`, `href`, `onClick`, `endContent`, `actions`, `children`, `collapsible`, `size` | `as` |
| `SideNavCollapseButton` | `collapsible`, `label`, `size`, `children` | `handleRef` |
| `Slider` | `label`, `value`, `min`, `max`, `step`, `orientation`, `valueDisplay`, `marks`, `minStepsBetweenThumbs`, `isDisabled`, `disabledMessage`, `isOptional`, `isRequired`, `isLabelHidden`, `description`, `status`, `width` | `onChange`, `onChangeEnd`, `formatValue`, `htmlName`, `labelTooltip`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `Table` | `data`, `columns`, `idKey`, `density`, `dividers`, `isStriped`, `hasHover`, `verticalAlign`, `textOverflow`, `plugins`, `rowIndexStart`, `rowCount`, `emptyState`, `children` | `virtualization`, `xstyle` |
| `RadioListItem` | `label`, `value`, `description`, `isDisabled` | `aria-label`, `align`, `startContent`, `endContent` |
| `AvatarStatusDot` | `variant`, `label`, `icon` | none |
| `SegmentedControlItem` | `value`, `label`, `isLabelHidden`, `isDisabled` | `icon` |
| `Tab` | `value`, `label` | `isLabelHidden`, `href`, `panelId`, `as`, `icon`, `selectedIcon`, `endContent`, `xstyle` |
| `ListItem` | `label`, `description`, `startContent`, `endContent`, `href`, `align`, `isDisabled`, `isSelected` | `onClick`, `interactiveRef`, `target`, `rel`, `itemKey`, `swipe`, `swipeActions`, `swipeBehavior` |
| `DropdownMenuItem` | `label`, `description`, `href`, `isDisabled`, `endContent`, `hasCloseOnSelect`, `variant` | `icon`, `onClick`, `target`, `rel`, `xstyle`, `ref` |
| `DropdownMenuCheckboxItem` | `label`, `description`, `value`, `isDisabled`, `hasCloseOnSelect`, `endContent` | `icon`, `onChange`, `ref` |
| `DropdownMenuRadioGroup` | `value`, `onChange`, `label`, `hasCloseOnSelect`, `children` | `ref` |
| `DropdownMenuRadioItem` | `value`, `label`, `description`, `isDisabled`, `endContent` | `icon`, `ref` |
| `DropdownMenuGroup` | `title`, `children` | `xstyle`, `className`, `style`, `ref` |
| `DropdownMenuDivider` | none | `xstyle` |
| `TableHeader` | `children` | `xstyle` |
| `TableBody` | `children` | `xstyle` |
| `TableFooter` | `children` | `xstyle` |
| `TableRow` | `children` | none |
| `TableCell` | `children` | none |
| `TableHeaderCell` | `children` | none |
| `SelectorOption` | `label`, `description`, `layout`, `endContent` | `icon` |
<!-- coverage end -->

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Astryx-derived material is MIT,
© Meta Platforms, Inc.; see [NOTICE](NOTICE).
