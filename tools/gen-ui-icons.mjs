/**
 * The shared icons' generator and check. core/ui/images/icons holds the effects' artwork and
 * core/ui/images/icons/ui the interface's own icons (ui-*), drawn by the web UI, Nano Q and Rune.
 *
 * Writes core/ui/ts/generated/uiIcons.ts: the names of every icon, and the drawings of the ones
 * TypeScript writes inline (uiIcon.ts). Run it after adding an icon or naming a new one in
 * TypeScript; `--check` (npm run check:icons) also fails when
 *   - an icon a UI names has no file, or an interface icon's file is named by no UI;
 *   - two files hold the same drawing;
 *   - web markup or TypeScript spells out an icon's SVG instead of naming the file.
 */

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const UI = path.join(ROOT, 'core', 'ui');
const OUTPUT = path.join(UI, 'ts', 'generated', 'uiIcons.ts');
const { ICON_FOLDER, loadIcon } = createRequire(import.meta.url)('../core/ui/scripts/shared-icons.js');

// Drawings worked out from data (a neck, a chord box, a shadow), not icons; the circle of fifths is
// filled in by scaleGuide.
const DRAWINGS = [/ts[\\/]scaleGuide[\\/]/, /ts[\\/]layoutShadows\.ts$/, /ts[\\/]uiIcon\.ts$/];

function walk(folder, extensions) {
  return fs.readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(folder, entry.name);
    if (entry.isDirectory()) {
      return entry.name === 'generated' ? [] : walk(full, extensions);
    }
    return extensions.includes(path.extname(entry.name)) ? [full] : [];
  });
}

const read = (file) => fs.readFileSync(file, 'utf8');
const relative = (file) => path.relative(ROOT, file).replaceAll('\\', '/');
const svgNames = (folder) => fs.readdirSync(folder).filter((name) => name.endsWith('.svg')).map((name) => name.slice(0, -4));

const names = [...svgNames(ICON_FOLDER), ...svgNames(path.join(ICON_FOLDER, 'ui'))].sort();
const known = new Set(names);
const problems = [];

const webScripts = walk(path.join(UI, 'ts'), ['.ts']);
const webMarkup = [...walk(path.join(UI, 'ui-components'), ['.html']), path.join(UI, 'index.template.html')];
const webStyles = walk(path.join(UI, 'css'), ['.css']);
const nativeSources = [...walk(path.join(ROOT, 'nanoq', 'src'), ['.cpp', '.h']), ...walk(path.join(ROOT, 'nano-rune', 'src'), ['.rs'])];

const used = new Set();
const note = (name, file) => {
  used.add(name);
  if (!known.has(name)) {
    problems.push(`${relative(file)}: no icon "${name}" in core/ui/images/icons${name.startsWith('ui-') ? '/ui' : ''}`);
  }
};

const inline = new Set();
for (const file of webScripts) {
  const text = read(file);
  // renderIcon draws its file as a mask, by address; everything else is written inline.
  const masks = new Set();
  for (const call of text.matchAll(/renderIcon\((?:[^()]|\([^()]*\))*\)/g)) {
    for (const [, name] of call[0].matchAll(/"(ui-[\w-]+)"/g)) masks.add(name);
  }
  for (const [, name] of text.matchAll(/"(ui-[a-zA-Z0-9-]+)"/g)) {
    if (!known.has(name) && !/uiIcon\(|renderIcon\(/.test(text)) continue; // an element's id
    note(name, file);
    if (!masks.has(name)) inline.add(name);
  }
  if (!DRAWINGS.some((pattern) => pattern.test(file)) && /<svg\b/.test(text)) {
    problems.push(`${relative(file)}: spells out an SVG; name a file in images/icons/ui with uiIcon()`);
  }
}
for (const file of webMarkup) {
  const text = read(file);
  for (const [, name] of text.matchAll(/<ssg-icon\b[^>]*\bname="([^"]+)"/g)) note(name, file);
  for (const [tag] of text.matchAll(/<svg\b[^>]*>/g)) {
    if (!tag.includes('sg-wheel')) problems.push(`${relative(file)}: spells out an SVG; use <ssg-icon name="ui-..."></ssg-icon>`);
  }
}
for (const file of [...webMarkup, ...webStyles]) {
  for (const [, name] of read(file).matchAll(/images\/icons\/(?:ui\/)?([\w-]+)\.svg/g)) note(name, file);
}
const prefixes = [];
for (const file of nativeSources) {
  for (const [, name] of read(file).matchAll(/"(ui-[a-zA-Z0-9-]+)"/g)) {
    if (name === 'ui-monospace') continue; // a font
    if (name.endsWith('-')) prefixes.push(name);
    else note(name, file);
  }
  for (const [, name] of read(file).matchAll(/"(ui-[a-zA-Z0-9-]+-)\{/g)) prefixes.push(name);
}
for (const name of svgNames(path.join(ICON_FOLDER, 'ui'))) {
  if (!used.has(name) && !prefixes.some((prefix) => name.startsWith(prefix))) {
    problems.push(`core/ui/images/icons/ui/${name}.svg: no UI names it`);
  }
}

// The same shapes drawn the same way; an outline and a filled copy are two icons.
const drawings = new Map();
for (const name of names) {
  const { attrs, body } = loadIcon(name);
  const shapes = body.replace(/<(\w+)([^>]*?)\/?>/g, (_tag, kind, text) =>
    `${kind} ${[...text.matchAll(/([\w-]+)="([^"]*)"/g)].map((match) => `${match[1]}=${match[2].replace(/[\s,]+/g, ' ')}`).sort().join(' ')};`);
  const key = `${attrs.viewBox}|${attrs.fill !== 'none'}|${shapes}`;
  if (drawings.has(key)) problems.push(`${name}.svg and ${drawings.get(key)}.svg are the same drawing`);
  drawings.set(key, name);
}

const str = (text) => JSON.stringify(text);
const output = [
  '// Generated by tools/gen-ui-icons.mjs from core/ui/images/icons. Do not edit by hand.',
  '',
  '/** Every shared icon: a file in images/icons, or in images/icons/ui for the ui-* ones. */',
  `export type SharedIconName =\n${names.map((name) => `  | ${str(name)}`).join('\n')};`,
  '',
  '/** The icons TypeScript writes inline (uiIcon.ts): the SVG\'s attributes, and what it draws. */',
  'export const UI_ICONS = {',
  ...[...inline].filter((name) => known.has(name)).sort().map((name) => {
    const { attrs, body } = loadIcon(name);
    return `  ${str(name)}: [${JSON.stringify(attrs)}, ${str(body)}],`;
  }),
  '} as const satisfies Partial<Record<SharedIconName, readonly [Readonly<Record<string, string>>, string]>>;',
  '',
].join('\n');

if (process.argv.includes('--check')) {
  if (!fs.existsSync(OUTPUT) || read(OUTPUT).replaceAll('\r\n', '\n') !== output) {
    problems.push(`${relative(OUTPUT)} is out of date; run node tools/gen-ui-icons.mjs`);
  }
} else {
  fs.writeFileSync(OUTPUT, output);
  console.log(`[gen-ui-icons] Wrote ${relative(OUTPUT)} (${inline.size} of ${names.length} icons inline)`);
}
if (problems.length) {
  console.error(`[gen-ui-icons] FAIL\n  ${[...new Set(problems)].join('\n  ')}`);
  process.exitCode = 1;
} else {
  console.log('[gen-ui-icons] OK');
}
