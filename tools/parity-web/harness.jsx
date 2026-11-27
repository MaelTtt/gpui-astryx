// Bundled by run.mjs. Renders one component's parity cases under one Astryx
// theme and mode, and exposes the paint extraction to the driver.
import * as Core from '@astryxdesign/core';
import '@astryxdesign/core/reset.css';
import '@astryxdesign/core/astryx.css';
import {butterTheme} from '@astryxdesign/theme-butter';
import {chocolateTheme} from '@astryxdesign/theme-chocolate';
import {gothicTheme} from '@astryxdesign/theme-gothic';
import {matchaTheme} from '@astryxdesign/theme-matcha';
import {neutralTheme} from '@astryxdesign/theme-neutral';
import {stoneTheme} from '@astryxdesign/theme-stone';
import {y2kTheme} from '@astryxdesign/theme-y2k';
import {createElement as h} from 'react';
import {flushSync} from 'react-dom';
import {createRoot} from 'react-dom/client';

import {extractCase} from './extract.js';

// `astryx` is core's defaults: no theme object, as in the Rust token export.
const THEMES = {
  astryx: undefined,
  butter: butterTheme,
  chocolate: chocolateTheme,
  gothic: gothicTheme,
  matcha: matchaTheme,
  neutral: neutralTheme,
  stone: stoneTheme,
  y2k: y2kTheme,
};

// A caret blinks, so a screenshot catches it or not; neither side draws one.
const noCaret = document.createElement('style');
noCaret.textContent = '* { caret-color: transparent !important; }';
document.head.appendChild(noCaret);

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
    {...value.props, key},
    children(value.children),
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
      h(Component, c.props ?? {}, children(c.children)),
    ),
  );
}

window.__parityRender = async ({component, cases, theme, mode}) => {
  if (!(theme in THEMES)) throw new Error(`unknown theme ${theme}`);
  flushSync(() => {
    root.render(
      h(
        Core.Theme,
        {theme: THEMES[theme], mode},
        h(
          'div',
          {
            id: 'parity-page',
            style: {
              backgroundColor: 'var(--color-background-body)',
              padding: '24px',
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'flex-start',
              gap: '24px',
              minHeight: '100vh',
              boxSizing: 'border-box',
            },
          },
          cases.map((c, i) => caseElement(component, c, i)),
        ),
      ),
    );
  });
  await document.fonts.ready;
  for (const slot of document.querySelectorAll('[data-parity-slot]')) {
    slot.style.height = `${Math.ceil(slot.firstElementChild.getBoundingClientRect().height)}px`;
  }
  await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
};

window.__parityExtract = i =>
  extractCase(document.querySelector(`[data-parity-case="${i}"]`));
