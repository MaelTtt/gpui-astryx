// Records what one parity case paints, in the shared parity format: CSS
// pixels relative to the case root's top-left corner, colors as #RRGGBBAA
// with every ancestor's opacity folded into the alpha. The GPUI side writes
// the same format from its scene; see crates/parity.

const canvas = document.createElement('canvas');
canvas.width = canvas.height = 1;
const ctx = canvas.getContext('2d', {willReadFrequently: true});
const textCtx = document.createElement('canvas').getContext('2d');

const hex2 = n => Math.round(Math.min(255, Math.max(0, n))).toString(16).padStart(2, '0');

// Any CSS color (rgb, oklch, color(), color-mix...) to sRGB bytes, the
// browser doing the conversion. Exact for rgb()/rgba(), which Chrome uses
// for every sRGB color.
function rgba(css) {
  const m = /^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/.exec(css);
  if (m) {
    let a = m[4] == null ? 1 : m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4]);
    return [+m[1], +m[2], +m[3], a];
  }
  if (css === 'transparent') return [0, 0, 0, 0];
  ctx.clearRect(0, 0, 1, 1);
  ctx.fillStyle = '#00000000';
  ctx.fillStyle = css;
  ctx.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
  return [r, g, b, a / 255];
}

const color = (css, opacity) => withOpacity(rgba(css), opacity);

function splitTopLevel(value) {
  const parts = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i <= value.length; i++) {
    const ch = value[i];
    if (ch === '(') depth++;
    else if (ch === ')') depth--;
    else if ((ch === ',' && depth === 0) || i === value.length) {
      parts.push(value.slice(start, i).trim());
      start = i + 1;
    }
  }
  return parts;
}

function over(top, bottom) {
  const a = top[3] + bottom[3] * (1 - top[3]);
  if (a <= 0) return [0, 0, 0, 0];
  const mix = i => (top[i] * top[3] + bottom[i] * bottom[3] * (1 - top[3])) / a;
  return [mix(0), mix(1), mix(2), a];
}

// Astryx paints hover and pressed overlays as a one-color gradient over the
// fill; GPUI draws the composited color, so flatten those to one color.
function flatBackground(cs) {
  const base = rgba(cs.backgroundColor);
  const image = cs.backgroundImage;
  if (!image || image === 'none') return {color: base, gradient: null};
  const layers = splitTopLevel(image);
  let color = base;
  for (const layer of layers.reverse()) {
    const m = /^linear-gradient\((.*)\)$/s.exec(layer);
    if (!m) return {color: base, gradient: image};
    const args = splitTopLevel(m[1]).filter(a => !/^(to\s|[-\d.]+(deg|turn|rad))/.test(a));
    const colors = [...new Set(args.map(a => a.replace(/\s+[-\d.]+(%|px)(\s+[-\d.]+(%|px))?$/, '')))];
    if (colors.length !== 1) return {color: base, gradient: image};
    color = over(rgba(colors[0]), color);
  }
  return {color, gradient: null};
}

function withOpacity([r, g, b, a], opacity) {
  const alpha = a * opacity;
  if (alpha <= 0) return null;
  return `#${hex2(r)}${hex2(g)}${hex2(b)}${hex2(alpha * 255)}`.toUpperCase();
}

const px = v => parseFloat(v) || 0;
const round = v => Math.round(v * 100) / 100;
const rectOf = (r, o) => [round(r.left - o.x), round(r.top - o.y), round(r.width), round(r.height)];

// The area an SVG's shapes paint: each shape's geometry grown by half its
// stroke, which is exact for round caps and joins. GPUI reports a path by the
// outline it fills, not by its icon's box. A dashed circle (Spinner's arc)
// paints only its dash, so its area is the dash's arc. The color is the first
// painting shape's stroke or fill, at its own opacity.
function svgInk(svg, box) {
  const view = svg.viewBox?.baseVal;
  const scale = view && view.width > 0 ? box.width / view.width : 1;
  let ink = null;
  let paint = null;
  for (const shape of svg.querySelectorAll('path, line, polyline, polygon, circle, ellipse, rect')) {
    const cs = getComputedStyle(shape);
    if (cs.display === 'none' || cs.visibility !== 'visible') continue;
    const stroked = cs.stroke && cs.stroke !== 'none';
    if (!paint) {
      paint = stroked
        ? {css: cs.stroke, opacity: parseFloat(cs.strokeOpacity)}
        : cs.fill && cs.fill !== 'none' ? {css: cs.fill, opacity: parseFloat(cs.fillOpacity)} : null;
    }
    const b = dashedCircleArc(shape, cs) ?? shape.getBoundingClientRect();
    const grow = stroked ? (parseFloat(cs.strokeWidth) || 0) * scale / 2 : 0;
    const [left, top, right, bottom] = [b.left - grow, b.top - grow, b.right + grow, b.bottom + grow];
    ink = ink
      ? {left: Math.min(ink.left, left), top: Math.min(ink.top, top), right: Math.max(ink.right, right), bottom: Math.max(ink.bottom, bottom)}
      : {left, top, right, bottom};
  }
  const rect = ink ? {left: ink.left, top: ink.top, width: ink.right - ink.left, height: ink.bottom - ink.top} : box;
  return {rect, paint};
}

// The page box of a circle's one dash, when its dash pattern draws one dash
// per turn: the dash's arc sampled finely, through the circle's transforms.
// SVG starts a circle at its rightmost point and runs it clockwise.
function dashedCircleArc(shape, cs) {
  if (!(shape instanceof SVGCircleElement) || !cs.strokeDasharray || cs.strokeDasharray === 'none') return null;
  const lengths = cs.strokeDasharray.split(/[\s,]+/).map(parseFloat);
  const g = shape.getBBox();
  const r = g.width / 2;
  if (lengths.length !== 2 || !(r > 0) || lengths[0] + lengths[1] < 2 * Math.PI * r - 0.01) return null;
  const ctm = shape.getScreenCTM();
  if (!ctm) return null;
  const [cx, cy] = [g.x + r, g.y + r];
  const start = -(parseFloat(cs.strokeDashoffset) || 0);
  const steps = 720;
  let box = null;
  for (let i = 0; i <= steps; i++) {
    const a = (start + (lengths[0] * i) / steps) / r;
    const p = new DOMPoint(cx + r * Math.cos(a), cy + r * Math.sin(a)).matrixTransform(ctm);
    box = box
      ? {left: Math.min(box.left, p.x), top: Math.min(box.top, p.y), right: Math.max(box.right, p.x), bottom: Math.max(box.bottom, p.y)}
      : {left: p.x, top: p.y, right: p.x, bottom: p.y};
  }
  return box;
}
function describe(el) {
  const cls = typeof el.className === 'string' ? el.className.trim().split(/\s+/).find(c => c.startsWith('xds-')) : null;
  return `<${el.tagName.toLowerCase()}${cls ? `.${cls}` : ''}>`;
}

// CSS shrinks all radii by one factor when adjacent ones overlap.
function radii(cs, w, h) {
  const one = v => {
    const first = v.split(' ')[0];
    return first.endsWith('%') ? (parseFloat(first) / 100) * Math.min(w, h) : px(first);
  };
  const r = [
    one(cs.borderTopLeftRadius),
    one(cs.borderTopRightRadius),
    one(cs.borderBottomRightRadius),
    one(cs.borderBottomLeftRadius),
  ];
  const fit = (side, a, b) => (a + b > 0 ? side / (a + b) : Infinity);
  const f = Math.min(1, fit(w, r[0], r[1]), fit(w, r[3], r[2]), fit(h, r[0], r[3]), fit(h, r[1], r[2]));
  return r.map(v => round(v * f));
}

// Splits a computed box-shadow list into layers.
function shadowLayers(value) {
  if (!value || value === 'none') return [];
  return splitTopLevel(value).map(layer => {
    let colorText = null;
    let rest = layer;
    const fn = /[a-z-]+\([^()]*(?:\([^()]*\)[^()]*)*\)/i.exec(layer);
    if (fn) {
      colorText = fn[0];
      rest = layer.replace(fn[0], ' ');
    } else {
      const word = rest.split(/\s+/).find(t => /^[a-z#]/i.test(t) && t !== 'inset');
      colorText = word ?? 'currentcolor';
      rest = rest.replace(word ?? '', ' ');
    }
    const inset = /\binset\b/.test(rest);
    const lengths = rest.replace('inset', ' ').trim().split(/\s+/).filter(Boolean).map(px);
    const [x = 0, y = 0, blur = 0, spread = 0] = lengths;
    return {colorText, x, y, blur, spread, inset};
  });
}

function fullyClipped(cs) {
  if (cs.clipPath && cs.clipPath !== 'none' && /inset\(\s*50%/.test(cs.clipPath)) return true;
  if (cs.clip && /rect\(\s*0(px)?[,\s]+0(px)?[,\s]+0(px)?[,\s]+0(px)?\s*\)/.test(cs.clip)) return true;
  return false;
}

const intersects = (a, b) =>
  b == null || (a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top);

function intersect(a, b) {
  if (b == null) return a;
  return {
    left: Math.max(a.left, b.left),
    top: Math.max(a.top, b.top),
    right: Math.min(a.right, b.right),
    bottom: Math.min(a.bottom, b.bottom),
  };
}

function transformed(ch, transform) {
  if (transform === 'uppercase') return ch.toUpperCase();
  if (transform === 'lowercase') return ch.toLowerCase();
  return ch;
}

// An open popover or modal dialog paints in the top layer: over the page,
// after it, and out of reach of its ancestors' clips and opacity.
const inTopLayer = el => el.matches(':popover-open, dialog:modal');

// Chrome exposes no box or glyphs for a pseudo-element's text, such as a
// list counter. While the walk reads its element, a span with the
// pseudo-element's computed style and text stands in for it, and the
// pseudo-element is switched off, so the layout does not change.
const MATERIALIZED = 'data-parity-pseudo';
let materializedStyle = null;

// The text a computed `content` value draws, or null when it uses what the
// walk cannot resolve (an image, `attr()`, `counters()`, a counter style
// other than decimal). Alternative text after a top-level `/` is not drawn.
function pseudoText(el, content) {
  let text = '';
  let i = 0;
  while (i < content.length) {
    const ch = content[i];
    if (/\s/.test(ch)) {
      i++;
    } else if (ch === '/') {
      break;
    } else if (ch === '"' || ch === "'") {
      let j = i + 1;
      while (j < content.length && content[j] !== ch) {
        if (content[j] === '\\') {
          const hex = /^[0-9a-fA-F]{1,6}\s?/.exec(content.slice(j + 1));
          if (hex) {
            text += String.fromCodePoint(parseInt(hex[0], 16));
            j += 1 + hex[0].length;
            continue;
          }
          j++;
        }
        text += content[j];
        j++;
      }
      i = j + 1;
    } else {
      const m = /^counter\(\s*([\w-]+)\s*(?:,\s*([\w-]+)\s*)?\)/.exec(content.slice(i));
      if (!m || (m[2] && m[2] !== 'decimal')) return null;
      const value = counterValue(el, m[1]);
      if (value == null) return null;
      text += String(value);
      i += m[0].length;
    }
  }
  return text;
}

// `counter-reset`, `counter-set` or `counter-increment` as [name, value]
// pairs, each value defaulting to `fallback`.
function counterPairs(value, fallback) {
  if (!value || value === 'none') return [];
  const tokens = value.trim().split(/\s+/);
  const pairs = [];
  for (let i = 0; i < tokens.length; i++) {
    const n = Number(tokens[i + 1]);
    if (tokens[i + 1] != null && Number.isInteger(n)) {
      pairs.push([tokens[i], n]);
      i++;
    } else {
      pairs.push([tokens[i], fallback]);
    }
  }
  return pairs;
}

// The value counter `name` has at `el`'s pseudo-elements, by CSS 2's
// scoping: a counter reset on an element counts on through that element,
// its following siblings and their descendants.
function counterValue(el, name) {
  const counters = [];
  const walker = document.createTreeWalker(document.documentElement, NodeFilter.SHOW_ELEMENT);
  for (let node = walker.currentNode; node; node = walker.nextNode()) {
    while (counters.length && !(counters.at(-1).owner.parentElement?.contains(node) ?? false)) counters.pop();
    const cs = getComputedStyle(node);
    for (const [n, v] of counterPairs(cs.counterReset, 0)) {
      if (n === name) counters.push({owner: node, value: v});
    }
    for (const [n, v] of counterPairs(cs.counterSet, 0)) {
      if (n !== name) continue;
      if (!counters.length) counters.push({owner: node, value: 0});
      counters.at(-1).value = v;
    }
    for (const [n, v] of counterPairs(cs.counterIncrement, 1)) {
      if (n !== name) continue;
      if (!counters.length) counters.push({owner: node, value: 0});
      counters.at(-1).value += v;
    }
    if (node === el) return counters.length ? counters.at(-1).value : 0;
  }
  return null;
}

// Puts a span in for `el`'s pseudo-element when it draws text; returns the
// undo, or null when there is nothing to stand in for.
function materializePseudo(el, pseudo) {
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLImageElement) return null;
  const ps = getComputedStyle(el, pseudo);
  const content = ps.content;
  if (content === 'none' || content === 'normal' || ps.display === 'none') return null;
  if (content === '""' || content === "''") return null;
  const text = pseudoText(el, content);
  if (text == null) return null;
  if (!materializedStyle) {
    materializedStyle = document.createElement('style');
    materializedStyle.textContent = `[${MATERIALIZED}~="before"]::before,[${MATERIALIZED}~="after"]::after{content:none!important}`;
    document.head.appendChild(materializedStyle);
  }
  const span = document.createElement('span');
  for (const prop of ps) {
    if (prop !== 'content') span.style.setProperty(prop, ps.getPropertyValue(prop));
  }
  span.textContent = text;
  const key = pseudo === '::before' ? 'before' : 'after';
  const marks = (el.getAttribute(MATERIALIZED) ?? '').split(' ').filter(Boolean);
  el.setAttribute(MATERIALIZED, [...marks, key].join(' '));
  if (key === 'before') el.prepend(span);
  else el.append(span);
  return () => {
    span.remove();
    const rest = (el.getAttribute(MATERIALIZED) ?? '').split(' ').filter(m => m && m !== key);
    if (rest.length) el.setAttribute(MATERIALIZED, rest.join(' '));
    else el.removeAttribute(MATERIALIZED);
  };
}

// The topmost element at a viewport point, which may lie outside the
// viewport: scrolled to and straight back within one task, so nothing
// repaints and no hover moves.
function hitTest(x, y) {
  const [sx, sy] = [scrollX, scrollY];
  window.scrollTo(sx + x - innerWidth / 2, sy + y - innerHeight / 2);
  const hit = document.elementFromPoint(x - (scrollX - sx), y - (scrollY - sy));
  window.scrollTo(sx, sy);
  return hit;
}

export function extractCase(root) {
  if (!root) throw new Error('no such case');
  const rr = root.getBoundingClientRect();
  const origin = {x: rr.left, y: rr.top};
  const out = {size: [round(rr.width), round(rr.height)], boxes: [], shadows: [], ink: [], runs: [], warnings: []};
  let runs = 0;
  // Top-layer elements met during the walk, painted after it.
  const layers = [];

  function visitText(node, cs, opacity, clip) {
    const text = node.data;
    const fill = cs.webkitTextFillColor && cs.webkitTextFillColor !== cs.color ? cs.webkitTextFillColor : cs.color;
    const c = color(fill, opacity);
    if (!c) return;
    // Ink is measured at the screen's device scale, so its bounds are the
    // whole device pixels the glyph covers there, hinting included, as GPUI's
    // glyph sprites are. The baseline uses layout's own rounded ascent.
    const scale = window.devicePixelRatio || 1;
    const font = size => `${cs.fontStyle} ${cs.fontWeight} ${size}px ${cs.fontFamily}`;
    const fontSize = px(cs.fontSize);
    const range = document.createRange();
    const run = runs++;
    // The run's unrounded advance width (its widest line): GPUI rounds each
    // text element's width up to a whole pixel, and the comparator predicts
    // how far that moves what follows.
    range.selectNodeContents(node);
    const lines = [...range.getClientRects()];
    const width = Math.max(0, ...lines.map(r => r.width));
    if (width > 0) out.runs.push({run, width: Math.round(width * 10000) / 10000});
    // `text-overflow: ellipsis` cutting one line: Chrome reports the whole
    // run and, on the same line, the part it paints, which ends where the
    // ellipsis starts. The characters past it are not painted.
    let limit = Infinity;
    const oneLine = lines.length > 1 && lines.every(r => Math.abs(r.top - lines[0].top) < 0.01);
    if (cs.textOverflow === 'ellipsis' && cs.overflowX !== 'visible' && oneLine) {
      const end = Math.min(...lines.map(r => r.right));
      if (Math.max(...lines.map(r => r.right)) > end + 0.01) limit = end;
    }
    let i = 0;
    for (const ch of text) {
      const at = i;
      i += ch.length;
      if (/\s/.test(ch)) continue;
      range.setStart(node, at);
      range.setEnd(node, at + ch.length);
      const r = [...range.getClientRects()].find(r => r.width > 0 || r.height > 0);
      if (r && r.right > limit + 0.01) break;
      pushGlyph(ch, r);
    }
    if (limit !== Infinity) pushGlyph('\u2026', {left: limit, top: lines[0].top}, true);
    function pushGlyph(ch, r, ellipsis = false) {
      if (!r || (!ellipsis && !intersects(r, clip))) return;
      const glyph = ellipsis ? ch : transformed(ch, cs.textTransform);
      textCtx.font = font(fontSize);
      const line = textCtx.measureText(glyph);
      const baseline = r.top + line.fontBoundingBoxAscent;
      textCtx.font = font(fontSize * scale);
      const m = textCtx.measureText(glyph);
      const left = r.left - m.actualBoundingBoxLeft / scale;
      const right = r.left + m.actualBoundingBoxRight / scale;
      const top = baseline - m.actualBoundingBoxAscent / scale;
      const bottom = baseline + m.actualBoundingBoxDescent / scale;
      if (right - left <= 0 || bottom - top <= 0) return;
      // A glyph whose advance reaches into the clip while its ink lies past
      // it (a tab label cut at a scrolling strip's edge) paints nothing.
      if (!ellipsis && !intersects({left, right, top, bottom}, clip)) return;
      // Another element on top at the glyph's center or near a corner (a
      // scroll arrow over a strip's edge tab) covers it.
      const covered = [
        [(left + right) / 2, (top + bottom) / 2],
        [left + 0.5, top + 0.5],
        [right - 0.5, top + 0.5],
        [left + 0.5, bottom - 0.5],
        [right - 0.5, bottom - 0.5],
      ].some(([x, y]) => {
        const hit = hitTest(x, y);
        return hit != null && !hit.contains(node.parentElement) && !node.parentElement.contains(hit);
      });
      out.ink.push({
        rect: [round(left - origin.x), round(top - origin.y), round(right - left), round(bottom - top)],
        color: c,
        what: `glyph '${ch}'`,
        // Chrome places a line's baseline from the font's ascent and descent
        // rounded to whole pixels; the comparator needs them to place GPUI's.
        text: {
          size: fontSize,
          lineHeight: cs.lineHeight === 'normal' ? null : px(cs.lineHeight),
          ascent: line.fontBoundingBoxAscent,
          descent: line.fontBoundingBoxDescent,
          baseline: round(baseline - origin.y),
          run,
        },
        ...(covered ? {covered: true} : {}),
      });
    }
  }


  // A <textarea>'s text is no rendered DOM text either. A mirror with the
  // same font, width and wrapping, placed at its content box, gives Chrome's
  // glyph positions for it.
  function visitTextArea(el, cs, opacity, clip) {
    const value = el.value;
    if (!value && !el.placeholder) return;
    const tcs = value ? cs : getComputedStyle(el, '::placeholder');
    const r = el.getBoundingClientRect();
    const paddingLeft = r.left + px(cs.borderLeftWidth);
    const paddingTop = r.top + px(cs.borderTopWidth);
    const left = paddingLeft + px(cs.paddingLeft);
    const top = paddingTop + px(cs.paddingTop) - el.scrollTop;
    const mirror = document.createElement('div');
    Object.assign(mirror.style, {
      position: 'fixed',
      left: `${left}px`,
      top: `${top}px`,
      width: `${el.clientWidth - px(cs.paddingLeft) - px(cs.paddingRight)}px`,
      margin: '0',
      padding: '0',
      border: '0',
      whiteSpace: cs.whiteSpace,
      overflowWrap: cs.overflowWrap,
      wordBreak: cs.wordBreak,
      tabSize: cs.tabSize,
      font: cs.font,
      letterSpacing: cs.letterSpacing,
      lineHeight: cs.lineHeight,
      textTransform: cs.textTransform,
      visibility: 'hidden',
    });
    mirror.textContent = value || el.placeholder;
    document.body.appendChild(mirror);
    try {
      const style = {
        color: tcs.color,
        webkitTextFillColor: tcs.webkitTextFillColor,
        fontStyle: cs.fontStyle,
        fontWeight: cs.fontWeight,
        fontFamily: cs.fontFamily,
        fontSize: cs.fontSize,
        lineHeight: cs.lineHeight,
        textTransform: cs.textTransform,
      };
      // The text scrolls inside the padding box, which clips it.
      const box = {
        left: paddingLeft,
        top: paddingTop,
        right: paddingLeft + el.clientWidth,
        bottom: paddingTop + el.clientHeight,
      };
      visitText(mirror.firstChild, style, opacity, intersect(box, clip));
    } finally {
      mirror.remove();
    }
  }
  // An <input>'s text is no DOM text node. A mirror with the same font and
  // line box, placed where Chrome centers the input's line, gives Chrome's
  // own glyph positions for it.
  function visitInput(el, cs, opacity, clip) {
    const value = el.value;
    if (!value && !el.placeholder) return;
    const tcs = value ? cs : getComputedStyle(el, '::placeholder');
    // `type="password"` draws a disc per character.
    const text = value ? (el.type === 'password' ? '\u2022'.repeat([...value].length) : value) : el.placeholder;
    const r = el.getBoundingClientRect();
    const left = r.left + px(cs.borderLeftWidth) + px(cs.paddingLeft);
    const top = r.top + px(cs.borderTopWidth) + px(cs.paddingTop);
    const height = r.bottom - px(cs.borderBottomWidth) - px(cs.paddingBottom) - top;
    const lineHeight = px(cs.lineHeight);
    const mirror = document.createElement('div');
    Object.assign(mirror.style, {
      position: 'fixed',
      left: `${left}px`,
      top: `${top + (height - lineHeight) / 2}px`,
      margin: '0',
      padding: '0',
      border: '0',
      whiteSpace: 'pre',
      font: cs.font,
      letterSpacing: cs.letterSpacing,
      lineHeight: cs.lineHeight,
      textTransform: cs.textTransform,
      visibility: 'hidden',
    });
    mirror.textContent = text;
    document.body.appendChild(mirror);
    try {
      const style = {
        color: tcs.color,
        webkitTextFillColor: tcs.webkitTextFillColor,
        fontStyle: cs.fontStyle,
        fontWeight: cs.fontWeight,
        fontFamily: cs.fontFamily,
        fontSize: cs.fontSize,
        lineHeight: cs.lineHeight,
        textTransform: cs.textTransform,
      };
      // The input clips its text to its content box.
      const box = {left, top, right: r.right - px(cs.borderRightWidth) - px(cs.paddingRight), bottom: top + height};
      visitText(mirror.firstChild, style, opacity, intersect(box, clip));
    } finally {
      mirror.remove();
    }
  }
  // A box's background, border, shadows and outline. `r` is its border box
  // on the page.
  function paintBox(cs, r, opacity, clip, what) {
    const flat = flatBackground(cs);
    const background = withOpacity(flat.color, opacity);
    const gradient = flat.gradient;
    const widths = [cs.borderTopWidth, cs.borderRightWidth, cs.borderBottomWidth, cs.borderLeftWidth].map(px);
    const styles = [cs.borderTopStyle, cs.borderRightStyle, cs.borderBottomStyle, cs.borderLeftStyle];
    const sideColors = [cs.borderTopColor, cs.borderRightColor, cs.borderBottomColor, cs.borderLeftColor].map(v => color(v, opacity));
    const border = widths.map((w, s) => (styles[s] === 'none' || styles[s] === 'hidden' || !sideColors[s] ? 0 : w));
    const borderColors = [...new Set(sideColors.filter((_, s) => border[s] > 0))];
    if (borderColors.length > 1) out.warnings.push(`${what} has different border colors per side: ${borderColors.join(', ')}`);
    const rad = radii(cs, r.width, r.height);
    if (background || gradient || border.some(w => w > 0)) {
      // An ancestor's overflow clip cuts a box down to what shows; GPUI
      // reports a clipped quad the same way.
      const shown = intersect({left: r.left, top: r.top, right: r.right, bottom: r.bottom}, clip);
      out.boxes.push({
        rect: rectOf({left: shown.left, top: shown.top, width: shown.right - shown.left, height: shown.bottom - shown.top}, origin),
        background,
        ...(gradient ? {gradient} : {}),
        border,
        borderColor: borderColors[0] ?? null,
        radii: rad,
        what,
        ...(opacity < 1 ? {opacity} : {}),
      });
    }
    for (const layer of shadowLayers(cs.boxShadow)) {
      const c = color(layer.colorText === 'currentcolor' ? cs.color : layer.colorText, opacity);
      if (!c) continue;
      // The shape the shadow is cast from: the border box moved by the
      // offset, grown by the spread. An inset shadow fills the padding box,
      // inside the border, around a hole: the padding box shrunk by the
      // spread.
      const grow = layer.inset ? -layer.spread : layer.spread;
      const [bt, br, bb, bl] = layer.inset ? widths : [0, 0, 0, 0];
      const box = {left: r.left + bl, top: r.top + bt, width: r.width - bl - br, height: r.height - bt - bb};
      const boxRadii = layer.inset
        ? [rad[0] - Math.max(bt, bl), rad[1] - Math.max(bt, br), rad[2] - Math.max(bb, br), rad[3] - Math.max(bb, bl)].map(v => Math.max(0, v))
        : rad;
      out.shadows.push({
        cast: [
          round(box.left - origin.x + layer.x - grow),
          round(box.top - origin.y + layer.y - grow),
          round(box.width + 2 * grow),
          round(box.height + 2 * grow),
        ],
        radii: boxRadii.map(v => (v > 0 ? round(Math.max(0, v + grow)) : 0)),
        elementRadii: boxRadii.map(round),
        blur: layer.blur,
        color: c,
        inset: layer.inset,
        what: `${what} ${layer.x}px ${layer.y}px ${layer.blur}px ${layer.spread}px`,
      });
    }
    const ow = px(cs.outlineWidth);
    const oc = color(cs.outlineColor, opacity);
    if (cs.outlineStyle !== 'none' && ow > 0 && oc) {
      const off = px(cs.outlineOffset);
      const grow = off + ow;
      // An ancestor's overflow clip cuts the outline too, as it cuts boxes.
      const ring = {left: r.left - grow, top: r.top - grow, right: r.right + grow, bottom: r.bottom + grow};
      const shown = intersect(ring, clip);
      out.boxes.push({
        rect: rectOf({left: shown.left, top: shown.top, width: shown.right - shown.left, height: shown.bottom - shown.top}, origin),
        background: null,
        border: [ow, ow, ow, ow],
        borderColor: oc,
        radii: rad.map(v => (v > 0 ? round(v + grow) : 0)),
        what: `${what} outline`,
      });
    }
  }
  // Where an absolutely positioned pseudo-element of `el` paints, when `el`
  // is its containing block; null when that cannot be read off the styles.
  function pseudoRect(cs, r, ps) {
    if (ps.position !== 'absolute' || cs.position === 'static') return null;
    const flat = t => t === 'none' || t === 'matrix(1, 0, 0, 1, 0, 0)';
    if (!flat(cs.transform) || !flat(ps.transform)) return null;
    const sides = [ps.left, ps.top, ps.width, ps.height];
    if (sides.some(v => !v.endsWith('px'))) return null;
    const content = ps.boxSizing === 'border-box';
    const extra = (a, b) => (content ? 0 : px(ps[`padding${a}`]) + px(ps[`padding${b}`]) + px(ps[`border${a}Width`]) + px(ps[`border${b}Width`]));
    const left = r.left + px(cs.borderLeftWidth) + px(ps.left);
    const top = r.top + px(cs.borderTopWidth) + px(ps.top);
    const width = px(ps.width) + extra('Left', 'Right');
    const height = px(ps.height) + extra('Top', 'Bottom');
    return {left, top, width, height, right: left + width, bottom: top + height};
  }
  // An empty-content pseudo-element's box, in paint order: `::before` under
  // the element's children, `::after` over them.
  function visitPseudo(el, cs, r, pseudo, opacity, clip, what) {
    const ps = getComputedStyle(el, pseudo);
    if (ps.content === 'none' || ps.content === 'normal' || ps.display === 'none') return;
    const paints =
      color(ps.backgroundColor, opacity) ||
      (ps.backgroundImage && ps.backgroundImage !== 'none') ||
      (ps.boxShadow && ps.boxShadow !== 'none') ||
      ([ps.borderTopWidth, ps.borderRightWidth, ps.borderBottomWidth, ps.borderLeftWidth].some(w => px(w) > 0) && ps.borderTopStyle !== 'none') ||
      (ps.content !== '""' && ps.content !== "''");
    if (!paints) return;
    const pr = pseudoRect(cs, r, ps);
    if (!pr || (ps.content !== '""' && ps.content !== "''")) {
      out.warnings.push(`${what}${pseudo} paints (content ${ps.content}) but its box cannot be measured`);
      return;
    }
    const po = opacity * (parseFloat(ps.opacity) || 0);
    if (po > 0 && ps.visibility === 'visible' && pr.width > 0 && pr.height > 0) paintBox(ps, pr, po, clip, `${what}${pseudo}`);
  }
  function visit(el, parentOpacity, clip, layer = false) {
    if (!layer && inTopLayer(el)) {
      layers.push(el);
      return;
    }
    const cs = getComputedStyle(el);
    if (cs.display === 'none') return;
    if (fullyClipped(cs)) return;
    const opacity = parentOpacity * (parseFloat(cs.opacity) || 0);
    if (opacity <= 0) return;
    const r = el.getBoundingClientRect();
    const visible = cs.visibility === 'visible' && intersects(r, clip);
    const what = describe(el);

    if (el instanceof SVGSVGElement) {
      if (visible && r.width > 0 && r.height > 0) {
        const {rect, paint} = svgInk(el, r);
        const ink = paint ? color(paint.css, opacity * (Number.isFinite(paint.opacity) ? paint.opacity : 1)) : color(cs.color, opacity);
        out.ink.push({rect: rectOf(rect, origin), color: ink ?? '#00000000', what: `${what} icon`});
      }
      return;
    }

    const boxed = visible && r.width > 0 && r.height > 0;
    // A pseudo-element with text becomes a child the walk reads like any
    // other until the element is done.
    let before = null;
    if (boxed) {
      paintBox(cs, r, opacity, clip, what);
      before = materializePseudo(el, '::before');
      if (!before) visitPseudo(el, cs, r, '::before', opacity, clip, what);
    }

    if (el instanceof HTMLInputElement && visible) visitInput(el, cs, opacity, clip);
    if (el instanceof HTMLTextAreaElement) {
      // Its DOM children are only its initial value, never painted.
      if (visible) visitTextArea(el, cs, opacity, clip);
      return;
    }

    // Each axis clips on its own: `overflow-x: clip` leaves `overflow-y`
    // visible (any other value turns the visible axis to `auto`).
    let childClip = clip;
    const clipX = cs.overflowX !== 'visible';
    const clipY = cs.overflowY !== 'visible';
    if (clipX || clipY) {
      const own = {
        left: clipX ? r.left : -Infinity,
        top: clipY ? r.top : -Infinity,
        right: clipX ? r.right : Infinity,
        bottom: clipY ? r.bottom : Infinity,
      };
      childClip = intersect(own, clip);
    }
    const after = boxed ? materializePseudo(el, '::after') : null;
    for (const child of el.childNodes) {
      if (child.nodeType === Node.TEXT_NODE) {
        if (visible || cs.visibility === 'visible') visitText(child, cs, opacity, childClip);
      } else if (child.nodeType === Node.ELEMENT_NODE) {
        visit(child, opacity, childClip);
      }
    }
    if (after) after();
    else if (boxed) visitPseudo(el, cs, r, '::after', opacity, clip, what);
    if (before) before();
  }

  let opacity = 1;
  for (let a = root.parentElement; a; a = a.parentElement) opacity *= parseFloat(getComputedStyle(a).opacity) || 0;
  for (const child of root.children) visit(child, opacity, null);
  // In the order they opened, which for one case is document order; a layer
  // opened inside another joins the list while its opener is visited.
  for (let n = 0; n < layers.length; n++) visit(layers[n], 1, null, true);
  return out;
}
