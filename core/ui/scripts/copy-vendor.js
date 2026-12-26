#!/usr/bin/env node
/**
 * Copies third-party browser bundles into dist/ so the WebView can load them
 * offline. Runs automatically as `npm run postbuild`.
 */

const fs = require('fs');
const path = require('path');

const ROOT = __dirname.replace(/[\\/]scripts$/, '');
const NODE_MODULES = path.join(ROOT, 'node_modules');
const DIST = path.join(ROOT, 'dist');

const FILES = [
  ['jszip/dist/jszip.min.js', 'jszip.min.js'],
  // The Practice Tool's tab view loads alphaTab on first use (ts/practiceTool/tab/alphaTabLoader.ts),
  // so it lives under vendor/, which the editor's launch prefetch skips. Only the
  // Bravura web fonts ship: the player runs in external-media mode, so no soundfont.
  ['@coderline/alphatab/dist/alphaTab.min.js', 'vendor/alphatab/alphaTab.min.js'],
  ['@coderline/alphatab/LICENSE', 'vendor/alphatab/LICENSE'],
  ['@coderline/alphatab/dist/font/Bravura.woff2', 'vendor/alphatab/font/Bravura.woff2'],
  ['@coderline/alphatab/dist/font/Bravura.woff', 'vendor/alphatab/font/Bravura.woff'],
  ['@coderline/alphatab/dist/font/Bravura-OFL.txt', 'vendor/alphatab/font/Bravura-OFL.txt'],
];

let copied = 0;
const missing = [];

for (const [source, target] of FILES) {
  const from = path.join(NODE_MODULES, source);
  const to = path.join(DIST, target);
  if (!fs.existsSync(from)) {
    missing.push(source);
    continue;
  }
  fs.mkdirSync(path.dirname(to), { recursive: true });
  fs.copyFileSync(from, to);
  copied += 1;
}

// The page the native UIs show tablature in (ts/practiceTool/tab/nativeViewer.ts), beside the
// alphaTab they ship. Such a page may be opened from a file, where module scripts do not load, so
// the compiled modules are joined, imports first, into one classic script.
const TAB_VIEWER_MODULES = ['syncPoints.js', 'scoreNotes.js', 'nativeViewer.js'];
const compiledDir = path.join(DIST, 'practiceTool', 'tab');

if (TAB_VIEWER_MODULES.every((name) => fs.existsSync(path.join(compiledDir, name)))) {
  const parts = TAB_VIEWER_MODULES.map((name) => {
    const source = fs.readFileSync(path.join(compiledDir, name), 'utf8');

    for (const [, from] of source.matchAll(/^import [^;]*? from "([^"]+)";/gm)) {
      if (!TAB_VIEWER_MODULES.includes(from.replace('./', ''))) {
        throw new Error(`[copy-vendor] ${name} imports ${from}, which the tab viewer page cannot load`);
      }
    }

    return source
      .replace(/^import [^;]*? from "[^"]+";\r?\n/gm, '')
      .replace(/^export \{[^}]*\};\r?\n?/gm, '')
      .replace(/^export (?=const|function|class|let)/gm, '')
      .replace(/^\/\/# sourceMappingURL=.*$/gm, '');
  });
  const target = path.join(DIST, 'vendor/alphatab/tabViewer.js');
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(target, `(function () {\n"use strict";\n${parts.join('\n')}\n})();\n`);
} else {
  missing.push('the compiled ts/practiceTool/tab (run npm run build)');
}

console.log(`[copy-vendor] copied ${copied}/${FILES.length} vendor files into dist/`);

if (missing.length > 0) {
  console.error(`[copy-vendor] missing (run npm install): ${missing.join(', ')}`);
  process.exitCode = 1;
}
