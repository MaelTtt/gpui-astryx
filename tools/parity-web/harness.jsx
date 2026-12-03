// Bundled by run.mjs. Renders one component's parity cases under one Astryx
// theme and mode, and exposes the paint extraction to the driver.
import * as Core from '@astryxdesign/core';
import '@astryxdesign/core/reset.css';
import '@astryxdesign/core/astryx.css';
// Every theme package in package.json, by name (run.mjs generates it).
import themeModules from 'parity:themes';
import {createElement as h} from 'react';
import {flushSync} from 'react-dom';
import {createRoot} from 'react-dom/client';

import {extractCase} from './extract.js';

// `astryx` is core's defaults: no theme object, as in the Rust token export.
const THEMES = {astryx: undefined};
for (const [name, module] of Object.entries(themeModules)) {
  THEMES[name] = module[`${name}Theme`];
  if (!THEMES[name]) throw new Error(`@astryxdesign/theme-${name} does not export ${name}Theme`);
}

const root = createRoot(document.getElementById('root'));

function coreComponent(component) {
  const Component = Core[component];
  if (typeof Component !== 'function' && typeof Component !== 'object') {
    throw new Error(`@astryxdesign/core does not export ${component}`);
  }
  return Component;
}

// A case's children: text, a {component, props, children} object, or a list.
function children(value) {
  if (value == null || typeof value === 'string') return value;
  if (Array.isArray(value)) return value.map((v, i) => child(v, i));
  return child(value);
}

function child(value, key) {
  if (typeof value === 'string') return value;
  return h(
    coreComponent(value.component),
    {...props(value.props), key},
    children(value.children),
  );
}

const isElement = value =>
  value != null &&
  typeof value === 'object' &&
  typeof value.component === 'string' &&
  Object.keys(value).every(k => k === 'component' || k === 'props' || k === 'children');

// A prop that holds an element (a Popover's `content`) is written as
// children are: a {component, props, children} object or a list of them.
// A handler prop written `true` gets a no-op handler, for the parts a
// handler's presence shows (a DialogHeader's close button).
function props(value) {
  if (value == null) return {};
  return Object.fromEntries(
    Object.entries(value).map(([name, v]) => [
      name,
      /^on[A-Z]/.test(name) && v === true
        ? () => {}
        : isElement(v) || (Array.isArray(v) && v.length > 0 && v.every(isElement))
          ? children(v)
          : v,
    ]),
  );
}

function caseElement(component, c, i) {
  const Component = coreComponent(component);
  // The slot's height is rounded up to a whole pixel once laid out, so every
  // case starts on whole pixels: Chrome snaps paint to the device pixel grid
  // by page position, and GPUI's capture does the same.
  return h(
    'div',
    {key: i, 'data-parity-slot': i},
    h(
      'div',
      {
        'data-parity-case': i,
        style: {
          display: 'flex',
          alignItems: 'flex-start',
          width: c.width == null ? 'max-content' : `${c.width}px`,
        },
      },
      h(Component, props(c.props), children(c.children)),
    ),
  );
}

// Every case but the overlay ones, or the overlay case `only` alone: an open
// popover would cover the cases after it, and opening one light-dismisses
// another.
window.__parityRender = async ({component, cases, theme, mode, only}) => {
  if (!(theme in THEMES)) throw new Error(`unknown theme ${theme}`);
  const shown = cases
    .map((c, i) => [c, i])
    .filter(([c, i]) => (only == null ? !c.overlay : i === only));
  const at = only == null ? null : cases[only].at;
  const tree = () =>
    h(
      Core.Theme,
      {theme: THEMES[theme], mode},
      h(
        'div',
        {
          id: 'parity-page',
          style: {
            backgroundColor: 'var(--color-background-body)',
            padding: at ? `${at[1]}px 24px 24px ${at[0]}px` : '24px',
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'flex-start',
            gap: '24px',
            minHeight: '100vh',
            boxSizing: 'border-box',
          },
        },
        shown.map(([c, i]) => caseElement(component, c, i)),
      ),
    );
  flushSync(() => root.render(tree()));
  await document.fonts.ready;
  // Mounted again now that the theme's fonts are in, and anew for each
  // theme, as GPUI draws each: a component that measures itself as it
  // mounts (a TabList scrolling its selected tab into view) measures the
  // text it shows.
  flushSync(() => root.render(null));
  flushSync(() => root.render(tree()));
  await document.fonts.ready;
  for (const slot of document.querySelectorAll('[data-parity-slot]')) {
    slot.style.height = `${Math.ceil(slot.firstElementChild.getBoundingClientRect().height)}px`;
  }
  await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
};

window.__parityExtract = i =>
  extractCase(document.querySelector(`[data-parity-case="${i}"]`));
