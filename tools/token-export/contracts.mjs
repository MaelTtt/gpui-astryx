/**
 * Astryx's component contracts: each component's documented props (name,
 * TypeScript type, default, whether required, first sentence of its
 * description) and its theme targets, read from the `docs` export of every
 * `*.doc.mjs` that the pinned `@astryxdesign/core` ships. The parity
 * mappings and `cargo xtask astryx` read the result.
 */

import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';

const firstSentence = text => {
  const s = String(text ?? '').replace(/\s+/g, ' ').trim();
  const end = s.search(/(?<!\b(?:e\.g|i\.e|etc|vs))\.(\s|$)/);
  return end === -1 ? s : s.slice(0, end + 1);
};

export async function contracts(coreDir) {
  const src = path.join(coreDir, 'src');
  const files = [];
  const walk = dir => {
    for (const entry of fs.readdirSync(dir, {withFileTypes: true})) {
      const p = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(p);
      else if (entry.name.endsWith('.doc.mjs')) files.push(p);
    }
  };
  walk(src);
  files.sort();
  const components = {};
  for (const file of files) {
    const {docs} = await import(pathToFileURL(file).href);
    if (!docs?.name || !Array.isArray(docs.props)) continue;
    if (components[docs.name]) throw new Error(`${docs.name} is documented twice`);
    components[docs.name] = {
      source: path.relative(src, path.dirname(file)).split(path.sep).join('/'),
      props: docs.props.map(p => ({
        name: p.name,
        type: p.type,
        ...(p.default === undefined ? {} : {default: String(p.default)}),
        ...(p.required ? {required: true} : {}),
        description: firstSentence(p.description),
      })),
      themeTargets: (docs.theming?.targets ?? []).map(t => ({
        name: t.className.replace(/^astryx-/, ''),
        ...(t.visualProps?.length ? {props: t.visualProps} : {}),
      })),
    };
  }
  return Object.fromEntries(Object.entries(components).sort(([a], [b]) => a.localeCompare(b, 'en')));
}
