// Renders one component's parity cases with the real Astryx web package in
// headless Chrome and writes, per theme and mode, what each case paints
// (web.json) and a screenshot of it (web-<case>.png).
//
// Usage: node run.mjs --cases <cases.json> --out <dir> --combos <theme:mode,...>
//        [--jobs <browsers>]
// Chrome is the pinned CHROME_BUILD, downloaded on first use; $CHROME
// overrides it.

import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';

import {Browser, computeExecutablePath, install} from '@puppeteer/browsers';
import * as esbuild from 'esbuild';
import puppeteer from 'puppeteer-core';

const HERE = path.dirname(fileURLToPath(import.meta.url));
// Room around a case in its screenshot, for shadows and focus rings.
const MARGIN = 12;
// Device pixels per CSS pixel in screenshots, as GPUI's headless renderer.
const SCALE = 2;

function arg(argv, name) {
  const at = argv.indexOf(name);
  if (at === -1 || at + 1 >= argv.length) throw new Error(`missing ${name}`);
  return argv[at + 1];
}

// Chrome for Testing build every capture uses. Layout rounding and text
// rasterization move between Chrome releases, so a capture is only
// comparable with one from the same build.
const CHROME_BUILD = '158.0.8127.88';

async function chrome() {
  if (process.env.CHROME) {
    console.error(`parity-web: using $CHROME (${process.env.CHROME}) instead of the pinned Chrome ${CHROME_BUILD}`);
    return {executablePath: process.env.CHROME, headless: true};
  }
  const options = {
    // Full Chrome, not chrome-headless-shell: the shell has other default
    // fonts, such as its `monospace`.
    browser: Browser.CHROME,
    buildId: CHROME_BUILD,
    cacheDir: path.resolve(HERE, '../../target/parity-chrome'),
  };
  const executablePath = computeExecutablePath(options);
  if (!fs.existsSync(executablePath)) {
    console.error(`parity-web: downloading Chrome ${CHROME_BUILD} into ${options.cacheDir}`);
    await install(options);
  }
  return {executablePath, headless: true};
}

// `parity:themes` for the harness: every theme package in package.json, so
// the workspace catalog stays the one list of themes.
const THEME_PREFIX = '@astryxdesign/theme-';
const themesModule = {
  name: 'parity-themes',
  setup(build) {
    build.onResolve({filter: /^parity:themes$/}, args => ({path: args.path, namespace: 'parity-themes'}));
    build.onLoad({filter: /.*/, namespace: 'parity-themes'}, () => {
      const packages = Object.keys(
        JSON.parse(fs.readFileSync(path.join(HERE, 'package.json'), 'utf8')).dependencies,
      )
        .filter(name => name.startsWith(THEME_PREFIX))
        .sort();
      const imports = packages.map((pkg, i) => `import * as theme${i} from '${pkg}';`);
      const entries = packages.map((pkg, i) => `'${pkg.slice(THEME_PREFIX.length)}': theme${i}`);
      return {
        contents: `${imports.join('\n')}\nexport default {${entries.join(', ')}};\n`,
        resolveDir: HERE,
        loader: 'js',
      };
    });
  },
};

async function bundle(dir) {
  fs.mkdirSync(dir, {recursive: true});
  await esbuild.build({
    entryPoints: [path.join(HERE, 'harness.jsx')],
    bundle: true,
    outfile: path.join(dir, 'bundle.js'),
    format: 'iife',
    jsx: 'automatic',
    define: {'process.env.NODE_ENV': '"production"'},
    logLevel: 'error',
    absWorkingDir: HERE,
    plugins: [themesModule],
  });
  // Headless Chrome reports no hover and no pointer, so hover styles never
  // match. GPUI targets desktops: a mouse that hovers, a fine pointer.
  const cssPath = path.join(dir, 'bundle.css');
  const ALWAYS = '(min-width: 0px)';
  const NEVER = '(min-width: 99999px)';
  const css = fs
    .readFileSync(cssPath, 'utf8')
    .replaceAll(/\((any-)?hover:\s*hover\)/g, ALWAYS)
    .replaceAll(/\((any-)?hover:\s*none\)/g, NEVER)
    .replaceAll(/\((any-)?pointer:\s*fine\)/g, ALWAYS)
    .replaceAll(/\((any-)?pointer:\s*(coarse|none)\)/g, NEVER);
  fs.writeFileSync(cssPath, css);
  // A caret blinks, so a screenshot catches it or not; neither side draws one.
  const html = `<!doctype html>
<html><head><meta charset="utf-8">
<link rel="stylesheet" href="bundle.css">
<style>*,*::before,*::after{transition:none!important;animation:none!important;caret-color:transparent!important}html,body{margin:0}</style>
</head><body><div id="root"></div><script src="bundle.js"></script></body></html>`;
  fs.writeFileSync(path.join(dir, 'index.html'), html);
  return pathToFileURL(path.join(dir, 'index.html')).href;
}

async function platformFonts(client, i) {
  const {root} = await client.send('DOM.getDocument', {depth: -1});
  const {nodeIds} = await client.send('DOM.querySelectorAll', {
    nodeId: root.nodeId,
    selector: `[data-parity-case="${i}"] *`,
  });
  const families = new Map();
  for (const nodeId of nodeIds) {
    try {
      const {fonts} = await client.send('CSS.getPlatformFontsForNode', {nodeId});
      for (const f of fonts) families.set(f.familyName, (families.get(f.familyName) ?? 0) + f.glyphCount);
    } catch {
      // Nodes without their own text have no fonts.
    }
  }
  return Object.fromEntries(families);
}

async function applyState(page, i, state, keys = []) {
  const target = `[data-parity-case="${i}"] > *`;
  if (!state && keys.length === 0) return;
  if (state === 'hover') {
    await page.hover(target);
  } else if (state === 'pressed') {
    await page.hover(target);
    await page.mouse.down();
  } else if (state === 'focus') {
    await page.keyboard.press('Shift');
    await page.evaluate(sel => {
      const el = document.querySelector(sel);
      const selector = 'button,input,textarea,a,[tabindex]';
      const focusable = el.matches(selector) ? el : el.querySelector(selector);
      (focusable ?? el).focus();
    }, target);
  } else if (state) {
    throw new Error(`unknown state ${state}`);
  }
  for (const key of keys) await page.keyboard.press(key);
  await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
}

async function resetState(page, state) {
  if (!state) return;
  // Released away from the case, as the GPUI side does, so no click fires.
  // Moving with the button down selects text, which a later case would show.
  await page.mouse.move(0, 0);
  if (state === 'pressed') await page.mouse.up();
  await page.evaluate(() => {
    document.activeElement?.blur();
    getSelection()?.removeAllRanges();
  });
}

async function capture(browser, url, spec, out, combos) {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.setViewport({width: 1000, height: 800, deviceScaleFactor: SCALE});
  await page.goto(url, {waitUntil: 'load'});
  if (errors.length) throw new Error(errors.join('\n'));
  const client = await page.createCDPSession();
  await client.send('DOM.enable');
  await client.send('CSS.enable');

  for (const [theme, mode] of combos) {
    await page.evaluate(
      config => window.__parityRender(config),
      {component: spec.component, cases: spec.cases, theme, mode},
    );
    if (errors.length) throw new Error(errors.join('\n'));
    const dir = path.join(out, `${theme}-${mode}`);
    fs.mkdirSync(dir, {recursive: true});
    const cases = [];
    for (const [i, c] of spec.cases.entries()) {
      if (c.reducedMotion) await page.emulateMediaFeatures([{name: 'prefers-reduced-motion', value: 'reduce'}]);
      await applyState(page, i, c.state, c.keys);
      const paint = await page.evaluate(i => window.__parityExtract(i), i);
      const box = await page.evaluate(i => {
        const r = document.querySelector(`[data-parity-case="${i}"]`).getBoundingClientRect();
        // The clip is in page coordinates; hovering a case can scroll it.
        return {x: r.left + scrollX, y: r.top + scrollY, width: r.width, height: r.height};
      }, i);
      const shot = `web-${i}.png`;
      // The case's size on the device pixel grid, as GPUI lays it out, then
      // rounded up to a whole pixel as in crates/parity/src/render.rs.
      const snapped = v => Math.ceil(Math.round(v * SCALE) / SCALE);
      await page.screenshot({
        path: path.join(dir, shot),
        clip: {
          x: box.x - MARGIN,
          y: box.y - MARGIN,
          width: snapped(box.width) + 2 * MARGIN,
          height: snapped(box.height) + 2 * MARGIN,
        },
        captureBeyondViewport: true,
      });
      const fonts = await platformFonts(client, i);
      await resetState(page, c.state);
      if (c.reducedMotion) await page.emulateMediaFeatures([]);
      cases.push({name: c.name, ...paint, fonts, shot});
    }
    fs.writeFileSync(
      path.join(dir, 'web.json'),
      `${JSON.stringify({component: spec.component, theme, mode, margin: MARGIN, scale: SCALE, cases}, null, 1)}\n`,
    );
  }
}

async function main(argv) {
  const spec = JSON.parse(fs.readFileSync(arg(argv, '--cases'), 'utf8'));
  const out = path.resolve(arg(argv, '--out'));
  const combos = arg(argv, '--combos').split(',').map(c => c.split(':'));
  const jobs = argv.includes('--jobs') ? Number(arg(argv, '--jobs')) : 1;

  const url = await bundle(path.join(out, '.web'));
  const options = {
    ...(await chrome()),
    args: ['--force-color-profile=srgb', '--hide-scrollbars'],
  };
  // One browser per worker, not one page each in a shared browser: only a
  // browser's front page has focus, and focus rings need it.
  const workers = Math.max(1, Math.min(jobs, combos.length));
  const share = Array.from({length: workers}, (_, w) => combos.filter((_, k) => k % workers === w));
  await Promise.all(
    share.map(async mine => {
      const browser = await puppeteer.launch(options);
      try {
        await capture(browser, url, spec, out, mine);
      } finally {
        await browser.close();
      }
    }),
  );
}
try {
  await main(process.argv.slice(2));
} catch (error) {
  console.error(`parity-web: ${error.stack ?? error.message}`);
  process.exitCode = 1;
}
