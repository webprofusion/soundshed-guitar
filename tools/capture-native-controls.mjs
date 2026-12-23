#!/usr/bin/env node
/**
 * Reads how each theme draws the effect editor's controls (the knob, the switch, the tabs, a
 * group's box, a control's label and value, the effect panel itself) from the web UI's own CSS,
 * and writes them for the native UI (Nano Q) into core/src/uiclient/ThemeControls.generated.h.
 *
 *   node tools/capture-native-controls.mjs           # rewrite the header
 *   node tools/capture-native-controls.mjs --check   # fail if the header is out of date
 *
 * The styles are the browser's own: a headless Chrome or Edge (CHROME_PATH, else the usual
 * places) lays out the effect panel's markup with every stylesheet the page links, under each
 * theme's body classes, and the computed styles are read back. So a theme's skin rules (a knob
 * picture, a pointer's size, a switch's slot) carry over as they are written, with no copy of
 * them kept by hand. Lengths are in CSS pixels at the web UI's sizes (a 38 px knob), and colours
 * as 0xAARRGGBB, every background flattened to a top and a bottom colour.
 *
 * --check (npm run verify, CI) reads the styles again and fails if the header differs, so a CSS
 * change that moves a control's look is caught, and one that doesn't is let through. Lengths are
 * kept to a hundredth of a pixel, under what layout rounding varies by. Requires Node 22+ (the
 * WebSocket global).
 */
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { linkedSheets } from './theme-css.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const UI = path.join(ROOT, 'core', 'ui');
const OUT = path.join(ROOT, 'core', 'src', 'uiclient', 'ThemeControls.generated.h');
const RUST_OUT = path.join(ROOT, 'nano-rune', 'src', 'theme_controls.generated.rs');
const require = createRequire(import.meta.url);
const MANIFEST = require(path.join(UI, 'scripts', 'themes-manifest.js')).loadThemes();
const { applyThemeStylesheets } = require(path.join(UI, 'scripts', 'assemble-html.js'));
const SHEETS = linkedSheets(UI, applyThemeStylesheets);

const CHECK = process.argv.includes('--check');

// The effect panel's markup, inside the ancestors the web UI puts it in (so rules scoped by them
// apply): a plot's card, the tabs, and a group with a switch (on and off) and a knob. Round it,
// in their own places: the preset's display and its keys, two of the chain's modules (one
// chosen), a dialog's keys (plain, latched, primary) and the footer's tempo.
const FIXTURE = `<!doctype html><html class="is-active"><head><meta charset="utf-8">
<base href="${pathToFileURL(UI).href}/">
${SHEETS.map((s) => `<link rel="stylesheet" href="css/${s}">`).join('\n')}
<style>*, *::before, *::after { transition: none !important; animation: none !important; }</style>
</head><body class="is-standalone"><div id="app" class="prevent-select">
<header class="icon-bar film-grain"></header>
<section class="control-bar film-grain"><div class="control-bar-group"><div class="vu-meter"><span class="vu-readout">-∞ dB</span>
<div class="vu-segments"><div class="vu-seg"></div></div><div class="vu-gauge"><div class="vu-needle"></div></div></div></div>
<div class="control-bar-group preset-group"><div class="preset-row preset-toolbar-row"><div class="preset-toolbar"><div class="preset-toolbar-group">
<button class="preset-action-btn" id="tool-key" type="button">Edit</button></div></div></div>
<div class="preset-row preset-selector-row"><button class="nav-btn preset-nav-btn" id="nav-key" type="button"></button>
<div class="preset-selector" id="preset-selector"><button class="preset-favorite" type="button"></button>
<button class="preset-chooser-label" id="preset-chooser-label" type="button">Default Preset</button>
<span class="preset-selector-status" id="preset-selector-status">Factory</span></div></div></div></section>
<div class="signal-path-stage" style="position: relative;"><section class="signal-path-bar film-grain" id="signal-path-bar">
<div class="signal-path-nodes" id="signal-path-nodes">
<div class="signal-node amp" id="node-plain" tabindex="0"><div class="node-icon"></div><div class="node-info"><div class="node-name">Amp</div><div class="node-type">Heavy American</div></div></div>
<div class="signal-node amp selected" id="node-selected" tabindex="0"><div class="node-icon"></div><div class="node-info"><div class="node-name">Amp</div><div class="node-type">Heavy American</div></div></div>
<div class="signal-node delay" id="node-plain-2" tabindex="0"><div class="node-icon"></div><div class="node-info"><div class="node-name">Delay</div><div class="node-type">Tape</div></div></div>
<div class="signal-node delay selected" id="node-selected-2" tabindex="0"><div class="node-icon"></div><div class="node-info"><div class="node-name">Delay</div><div class="node-type">Tape</div></div></div>
</div></section></div>
<main class="main-content film-grain">
<div class="key-samples"><button class="btn" id="key-plain" type="button">Cancel</button><button class="btn active" id="key-on" type="button">On</button>
<button class="btn btn-primary" id="key-primary" type="button">Save</button></div>
<div id="panel-visualizer" class="tab-panel active"><div class="visualization-panel">
<div id="effect-visualization" class="effect-visualization has-selection has-equipment-image">
<section id="node-params-panel" class="node-params-panel visible"><div class="node-params-body">
<section class="default-effect-shell">
<div class="default-effect-shell-header"><div class="default-effect-shell-identity"><div class="default-effect-shell-titles">
<div class="default-effect-shell-title"><span class="default-effect-shell-title-text">Heavy American</span></div></div></div></div>
<div class="default-effect-shell-content has-equipment-image">
<aside class="default-effect-shell-equipment-panel"></aside>
<div class="default-effect-shell-main">
<div class="eq-visualizer"><div class="eq-visualizer-header"><span>EQ Curve</span><span class="eq-visualizer-range">±18 dB</span></div><canvas class="eq-curve-canvas"></canvas></div>
<div class="default-effect-section default-effect-section-controls">
<div class="node-param-tabs"><button class="node-param-tab is-active">Main</button><button class="node-param-tab">Advanced</button></div>
<div class="node-param-tab-panels"><div class="node-param-tab-panel is-active"><div class="params-controls">
<div class="node-param-group-block"><div class="node-param-group-title">Input</div><div class="node-param-group-items">
<div class="node-param-group"><span class="node-param-label">Voice</span><label class="toggle-switch" id="sw-on"><input type="checkbox" checked><span class="toggle-slider"></span></label><span class="node-param-value">On</span></div>
<div class="node-param-group"><span class="node-param-label">Bright</span><label class="toggle-switch" id="sw-off"><input type="checkbox"><span class="toggle-slider"></span></label><span class="node-param-value">Off</span></div>
<div class="node-param-group"><span class="node-param-label">Gain</span><div class="knob node-param-knob" style="--knob-pct: 0.5"><div class="knob-indicator"></div></div><span class="node-param-value">0.50</span></div>
</div></div></div></div></div></div></div></div></section></div></section></div></div></div></main>
<footer class="footer-bar film-grain"><button class="footer-btn bpm-display metronome-only" id="bpm" type="button">120.0 BPM</button></footer>
<div class="modal" style="display: block"><div class="modal-content"><div class="modal-header"><h3>Settings</h3></div></div></div>
</div></body></html>`;

// Runs in the page: the computed styles of the fixture under the body classes given.
const READ = String.raw`async (classes) => {
  document.body.className = 'is-standalone ' + classes.join(' ');
  const cs = (el, pseudo) => getComputedStyle(el, pseudo || null);
  const px = (v) => (v === 'auto' || v === 'none' || v === '' ? 0 : parseFloat(v) || 0);
  const colour = (text) => {
    text = (text || '').trim();
    let m = text.match(/^rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?\)$/);
    if (m) return [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]];
    m = text.match(/^color\(srgb ([\d.e-]+) ([\d.e-]+) ([\d.e-]+)(?: \/ ([\d.]+))?\)$/);
    if (m) return [m[1] * 255, m[2] * 255, m[3] * 255, m[4] === undefined ? 1 : +m[4]];
    return [0, 0, 0, 0];
  };
  const COLOUR = /(?:rgba?|color)\([^)]*\)/g;
  const over = (top, under) => {
    const a = top[3] + under[3] * (1 - top[3]);
    if (a <= 0) return [0, 0, 0, 0];
    return [0, 1, 2].map((i) => (top[i] * top[3] + under[i] * under[3] * (1 - top[3])) / a).concat(a);
  };
  // Splits a computed list (backgrounds, shadows) at its top-level commas.
  const layers = (text) => {
    const out = []; let depth = 0, start = 0;
    for (let i = 0; i < text.length; i++) {
      if (text[i] === '(') depth++;
      else if (text[i] === ')') depth--;
      else if (text[i] === ',' && depth === 0) { out.push(text.slice(start, i).trim()); start = i + 1; }
    }
    out.push(text.slice(start).trim());
    return out.filter((s) => s && s !== 'none');
  };
  // A background as a top and a bottom colour: its gradients' first and last stops laid over its
  // colour, the topmost layer last. A radial gradient is kept as its stops, and a picture's url.
  const fill = (el, pseudo) => {
    const s = cs(el, pseudo);
    const base = colour(s.backgroundColor);
    let top = base, bottom = base, image = '', radial = null;
    const bg = layers(s.backgroundImage).reverse();
    for (const layer of bg) {
      const url = layer.match(/^url\("?([^")]+)"?\)/);
      if (url) { image = url[1]; continue; }
      const stops = [...layer.matchAll(new RegExp(COLOUR.source + '(?:\\s+([\\d.]+)%)?', 'g'))]
        .map((m) => ({ c: colour(m[0].replace(/\s+[\d.]+%$/, '')), at: m[1] === undefined ? null : +m[1] / 100 }));
      if (!stops.length) continue;
      if (layer.startsWith('radial-gradient')) {
        const at = layer.match(/at (?:([\d.]+)%|center) (?:([\d.]+)%|center)/);
        radial = { x: at && at[1] ? +at[1] / 100 : 0.5, y: at && at[2] ? +at[2] / 100 : 0.5, stops };
        top = over(stops[0].c, top); bottom = over(stops[stops.length - 1].c, bottom);
        continue;
      }
      top = over(stops[0].c, top); bottom = over(stops[stops.length - 1].c, bottom);
    }
    return { top, bottom, image, radial };
  };
  const shadows = (text) => layers(text).map((l) => {
    const c = colour((l.match(COLOUR) || [''])[0]);
    const n = l.replace(COLOUR, '').replace('inset', '').trim().split(/\s+/).map(px);
    return { colour: c, x: n[0] || 0, y: n[1] || 0, blur: n[2] || 0, spread: n[3] || 0, inset: /\binset\b/.test(l) };
  });
  const text = (el) => {
    const s = cs(el);
    return {
      colour: colour(s.color), size: px(s.fontSize), weight: +s.fontWeight,
      tracking: s.letterSpacing === 'normal' ? 0 : px(s.letterSpacing) / px(s.fontSize),
      upper: s.textTransform === 'uppercase', family: s.fontFamily.split(',')[0].replace(/["']/g, '').trim(),
    };
  };
  const box = (el, pseudo) => {
    const s = cs(el, pseudo);
    return { fill: fill(el, pseudo), border: px(s.borderTopWidth), borderColour: colour(s.borderTopColor),
      radius: px(s.borderTopLeftRadius), shadows: shadows(s.boxShadow) };
  };
  // A length or keyword along one axis: a fraction of the free room plus pixels.
  // The browser computes an edge offset as calc(): "right 9px" is calc(100% - 9px).
  const along = (token) => {
    const keyword = { left: 0, top: 0, center: 0.5, right: 1, bottom: 1 }[token];
    if (keyword !== undefined) return { f: keyword, px: 0 };
    const calc = token.match(/^calc\(([\d.]+)%\s*([+-])\s*([\d.]+)px\)$/);
    if (calc) return { f: +calc[1] / 100, px: (calc[2] === '-' ? -1 : 1) * +calc[3] };
    return token.endsWith('%') ? { f: parseFloat(token) / 100, px: 0 } : { f: 0, px: px(token) };
  };
  // Splits at spaces outside brackets.
  const words = (text) => {
    const out = []; let depth = 0, word = '';
    for (const ch of text.trim()) {
      if (ch === '(') depth++;
      else if (ch === ')') depth--;
      if (/\s/.test(ch) && depth === 0) { if (word) out.push(word); word = ''; } else word += ch;
    }
    if (word) out.push(word);
    return out;
  };
  // background-position (or a gradient's centre): "50% 100%", or edges with offsets
  // ("right 6px top 6px").
  const place = (text) => {
    const t = words(text || '50% 50%');
    if (t.length === 4) {
      const edge = (side, off) => {
        const o = along(off);
        return side === 'right' || side === 'bottom' ? { f: 1 - o.f, px: -o.px } : o;
      };
      const x = edge(t[0], t[1]), y = edge(t[2], t[3]);
      return { fx: x.f, px: x.px, fy: y.f, py: y.px };
    }
    const x = along(t[0]), y = along(t[1] ?? 'center');
    return { fx: x.f, px: x.px, fy: y.f, py: y.px };
  };
  // A length: its value and unit (0 px, 1 per cent, 2 auto).
  const length = (token) =>
    !token || token === 'auto' ? { v: 0, unit: 2 } : token.endsWith('%') ? { v: parseFloat(token), unit: 1 } : { v: px(token), unit: 0 };
  // A gradient's colour stops, each at a per cent or a pixel distance; stops without a place
  // are spread evenly between their neighbours, as CSS does.
  const stopsOf = (args) => {
    const out = [];
    for (const arg of args) {
      const found = arg.match(COLOUR);
      if (!found) continue;
      const c = colour(found[0]);
      const at = arg.replace(COLOUR, '').trim().split(/\s+/).filter(Boolean);
      if (!at.length) out.push({ c, at: null, px: false });
      for (const a of at) out.push({ c, at: a.endsWith('%') ? parseFloat(a) / 100 : px(a), px: !a.endsWith('%') });
    }
    if (out.length && out[0].at === null) out[0].at = 0;
    if (out.length && out[out.length - 1].at === null) out[out.length - 1].at = 1;
    for (let i = 1; i < out.length; i++) {
      if (out[i].at !== null) continue;
      let j = i;
      while (out[j].at === null) j++;
      for (let k = i; k < j; k++) out[k].at = out[i - 1].at + ((out[j].at - out[i - 1].at) * (k - i + 1)) / (j - i + 1);
      i = j;
    }
    return out;
  };
  // One colour fading over some pixels and then over the rest of the box: the native UIs place a
  // gradient's stops by one unit, so it becomes the band along the edge over the rest's own gradient.
  const splitMixedStops = (layer) => {
    const [a, b, c] = layer.stops;
    const rgb = (stop) => stop.c.slice(0, 3);
    if (layer.stops.length !== 3 || layer.repeating || !b.px || b.at <= 0 || c.px || c.at !== 1
      || rgb(a).join() !== rgb(b).join() || a.c[3] < b.c[3]) return [layer];
    const extra = b.c[3] < 1 ? 1 - (1 - a.c[3]) / (1 - b.c[3]) : 0;
    return [
      { ...layer, stops: [{ c: [...rgb(a), extra], at: 0, px: true }, { c: [...rgb(a), 0], at: b.at, px: true }] },
      { ...layer, stops: [{ c: b.c, at: 0, px: false }, c] },
    ];
  };
  // A picture multiplied by a near-grey is close to that grey's darkest channel as black over the
  // picture, with the rest of the colour as a tint that is right on a light grey.
  const multiplyWash = (base) => {
    const least = Math.min(...base.slice(0, 3)) / 255;
    const tint = base.slice(0, 3).map((v) => (least < 1 ? Math.min(255, (0.82 * (v - 255 * least)) / (1 - least)) : 0));
    const c = [...tint, 1 - least];
    return { kind: 1, ...place('0% 0%'), mode: 0, w: length('auto'), h: length('auto'), repeatX: true, repeatY: true,
      angle: 180, repeating: false, stops: [{ c, at: 0, px: false }, { c, at: 1, px: false }] };
  };
  // Every layer of an element's background, top layer first: pictures with their place, size
  // and tiling, linear and radial gradients with their stops, and the colour under them all.
  const backdrop = (el, pseudo) => {
    const s = cs(el, pseudo);
    const pos = layers(s.backgroundPosition), size = layers(s.backgroundSize), rep = layers(s.backgroundRepeat);
    const out = layers(s.backgroundImage).map((layer, i) => {
      // Where a layer sits and how it tiles: a picture's, and a linear gradient's too (a band
      // sized and placed along an edge, say). Auto on a gradient is the whole box.
      const sz = (size[i % size.length] || 'auto').trim();
      const wh = sz.split(/\s+/);
      const r = (rep[i % rep.length] || 'repeat').trim().split(/\s+/);
      const rx = r[0] === 'repeat' || r[0] === 'repeat-x', ry = r[0] === 'repeat' || r[0] === 'repeat-y' || r[1] === 'repeat';
      const tile = { ...place(pos[i % pos.length]),
        mode: sz === 'cover' ? 1 : sz === 'contain' ? 2 : 0, w: length(wh[0]), h: length(wh[1] ?? 'auto'),
        repeatX: r.length === 2 ? r[0] === 'repeat' : rx, repeatY: r.length === 2 ? r[1] === 'repeat' : ry };
      const url = layer.match(/^url\("?([^")]+)"?\)/);
      if (url) return { kind: 0, image: url[1], ...tile };
      const g = layer.match(/^(repeating-)?(linear|radial)-gradient\((.*)\)$/s);
      if (!g) return { kind: -1, text: layer };
      const args = layers(g[3]);
      if (g[2] === 'linear') {
        let angle = 180;
        const first = args[0];
        const turn = { 'to top': 0, 'to right': 90, 'to bottom': 180, 'to left': 270 };
        if (/^-?[\d.]+deg$/.test(first)) { angle = parseFloat(first); args.shift(); }
        else if (turn[first] !== undefined) { angle = turn[first]; args.shift(); }
        return { kind: 1, ...tile, angle, repeating: !!g[1], stops: stopsOf(args) };
      }
      // radial-gradient([<size>] [at <position>], stops): an ellipse, sized in per cent or px.
      let shape = '';
      if (!new RegExp(COLOUR.source).test(args[0])) shape = args.shift();
      const [sizePart, atPart] = shape.split(/\s*\bat\b\s*/);
      const dims = (sizePart || '').split(/\s+/).filter((t) => /^[\d.]+(%|px)$/.test(t));
      return { kind: 2, repeating: !!g[1], ...place(atPart || '50% 50%'),
        w: length(dims[0] ?? '70.71%'), h: length(dims[1] ?? dims[0] ?? '70.71%'), stops: stopsOf(args) };
    });
    const base = colour(s.backgroundColor);
    const blend = layers(s.backgroundBlendMode || 'normal');
    return { colour: base, layers: out.flatMap((layer, i) => {
      if (layer.kind === 1) return splitMixedStops(layer);
      // A picture multiplied into the flat colour under it: the same as a wash of it over the picture.
      return blend[i % blend.length] === 'multiply' && i === out.length - 1 ? [multiplyWash(base), layer] : [layer];
    }) };
  };

  // How much larger a title is drawn than its size: font-size-adjust sets the x-height to a
  // share of the size (blackletter's x-height is small), so the face is scaled by that share
  // over its own x-height.
  const titleScale = async (el) => {
    const s = cs(el);
    if (!s.fontSizeAdjust || s.fontSizeAdjust === 'none') return 1;
    const font = s.fontWeight + ' 100px ' + s.fontFamily;
    await document.fonts.load(font);
    const ctx = document.createElement('canvas').getContext('2d');
    ctx.font = font;
    return parseFloat(s.fontSizeAdjust) / (ctx.measureText('x').actualBoundingBoxAscent / 100);
  };

  const knob = document.querySelector('.knob');
  const D = knob.getBoundingClientRect().width;
  const face = cs(knob, '::before'), tick = cs(knob, '::after');
  const ind = knob.querySelector('.knob-indicator'), is = cs(ind);
  const indFill = fill(ind);
  const indStops = [...is.backgroundImage.matchAll(new RegExp(COLOUR.source + '(?:\\s+([\\d.]+)%)?', 'g'))];
  // A pointer in two colours (a painted line that carries on engraved): where they change.
  let split = 1;
  for (let i = 1; i < indStops.length; i++) {
    if (indStops[i][1] !== undefined && indStops[i - 1][1] === indStops[i][1]) { split = +indStops[i][1] / 100; break; }
  }
  const pointer = {
    top: px(is.top), width: px(is.width), height: px(is.height), radius: px(is.borderTopLeftRadius),
    colour: split < 1 ? colour(indStops[0][0].replace(/\s+[\d.]+%$/, '')) : indFill.top,
    colourBelow: split < 1 ? indFill.bottom : indFill.top, split, shadows: shadows(is.boxShadow),
  };
  const switches = ['sw-off', 'sw-on'].map((id) => {
    const slider = document.querySelector('#' + id + ' .toggle-slider');
    const sw = document.getElementById(id).getBoundingClientRect();
    const thumb = cs(slider, '::before');
    return { width: sw.width, height: sw.height, slot: box(slider), thumb: box(slider, '::before'),
      thumbSize: px(thumb.width), thumbInset: px(thumb.left) };
  });
  const tabs = document.querySelectorAll('.node-param-tab');
  const shell = document.querySelector('.default-effect-shell');
  // Cheeks: a theme's ::before and ::after on the effect panel, set outside its sides (Studio
  // 1973's walnut). Only drawn pieces count, not a pseudo-element used for something else.
  const panel = document.getElementById('node-params-panel');
  const cheek = (pseudo) => {
    const s = cs(panel, pseudo);
    return s.content !== 'none' && s.position === 'absolute' && px(s.width) > 0 && px(pseudo === '::before' ? s.left : s.right) < 0;
  };
  const NONE = { colour: [0, 0, 0, 0], layers: [] };
  // A key: its box, the side wall it stands on (its box-shadow's hard bands straight down, top
  // to bottom: how far it stands proud), its legend's ink and its background's layers. \`look\`
  // is what it computes to, for telling a theme's own keys from its base theme's. Of two or more
  // bands, the last is the wall's edge (nodes.css's --node-wall-edge, a key's dark foot): a hard
  // line of its own, so the wall reads as a box's side and not as a shadow fading out.
  const key = (el) => {
    const s = cs(el);
    const all = shadows(s.boxShadow);
    const walls = all.filter((w) => !w.inset && w.blur === 0 && w.x === 0 && w.spread === 0 && w.y > 0 && w.colour[3] > 0)
      .sort((a, b) => a.y - b.y);
    const b = box(el);
    b.shadows = all.filter((w) => !walls.includes(w));
    const n = walls.length;
    const none = [0, 0, 0, 0];
    return { box: b, wall: n ? walls[n - 1].y : 0, wallTop: walls[0]?.colour ?? none,
      wallBottom: (n > 1 ? walls[n - 2] : walls[0])?.colour ?? none,
      wallEdge: n > 1 ? walls[n - 1].y - walls[n - 2].y : 0, wallEdgeColour: n > 1 ? walls[n - 1].colour : none,
      press: px(words(s.translate || '')[1] || '0'),
      ink: colour(s.color), backdrop: backdrop(el),
      look: [s.backgroundImage, s.backgroundColor, s.boxShadow, s.borderTopColor, s.borderTopLeftRadius, s.color].join('|') };
  };
  // A display (the preset's name, the tempo): its box, its ink and type, and the glow round its
  // lettering (its first text-shadow).
  const display = (el, label) => {
    const k = key(el), t = cs(label);
    const glow = layers(t.textShadow)[0] || '';
    const g = glow.replace(COLOUR, '').trim().split(/\s+/).map(px);
    return { ...k, text: text(label), glow: colour((glow.match(COLOUR) || [''])[0]), glowX: g[0] || 0, glowY: g[1] || 0,
      glowBlur: g[2] || 0, look: k.look + '|' + [t.color, t.textShadow].join('|') };
  };
  // A module, and another of a different category beside it: where their borders match, the
  // theme draws its own border in place of the category's.
  const nodeOf = (el, other) => {
    const k = key(el);
    return { ...k, name: text(el.querySelector('.node-name')), detail: colour(cs(el.querySelector('.node-type')).color),
      icon: box(el.querySelector('.node-icon')), fixedBorder: cs(el).borderTopColor === cs(other).borderTopColor };
  };
  // The level meters' needle gauge, where a theme shows one in place of the ladder: its face
  // picture and its size as laid out (zoom included).
  const gaugeEl = document.querySelector('.vu-gauge');
  const gaugeFace = cs(gaugeEl).display !== 'none' && cs(gaugeEl).backgroundImage.match(/url\("?([^")]+)"?\)/);
  const gaugeBox = gaugeEl.getBoundingClientRect();
  return {
    gauge: gaugeFace ? { face: gaugeFace[1], width: gaugeBox.width, height: gaugeBox.height } : null,
    knob: {
      size: D, inset: px(face.top), face: box(knob, '::before'), pointer,
      tick: { colour: colour(tick.backgroundColor), width: px(tick.width), height: px(tick.height), bottom: px(tick.bottom) },
    },
    label: text(document.querySelector('.node-param-label')),
    value: text(document.querySelector('.node-param-value')),
    switchOff: switches[0], switchOn: switches[1],
    tab: text(tabs[1]), tabActive: text(tabs[0]), tabLine: colour(cs(tabs[0]).borderBottomColor),
    tabLineWidth: px(cs(tabs[0]).borderBottomWidth), tabRule: colour(cs(tabs[0].parentElement).borderBottomColor),
    group: box(document.querySelector('.node-param-group-block')),
    groupTitle: text(document.querySelector('.node-param-group-title')),
    shell: box(shell), section: box(document.querySelector('.default-effect-section-controls')),
    art: box(document.querySelector('.default-effect-shell-equipment-panel')),
    card: box(document.querySelector('.eq-visualizer')), cardPadding: px(cs(document.querySelector('.eq-visualizer')).paddingTop),
    cardTitle: text(document.querySelector('.eq-visualizer-header > span')),
    cardRange: text(document.querySelector('.eq-visualizer-range')),
    plot: box(document.querySelector('.eq-curve-canvas')),
    body: text(document.body),
    title: text(document.querySelector('.default-effect-shell-title-text')),
    titleScale: await titleScale(document.querySelector('.default-effect-shell-title-text')),
    keys: {
      plain: key(document.getElementById('key-plain')), on: key(document.getElementById('key-on')),
      primary: key(document.getElementById('key-primary')), tool: key(document.getElementById('tool-key')),
      nav: key(document.getElementById('nav-key')),
    },
    nodes: {
      plain: nodeOf(document.getElementById('node-plain'), document.getElementById('node-plain-2')),
      selected: nodeOf(document.getElementById('node-selected'), document.getElementById('node-selected-2')),
    },
    presetDisplay: display(document.getElementById('preset-selector'), document.getElementById('preset-chooser-label')),
    tempo: display(document.getElementById('bpm'), document.getElementById('bpm')),
    cheekWidth: cheek('::before') ? px(cs(panel, '::before').width) : 0,
    cheekRadius: cheek('::before') ? px(cs(panel, '::before').borderTopLeftRadius) : 0,
    backdrops: {
      header: backdrop(document.querySelector('.icon-bar')),
      controlBar: backdrop(document.querySelector('.control-bar')),
      chain: backdrop(document.querySelector('.signal-path-bar')),
      main: backdrop(document.querySelector('.main-content')),
      stage: backdrop(document.getElementById('panel-visualizer')),
      footer: backdrop(document.querySelector('.footer-bar')),
      shell: backdrop(shell),
      modal: backdrop(document.querySelector('.modal-content')),
      modalHeader: backdrop(document.querySelector('.modal-header')),
      cheekLeft: cheek('::before') ? backdrop(panel, '::before') : NONE,
      cheekRight: cheek('::after') ? backdrop(panel, '::after') : NONE,
    },
  };
}`;

function findBrowser() {
  const candidates = [
    process.env.CHROME_PATH,
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
  ];
  const found = candidates.find((c) => c && fs.existsSync(c));
  if (!found) throw new Error('No Chrome or Edge found: set CHROME_PATH');
  return found;
}

async function capture() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'native-controls-'));
  const page = path.join(dir, 'fixture.html');
  fs.writeFileSync(page, FIXTURE);
  const browser = spawn(
    findBrowser(),
    [
      '--headless=new',
      '--remote-debugging-port=0',
      `--user-data-dir=${path.join(dir, 'profile')}`,
      '--allow-file-access-from-files',
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-gpu',
      // CI's Linux runners give no user namespaces for Chrome's sandbox; this page is our own.
      ...(process.platform === 'linux' ? ['--no-sandbox'] : []),
      'about:blank',
    ],
    { stdio: ['ignore', 'ignore', 'pipe'] },
  );
  try {
    const wsBrowser = await new Promise((ok, fail) => {
      let err = '';
      const timer = setTimeout(() => fail(new Error(`the browser gave no debug address: ${err}`)), 20000);
      browser.stderr.on('data', (d) => {
        err += d;
        const m = err.match(/DevTools listening on (ws:\/\/\S+)/);
        if (m) {
          clearTimeout(timer);
          ok(m[1]);
        }
      });
      browser.on('exit', (code) => fail(new Error(`the browser exited (${code}): ${err}`)));
    });
    const port = new URL(wsBrowser).port;
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const target = targets.find((t) => t.type === 'page');
    const socket = new WebSocket(target.webSocketDebuggerUrl);
    let nextId = 1;
    const pending = new Map();
    const waiters = [];
    socket.addEventListener('message', (e) => {
      const msg = JSON.parse(e.data);
      if (msg.id && pending.has(msg.id)) {
        const w = pending.get(msg.id);
        pending.delete(msg.id);
        msg.error ? w.reject(new Error(JSON.stringify(msg.error))) : w.resolve(msg.result);
      } else if (msg.method) {
        for (const w of waiters.splice(0)) w(msg);
      }
    });
    await new Promise((ok, fail) => {
      socket.addEventListener('open', ok, { once: true });
      socket.addEventListener('error', fail, { once: true });
    });
    const send = (method, params = {}) =>
      new Promise((resolve, reject) => {
        const id = nextId++;
        pending.set(id, { resolve, reject });
        socket.send(JSON.stringify({ id, method, params }));
      });
    await send('Page.enable');
    await send('Emulation.setDeviceMetricsOverride', { width: 1704, height: 929, deviceScaleFactor: 1, mobile: false });
    const loaded = new Promise((ok) => {
      const wait = (msg) => (msg.method === 'Page.loadEventFired' ? ok() : waiters.push(wait));
      waiters.push(wait);
    });
    await send('Page.navigate', { url: pathToFileURL(page).href });
    await loaded;
    await send('Runtime.evaluate', { expression: 'document.fonts.ready', awaitPromise: true });
    const out = {};
    for (const theme of MANIFEST.THEMES) {
      const r = await send('Runtime.evaluate', {
        expression: `(${READ})(${JSON.stringify(theme.classes)})`,
        returnByValue: true,
        awaitPromise: true,
      });
      if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails).slice(0, 600));
      out[theme.id] = r.result.value;
    }
    socket.close();
    return out;
  } finally {
    // The profile can stay locked for a moment after the browser goes; a temporary folder left
    // behind is no reason to fail the run.
    await new Promise((ok) => browser.once('exit', ok).kill() || ok());
    try {
      fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
    } catch {
      // left for the system's temp cleanup
    }
  }
}

// ── The header ──

const hex = ([r, g, b, a]) => {
  const c = (v) => Math.max(0, Math.min(255, Math.round(v)));
  return `0x${[c(a * 255), c(r), c(g), c(b)].map((v) => v.toString(16).padStart(2, '0')).join('').toUpperCase()}`;
};
const num = (v) => {
  const s = (Math.round(v * 100) / 100).toString();
  return `${s.includes('.') ? s : `${s}.0`}f`;
};
const str = (s) => JSON.stringify(s ?? '');
/** A picture's path under core/ui (the native UI's asset root), or "" for none. */
const asset = (url) => {
  if (!url) return '""';
  const file = fileURLToPath(url);
  const rel = path.relative(UI, file).split(path.sep).join('/');
  if (rel.startsWith('..')) throw new Error(`picture outside core/ui: ${file}`);
  return str(rel);
};

/** The box-shadow layers a native box draws: an outer ring (spread, no blur) and the insets. */
function shadowFields(shadows) {
  const ring = shadows.find((s) => !s.inset && s.spread > 0 && s.blur === 0 && s.x === 0 && s.y === 0);
  const drop = shadows.find((s) => !s.inset && s !== ring);
  const hi = shadows.find((s) => s.inset && s.y > 0 && s.blur <= 1);
  const lo = shadows.find((s) => s.inset && s.y < 0);
  return [
    `${num(ring?.spread ?? 0)}, ${hex(ring?.colour ?? [0, 0, 0, 0])}`,
    `${hex(drop?.colour ?? [0, 0, 0, 0])}, ${num(drop?.y ?? 0)}, ${num(drop?.blur ?? 0)}`,
    `${hex(hi?.colour ?? [0, 0, 0, 0])}, ${hex(lo?.colour ?? [0, 0, 0, 0])}`,
  ].join(', ');
}

const boxInit = (b) =>
  `{${hex(b.fill.top)}, ${hex(b.fill.bottom)}, ${num(b.border)}, ${hex(b.borderColour)}, ${num(b.radius)}, ${shadowFields(b.shadows)}}`;
const textInit = (t) =>
  `{${hex(t.colour)}, ${num(t.size)}, ${t.weight}, ${num(t.tracking)}, ${t.upper}, ${str(t.family)}}`;

// The surfaces whose backgrounds are captured, in ControlSkin::Backdrops' order.
const SURFACES = ['header', 'controlBar', 'chain', 'main', 'stage', 'footer', 'shell', 'modal', 'modalHeader', 'cheekLeft', 'cheekRight',
  'keyPlain', 'keyOn', 'keyPrimary', 'keyTool', 'keyNav', 'nodePlain', 'nodeSelected', 'presetDisplay', 'tempo'];

/** The keys', modules' and displays' backgrounds join the surfaces' (under the names above). */
function withPieceBackdrops(c) {
  const b = c.backdrops;
  b.keyPlain = c.keys.plain.backdrop; b.keyOn = c.keys.on.backdrop; b.keyPrimary = c.keys.primary.backdrop;
  b.keyTool = c.keys.tool.backdrop; b.keyNav = c.keys.nav.backdrop;
  b.nodePlain = c.nodes.plain.backdrop; b.nodeSelected = c.nodes.selected.backdrop;
  b.presetDisplay = c.presetDisplay.backdrop; b.tempo = c.tempo.backdrop;
  return c;
}

/**
 * Marks each key, module and display a theme draws its own way: one that computes to something
 * other than its base theme's (the theme its first class names: Studio 1973's is the dark
 * theme). The base themes' own are left to the native UI's plain look, except the light theme's
 * modules: the native UI's own module is a dark theme's, whose dark wall and heavy shadow read
 * as a smudge under a pale card, where the web UI's is a pale box.
 */
function markDrawn(captured) {
  for (const theme of MANIFEST.THEMES) {
    const base = captured[theme.classes[0].replace(/^theme-/, '')];
    const c = captured[theme.id];
    const drawn = (mine, theirs) => (mine.drawn = !!base && base !== c && mine.look !== theirs.look);
    for (const k of ['plain', 'on', 'primary', 'tool', 'nav']) drawn(c.keys[k], base?.keys[k] ?? c.keys[k]);
    for (const k of ['plain', 'selected']) {
      drawn(c.nodes[k], base?.nodes[k] ?? c.nodes[k]);
      if (base === c && theme.scheme === 'light') c.nodes[k].drawn = true;
    }
    drawn(c.presetDisplay, base?.presetDisplay ?? c.presetDisplay);
    drawn(c.tempo, base?.tempo ?? c.tempo);
  }
  return captured;
}
const MAX_STOPS = 4;
const ident = (id, name) => `kBackdrop_${id.replace(/-(\w)/g, (_, c) => c.toUpperCase())}_${name}`;
const lengthInit = (l) => `${num(l.v)}, ${l.unit}`;

function layerInit(layer) {
  if (layer.kind < 0) throw new Error(`a background layer the native UI cannot draw: ${layer.text}`);
  const stops = layer.stops ?? [];
  if (stops.length > MAX_STOPS) throw new Error(`a gradient with ${stops.length} stops; raise MAX_STOPS`);
  const stopInits = stops.map((st) => `{${hex(st.c)}, ${num(st.at)}, ${st.px}}`);
  const where = `${num(layer.fx)}, ${num(layer.px)}, ${num(layer.fy)}, ${num(layer.py)}`;
  const size = `${layer.mode ?? 0}, ${lengthInit(layer.w)}, ${lengthInit(layer.h)}`;
  return `{${layer.kind}, ${layer.kind === 0 ? asset(layer.image) : '""'}, ${where}, ${size}, ${!!layer.repeatX}, ${!!layer.repeatY}, ` +
    `${num(layer.angle ?? 0)}, ${!!layer.repeating}, ${stops.length}, {${stopInits.join(', ')}}}`;
}

/** The layer arrays the themes' backdrops point at, one per surface that has any. */
function backdropArrays(captured) {
  const out = [];
  for (const theme of MANIFEST.THEMES) {
    for (const name of SURFACES) {
      const b = captured[theme.id].backdrops[name];
      if (!b.layers.length) continue;
      out.push(`inline constexpr BackdropLayer ${ident(theme.id, name)}[] = {\n${b.layers.map((l) => `    ${layerInit(l)},`).join('\n')}\n};`);
    }
  }
  return out.join('\n');
}

const backdropInit = (id, name, b) =>
  b.layers.length ? `{${hex(b.colour)}, ${ident(id, name)}, ${b.layers.length}}` : `{${hex(b.colour)}, nullptr, 0}`;

const keyInit = (k) =>
  `{${!!k.drawn}, ${boxInit(k.box)}, ${num(k.wall)}, ${hex(k.wallTop)}, ${hex(k.wallBottom)}, ${num(k.wallEdge)}, ${hex(k.wallEdgeColour)}, ${num(k.press)}, ${hex(k.ink)}}`;
const nodeInit = (n) => `{${keyInit(n)}, ${textInit(n.name)}, ${hex(n.detail)}, ${boxInit(n.icon)}, ${n.fixedBorder}}`;
const displayInit = (d) =>
  `{${keyInit(d)}, ${textInit(d.text)}, ${hex(d.glow)}, ${num(d.glowX)}, ${num(d.glowY)}, ${num(d.glowBlur)}}`;

function themeInit(id, c) {
  const k = c.knob;
  const r = k.face.fill.radial;
  const stops = r ? r.stops : [];
  // A radial face: its centre, and its first and last stops (where the last one is reached).
  const radial = r
    ? `${num(r.x)}, ${num(r.y)}, ${hex(stops[0].c)}, ${hex(stops[stops.length - 1].c)}, ${num(stops[stops.length - 1].at ?? 1)}`
    : `0.5f, 0.5f, 0x00000000, 0x00000000, 1.0f`;
  const p = k.pointer;
  const sw = (s) => `{${num(s.width)}, ${num(s.height)}, ${boxInit(s.slot)}, ${boxInit(s.thumb)}, ${num(s.thumbSize)}, ${num(s.thumbInset)}}`;
  return [
    `    {${str(id)},`,
    `     {${num(k.size)}, ${num(k.inset)}, ${boxInit(k.face)}, ${asset(k.face.fill.image)}, ${radial},`,
    `      {${num(p.top)}, ${num(p.width)}, ${num(p.height)}, ${num(p.radius)}, ${hex(p.colour)}, ${hex(p.colourBelow)}, ${num(p.split)}, ${hex(p.shadows[0]?.colour ?? [0, 0, 0, 0])}, ${num(p.shadows[0]?.blur ?? 0)}},`,
    `      {${hex(k.tick.colour)}, ${num(k.tick.width)}, ${num(k.tick.height)}, ${num(k.tick.bottom)}}},`,
    `     ${textInit(c.label)},`,
    `     ${textInit(c.value)},`,
    `     ${sw(c.switchOff)},`,
    `     ${sw(c.switchOn)},`,
    `     {${textInit(c.tab)}, ${textInit(c.tabActive)}, ${hex(c.tabLine)}, ${num(c.tabLineWidth)}, ${hex(c.tabRule)}},`,
    `     ${boxInit(c.group)}, ${textInit(c.groupTitle)},`,
    `     ${boxInit(c.shell)}, ${boxInit(c.section)}, ${boxInit(c.art)},`,
    `     ${boxInit(c.card)}, ${num(c.cardPadding)}, ${textInit(c.cardTitle)}, ${textInit(c.cardRange)}, ${boxInit(c.plot)},`,
    `     ${textInit(c.body)}, ${textInit(c.title)}, ${num(c.titleScale)},`,
    `     ${num(c.cheekWidth)}, ${num(c.cheekRadius)},`,
    `     ${c.gauge ? asset(c.gauge.face) : '""'}, ${num(c.gauge?.width ?? 0)}, ${num(c.gauge?.height ?? 0)},`,
    // Continuation lines at nine spaces, where clang-format aligns them, so the header comes out
    // as tools/format-cpp.mjs leaves it and both checks pass.
    `     {${['plain', 'on', 'primary', 'tool', 'nav'].map((k) => keyInit(c.keys[k])).join(',\n         ')}},`,
    `     {${nodeInit(c.nodes.plain)},\n         ${nodeInit(c.nodes.selected)}},`,
    `     ${displayInit(c.presetDisplay)},`,
    `     ${displayInit(c.tempo)},`,
    `     {${SURFACES.map((name) => backdropInit(id, name, c.backdrops[name])).join(', ')}}},`,
  ].join('\n');
}

function header(captured) {
  return `#pragma once

// GENERATED by tools/capture-native-controls.mjs from the web UI's CSS (core/ui/css): do not edit.
//
// How each theme draws the effect editor's controls, as the browser computes them: lengths in CSS
// pixels at the web UI's sizes (a ${captured.dark.knob.size} px knob), colours 0xAARRGGBB, every
// background as a top and a bottom colour. A theme's look changes in its CSS; rerun the tool.

#include <cstdint>
#include <string_view>

namespace guitarfx::uiclient::theme
{
/// A filled box: its background (top to bottom), border, corner radius, and its box-shadow as a
/// native box draws one: a hard ring round it (a spread with no blur), a drop shadow, and an
/// inset line along its top and its bottom edge.
struct ControlBox
{
    std::uint32_t fillTop;
    std::uint32_t fillBottom;
    float border;
    std::uint32_t borderColour;
    float radius;
    float ring;
    std::uint32_t ringColour;
    std::uint32_t dropColour;
    float dropY;
    float dropBlur;
    std::uint32_t highlight;
    std::uint32_t shade;
};

/// A line of text: its ink, size, weight, letter spacing (in ems), capitals, and face.
struct ControlText
{
    std::uint32_t colour;
    float size;
    int weight;
    float tracking;
    bool upper;
    std::string_view family;
};

/// The pointer that turns: a bar from \`top\` down, about the knob's centre, in one colour or
/// two (\`colour\` above \`split\` of its length, \`colourBelow\` under it).
struct KnobPointer
{
    float top;
    float width;
    float height;
    float radius;
    std::uint32_t colour;
    std::uint32_t colourBelow;
    float split;
    std::uint32_t glow;
    float glowBlur;
};

/// The still mark under the knob, at six o'clock.
struct KnobTick
{
    std::uint32_t colour;
    float width;
    float height;
    float bottom;
};

/// The knob: its value ring (ThemeTokens' knobRing*) fills the \`inset\` between its edge and its
/// face; the face is a box, a picture (a path under the UI's assets) or a radial gradient.
struct KnobSkin
{
    float size;
    float inset;
    ControlBox face;
    std::string_view image;
    float radialX;
    float radialY;
    std::uint32_t radialInner;
    std::uint32_t radialOuter;
    float radialEnd;
    KnobPointer pointer;
    KnobTick tick;
};

/// A switch in one state: its slot and its thumb, the thumb's size and its inset from the slot.
struct SwitchSkin
{
    float width;
    float height;
    ControlBox slot;
    ControlBox thumb;
    float thumbSize;
    float thumbInset;
};

/// The effect editor's Main and Advanced tabs, the line under the chosen one, the rule under all.
struct TabSkin
{
    ControlText text;
    ControlText active;
    std::uint32_t line;
    float lineWidth;
    std::uint32_t rule;
};

/// One colour stop of a gradient: at a fraction of its length, or (\`px\`) a distance along it.
struct BackdropStop
{
    std::uint32_t colour;
    float at;
    bool px;
};

/// One layer of a background, as CSS draws it.
///  - A picture (kind 0), a path under the UI's assets, at \`placeX\` of the room left beside
///    it plus \`offsetX\` pixels (and the same down), sized as given (\`sizeMode\` 0: a width and
///    a height, each in pixels, per cent of the box or auto), to cover (1) or fit (2) the box,
///    tiled across and down as \`repeatX\` and \`repeatY\` say.
///  - A linear gradient (kind 1) at \`angle\` degrees (180 runs down), \`repeating\` or not,
///    placed, sized and tiled as a picture is; auto (and cover or fit) is the whole box.
///  - A radial gradient (kind 2): an ellipse centred \`placeX\` of the box across plus
///    \`offsetX\` (and the same down), \`width\` and \`height\` its radii, its last stop at its edge.
struct BackdropLayer
{
    int kind;
    std::string_view image;
    float placeX;
    float offsetX;
    float placeY;
    float offsetY;
    int sizeMode;
    float width;
    int widthUnit;
    float height;
    int heightUnit;
    bool repeatX;
    bool repeatY;
    float angle;
    bool repeating;
    int stopCount;
    BackdropStop stops[${MAX_STOPS}];
};

/// A surface's background: its colour, and its layers, the topmost first.
struct Backdrop
{
    std::uint32_t colour;
    const BackdropLayer* layers;
    int count;
};

/// The surfaces a theme dresses: the bars top to bottom (.icon-bar, .control-bar, the signal
/// chain's, .footer-bar), the page under every panel (.main-content), the play page behind the
/// effect (#panel-visualizer), the effect's shell, a dialog and its header, and the cheeks beside
/// the effect's panel; then the faces of its keys, the chain's modules and its displays (see
/// KeySkins, NodeSkins, DisplaySkin).
struct Backdrops
{
    Backdrop header;
    Backdrop controlBar;
    Backdrop chain;
    Backdrop main;
    Backdrop stage;
    Backdrop footer;
    Backdrop shell;
    Backdrop modal;
    Backdrop modalHeader;
    Backdrop cheekLeft;
    Backdrop cheekRight;
    Backdrop keyPlain;
    Backdrop keyOn;
    Backdrop keyPrimary;
    Backdrop keyTool;
    Backdrop keyNav;
    Backdrop nodePlain;
    Backdrop nodeSelected;
    Backdrop presetDisplay;
    Backdrop tempo;
};

/// A key as a theme draws it, where \`drawn\` (one the theme restyles from its base theme's; the
/// native UI keeps its own look for the rest): its box (its face's layers are a Backdrops
/// entry), the side wall it stands on (\`wall\` pixels: how far it stands proud; \`wallTop\` down
/// to \`wallBottom\`, then its last \`wallEdge\` pixels a hard line of \`wallEdgeColour\` along its
/// foot), how far down it is pressed (a latched key), and its legend's ink.
struct KeySkin
{
    bool drawn;
    ControlBox box;
    float wall;
    std::uint32_t wallTop;
    std::uint32_t wallBottom;
    float wallEdge;
    std::uint32_t wallEdgeColour;
    float press;
    std::uint32_t ink;
};

/// The keys: a dialog's (.btn), latched on (.btn.active), the confirming one (.btn-primary), the
/// preset toolbar's (.preset-action-btn) and the arrows either side of the preset
/// (.preset-nav-btn).
struct KeySkins
{
    KeySkin plain;
    KeySkin on;
    KeySkin primary;
    KeySkin tool;
    KeySkin nav;
};

/// One of the chain's modules (.signal-node): its cap as a key, its name's lettering, its
/// effect's ink, and the well its icon sits in. Its border is its category's colour, unless
/// \`fixedBorder\` (the cap's own border is the same for every category).
struct NodeSkin
{
    KeySkin face;
    ControlText name;
    std::uint32_t detail;
    ControlBox icon;
    bool fixedBorder;
};

struct NodeSkins
{
    NodeSkin plain;
    NodeSkin selected;
};

/// A display (the preset's name, .preset-selector; the tempo, .bpm-display): its window as a
/// key, the lettering in it, and the glow round the lettering (its first text-shadow).
struct DisplaySkin
{
    KeySkin face;
    ControlText text;
    std::uint32_t glow;
    float glowX;
    float glowY;
    float glowBlur;
};

// clang-format off
${backdropArrays(captured)}
// clang-format on

struct ControlSkin
{
    std::string_view id;
    KnobSkin knob;
    ControlText label;
    ControlText value;
    SwitchSkin switchOff;
    SwitchSkin switchOn;
    TabSkin tabs;
    ControlBox group;
    ControlText groupTitle;
    ControlBox shell;
    ControlBox section;
    ControlBox art;
    /// A plot's card (.eq-visualizer: the EQ curve, a cabinet's or pickup's response): its box and
    /// padding, the title and range over the plot, and the plot's own well.
    ControlBox card;
    float cardPadding;
    ControlText cardTitle;
    ControlText cardRange;
    ControlBox plot;
    /// The page's text (the body's face, weight and size), an effect's title, and how much
    /// larger than its size a title is drawn (its font-size-adjust over its face's x-height).
    ControlText body;
    ControlText title;
    float titleScale;
    /// Cheeks either side of the effect's panel, outside it (0 wide for none), their outer
    /// corners rounded; their backgrounds are backdrops.cheekLeft and cheekRight.
    float cheekWidth;
    float cheekRadius;
    /// The level meters as a needle gauge (Studio 1973's VU meters): the face picture, under the
    /// UI's assets, and its size; no picture for the web UI's ladder of segments. The needle's
    /// geometry is the face's (tools/studio-1973-theme-assets/vu-face.mjs).
    std::string_view gaugeFace;
    float gaugeWidth;
    float gaugeHeight;
    KeySkins keys;
    NodeSkins nodes;
    DisplaySkin presetDisplay;
    DisplaySkin tempo;
    /// The backgrounds of the bars, the page, the effect's panel and a dialog.
    Backdrops backdrops;
};

// clang-format off
inline constexpr ControlSkin kControlSkins[] = {
${MANIFEST.THEMES.map((t) => themeInit(t.id, captured[t.id])).join('\n')}
};
// clang-format on

/// The theme's controls by id; the first theme's for one it doesn't know.
inline const ControlSkin& FindControlSkin(std::string_view id) noexcept
{
    for (const auto& skin : kControlSkins)
    {
        if (skin.id == id)
        {
            return skin;
        }
    }

    return kControlSkins[0];
}
} // namespace guitarfx::uiclient::theme
`;
}

// ── Rust control skin emitter (nano-rune/src/theme_controls.generated.rs) ──

const rNum = (v) => {
  const s = (Math.round(v * 100) / 100).toString();
  return s.includes('.') ? s : `${s}.0`;
};
const rShadowFields = (shadows) => {
  const ring = shadows.find((s) => !s.inset && s.spread > 0 && s.blur === 0 && s.x === 0 && s.y === 0);
  const drop = shadows.find((s) => !s.inset && s !== ring);
  const hi = shadows.find((s) => s.inset && s.y > 0 && s.blur <= 1);
  const lo = shadows.find((s) => s.inset && s.y < 0);
  return (
    `ring: ${rNum(ring?.spread ?? 0)}, ring_colour: ${hex(ring?.colour ?? [0, 0, 0, 0])}, ` +
    `drop_colour: ${hex(drop?.colour ?? [0, 0, 0, 0])}, drop_y: ${rNum(drop?.y ?? 0)}, drop_blur: ${rNum(drop?.blur ?? 0)}, ` +
    `highlight: ${hex(hi?.colour ?? [0, 0, 0, 0])}, shade: ${hex(lo?.colour ?? [0, 0, 0, 0])}`
  );
};
const rBox = (b) =>
  `ControlBox { fill_top: ${hex(b.fill.top)}, fill_bottom: ${hex(b.fill.bottom)}, border: ${rNum(b.border)}, ` +
  `border_colour: ${hex(b.borderColour)}, radius: ${rNum(b.radius)}, ${rShadowFields(b.shadows)} }`;
const rText = (t) =>
  `ControlText { colour: ${hex(t.colour)}, size: ${rNum(t.size)}, weight: ${t.weight}, tracking: ${rNum(t.tracking)}, upper: ${t.upper}, family: ${str(t.family)} }`;
const rKey = (k) =>
  `KeySkin { drawn: ${!!k.drawn}, box_: ${rBox(k.box)}, wall: ${rNum(k.wall)}, wall_top: ${hex(k.wallTop)}, wall_bottom: ${hex(k.wallBottom)}, ` +
  `wall_edge: ${rNum(k.wallEdge)}, wall_edge_colour: ${hex(k.wallEdgeColour)}, press: ${rNum(k.press)}, ink: ${hex(k.ink)} }`;
const rNode = (n) =>
  `NodeSkin { face: ${rKey(n)}, name: ${rText(n.name)}, detail: ${hex(n.detail)}, icon: ${rBox(n.icon)}, fixed_border: ${n.fixedBorder} }`;
const rDisplay = (d) =>
  `DisplaySkin { face: ${rKey(d)}, text: ${rText(d.text)}, glow: ${hex(d.glow)}, glow_x: ${rNum(d.glowX)}, glow_y: ${rNum(d.glowY)}, glow_blur: ${rNum(d.glowBlur)} }`;
const rSnake = (s) => s.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toLowerCase();

function rLayer(layer) {
  const stops = layer.stops ?? [];
  const padded = Array.from({ length: MAX_STOPS }, (_, i) =>
    i < stops.length
      ? `BackdropStop { colour: ${hex(stops[i].c)}, at: ${rNum(stops[i].at)}, px: ${stops[i].px} }`
      : 'BackdropStop { colour: 0, at: 0.0, px: false }',
  );
  return (
    `BackdropLayer { kind: ${layer.kind}, image: ${layer.kind === 0 ? asset(layer.image) : '""'}, ` +
    `place_x: ${rNum(layer.fx)}, offset_x: ${rNum(layer.px)}, place_y: ${rNum(layer.fy)}, offset_y: ${rNum(layer.py)}, ` +
    `size_mode: ${layer.mode ?? 0}, width: ${rNum(layer.w.v)}, width_unit: ${layer.w.unit}, ` +
    `height: ${rNum(layer.h.v)}, height_unit: ${layer.h.unit}, repeat_x: ${!!layer.repeatX}, repeat_y: ${!!layer.repeatY}, ` +
    `angle: ${rNum(layer.angle ?? 0)}, repeating: ${!!layer.repeating}, stop_count: ${stops.length}, stops: [${padded.join(', ')}] }`
  );
}

function rustControls(captured) {
  const out = [
    '// GENERATED by tools/capture-native-controls.mjs from core/ui/css - do not edit by hand.',
    '// Regenerate with: node tools/capture-native-controls.mjs',
    '',
  ];
  for (const theme of MANIFEST.THEMES) {
    for (const name of SURFACES) {
      const b = captured[theme.id].backdrops[name];
      if (!b.layers.length) continue;
      const constName = ident(theme.id, name).toUpperCase();
      out.push(`pub const ${constName}: [BackdropLayer; ${b.layers.length}] = [`);
      for (const l of b.layers) out.push(`    ${rLayer(l)},`);
      out.push('];');
    }
  }
  out.push('', 'pub const CONTROL_SKINS: &[ControlSkin] = &[');
  for (const theme of MANIFEST.THEMES) {
    const id = theme.id;
    const c = captured[id];
    const k = c.knob;
    const r = k.face.fill.radial;
    const stops = r ? r.stops : [];
    const radial = r
      ? `radial_x: ${rNum(r.x)}, radial_y: ${rNum(r.y)}, radial_inner: ${hex(stops[0].c)}, radial_outer: ${hex(stops[stops.length - 1].c)}, radial_end: ${rNum(stops[stops.length - 1].at ?? 1)}`
      : 'radial_x: 0.5, radial_y: 0.5, radial_inner: 0x00000000, radial_outer: 0x00000000, radial_end: 1.0';
    const p = k.pointer;
    const sw = (s) =>
      `SwitchSkin { width: ${rNum(s.width)}, height: ${rNum(s.height)}, slot: ${rBox(s.slot)}, thumb: ${rBox(s.thumb)}, thumb_size: ${rNum(s.thumbSize)}, thumb_inset: ${rNum(s.thumbInset)} }`;
    const rBd = (name) => {
      const b = c.backdrops[name];
      const layers = b.layers.length ? `&${ident(id, name).toUpperCase()}` : '&[]';
      return `${rSnake(name)}: Backdrop { colour: ${hex(b.colour)}, layers: ${layers} }`;
    };
    out.push(
      '    ControlSkin {',
      `        id: ${str(id)},`,
      `        knob: KnobSkin { size: ${rNum(k.size)}, inset: ${rNum(k.inset)}, face: ${rBox(k.face)}, image: ${asset(k.face.fill.image)}, ${radial}, pointer: KnobPointer { top: ${rNum(p.top)}, width: ${rNum(p.width)}, height: ${rNum(p.height)}, radius: ${rNum(p.radius)}, colour: ${hex(p.colour)}, colour_below: ${hex(p.colourBelow)}, split: ${rNum(p.split)}, glow: ${hex(p.shadows[0]?.colour ?? [0, 0, 0, 0])}, glow_blur: ${rNum(p.shadows[0]?.blur ?? 0)} }, tick: KnobTick { colour: ${hex(k.tick.colour)}, width: ${rNum(k.tick.width)}, height: ${rNum(k.tick.height)}, bottom: ${rNum(k.tick.bottom)} } },`,
      `        label: ${rText(c.label)},`,
      `        value: ${rText(c.value)},`,
      `        switch_off: ${sw(c.switchOff)},`,
      `        switch_on: ${sw(c.switchOn)},`,
      `        tabs: TabSkin { text: ${rText(c.tab)}, active: ${rText(c.tabActive)}, line: ${hex(c.tabLine)}, line_width: ${rNum(c.tabLineWidth)}, rule: ${hex(c.tabRule)} },`,
      `        group: ${rBox(c.group)},`,
      `        group_title: ${rText(c.groupTitle)},`,
      `        shell: ${rBox(c.shell)},`,
      `        section: ${rBox(c.section)},`,
      `        art: ${rBox(c.art)},`,
      `        card: ${rBox(c.card)},`,
      `        card_padding: ${rNum(c.cardPadding)},`,
      `        card_title: ${rText(c.cardTitle)},`,
      `        card_range: ${rText(c.cardRange)},`,
      `        plot: ${rBox(c.plot)},`,
      `        body: ${rText(c.body)},`,
      `        title: ${rText(c.title)},`,
      `        title_scale: ${rNum(c.titleScale)},`,
      `        cheek_width: ${rNum(c.cheekWidth)},`,
      `        cheek_radius: ${rNum(c.cheekRadius)},`,
      `        gauge_face: ${c.gauge ? asset(c.gauge.face) : '""'},`,
      `        gauge_width: ${rNum(c.gauge?.width ?? 0)},`,
      `        gauge_height: ${rNum(c.gauge?.height ?? 0)},`,
      `        keys: KeySkins { plain: ${rKey(c.keys.plain)}, on: ${rKey(c.keys.on)}, primary: ${rKey(c.keys.primary)}, tool: ${rKey(c.keys.tool)}, nav: ${rKey(c.keys.nav)} },`,
      `        nodes: NodeSkins { plain: ${rNode(c.nodes.plain)}, selected: ${rNode(c.nodes.selected)} },`,
      `        preset_display: ${rDisplay(c.presetDisplay)},`,
      `        tempo: ${rDisplay(c.tempo)},`,
      `        backdrops: Backdrops { ${SURFACES.map(rBd).join(', ')} },`,
      '    },',
    );
  }
  out.push('];', '');
  return out.join('\n');
}

const captured = markDrawn(Object.fromEntries(Object.entries(await capture()).map(([id, c]) => [id, withPieceBackdrops(c)])));
if (process.argv.includes('--json')) {
  console.log(JSON.stringify(captured, null, 1));
  process.exit(0);
}
const text = header(captured);
const rustText = rustControls(captured);
const rel = path.relative(ROOT, OUT);
const relRust = path.relative(ROOT, RUST_OUT);
if (CHECK) {
  const have = fs.existsSync(OUT) ? fs.readFileSync(OUT, 'utf8').replace(/\r\n/g, '\n') : '';
  const haveRust = fs.existsSync(RUST_OUT) ? fs.readFileSync(RUST_OUT, 'utf8').replace(/\r\n/g, '\n') : '';
  if (have !== text || haveRust !== rustText) {
    console.error(`${rel} or ${relRust} no longer matches the CSS: run node tools/capture-native-controls.mjs`);
    process.exit(1);
  }
  console.log(`${rel} and ${relRust} are up to date.`);
} else {
  fs.writeFileSync(OUT, text);
  fs.writeFileSync(RUST_OUT, rustText);
  console.log(`Wrote ${rel} and ${relRust} (${MANIFEST.THEMES.length} themes).`);
}
