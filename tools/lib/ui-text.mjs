/**
 * Finds the user-visible English in the three UIs' sources. Used by tools/gen-ui-strings.mjs, which
 * counts the text still typed into code instead of kept in core/ui/data/strings/en.json.
 *
 * Every finder returns sites: { start, end, line, kind, parts, context }. `parts` alternates text
 * and { expr } (source code), so "Saved " + name is ["Saved ", { expr: "name" }].
 */

import { createRequire } from 'node:module';
import path from 'node:path';

import { ROOT } from './codegen.mjs';

const ts = createRequire(path.join(ROOT, 'core', 'ui', 'package.json'))('typescript');

export const textOf = (parts) => parts.map((p) => (typeof p === 'string' ? p : '\uE000')).join('');
/** The same with a plural chosen in code (`n === 1 ? " bar" : " bars"`) read as its second form. */
export const spokenOf = (parts) => parts.map((p) => (typeof p === 'string' ? p
  : /1\w*\s*[?{]\s*["'`]([^"'`]*)["'`]\s*(?::|\}\s*else\s*\{)\s*["'`]([^"'`]*)["'`]/.exec(p.expr)?.slice(1).find((t, i) => i === 1 || t.length > 1) ?? '\uE000')).join('');

const ENTITIES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0', hellip: '…', mdash: '—', ndash: '–', times: '×', middot: '·', bull: '•', rarr: '→', larr: '←', rsquo: '’', lsquo: '‘', ldquo: '“', rdquo: '”', deg: '°', uarr: '↑', darr: '↓', minus: '−', plusmn: '±', copy: '©', infin: '∞', Oslash: 'Ø' };
export const decodeEntities = (html) => html.replace(/&(?:#(\d+)|#x([0-9a-f]+)|(\w+));/gi, (whole, dec, hex, name) =>
  dec ? String.fromCodePoint(Number(dec)) : hex ? String.fromCodePoint(parseInt(hex, 16)) : ENTITIES[name] ?? whole);

/** Small words around a value: "3 models", "by Ann", "waiting 0:04". Units and code do not count. */
function isCounted(t) {
  if (!/\uE000/.test(t) || /^(left|top|width|height|opacity): |^\w+\(|[A-Za-z_0-9]\uE000|\uE000[A-Za-z_0-9]|[:=/.#_-]\uE000|\uE000[:=/.#_]|[{}<>;$\\="|[\]]/.test(t)) return false;
  const words = t.match(/(?<![A-Za-z-])[a-z]{2,}(?![A-Za-z-])/g) ?? [];
  return words.some((word) => !/^(ms|px|st|kb|mb|cm|mm|sec|min|max|none|solid|dashed|inset|auto|ease|linear|deg|to|at|of|var|rgba?|calc|url|smp|ch|vs)$/.test(word));
}

/** Reads as a phrase: two words or more, starting as a sentence or label does, or a counted one. */
export function isPhrase(text) {
  const t = text.trim();
  if (isCounted(t)) return true;
  if (/\w=(?:["']|$)/.test(t)) return false;
  if (!/[A-Za-z]{2}/.test(t) || !/\s/.test(t)) return false;
  if (/[{}]|;(?! [A-Za-z\u00d7\u2014"“])|=>|::|\\|^\S+\/\S+$|^[a-z-]+: /.test(t.replace(/\uE000/g, ''))) return false;
  // CSS function values (e.g. linear-gradient(...), translateX(...) rotate(...)) are never prose.
  if (/^(?:(?:repeating-)?(?:linear|radial|conic)-gradient|translate[XYZ3d]*|rotate[XYZ3d]*|scale[XYZ3d]*|skew[XY]?|matrix(?:3d)?|calc|url|var|rgba?|hsla?)\s*\(/i.test(t)) return false;
  return /^[\uE000\s"“‘(+\-−–•·\d%]*[A-Z]/.test(t) || (/\uE000/.test(t) && /[a-z]{2,}/.test(t) && !/[=<>_]/.test(t) && !/^[a-z]+\([^)]*\)$/.test(t) && !/^[\uE000\s.,%a-z-]{0,12}$/.test(t.replace(/\b(of|and|in|at|is|on|to)\b/g, 'AAAAAAAAAAAAA')));
}

/** Reads as a one-word label where the place says it is shown. */
export const isLabel = (text) => /^[\s\uE000]*[A-Z][A-Za-z'’/&+-]*(?:…|\.\.\.|:|\.)?[\s\uE000]*$/.test(text) && /[A-Za-z]{2}/.test(text);

export const lineOf = (text, at) => text.slice(0, at).split('\n').length;

// What reads as text but is a name something else goes by: fonts, HTTP, keyboard keys, MIDI, units,
// and words kept in saved data or compared, which stay as they are in any language.
const NAMES = new Set(('Inter,Oswald,Archivo,Fraunces,Georgia,Helvetica,Arial,Verdana,Consolas,Menlo,Segoe UI,Courier New,DejaVu Sans Mono,Content-Type,'
  + 'Content-Length,Cache-Control,GET,POST,PUT,DELETE,PATCH,Authorization,Accept,User-Agent,ArrowUp,ArrowDown,ArrowLeft,'
  + 'ArrowRight,Enter,Backspace,Escape,PageUp,PageDown,Insert,CapsLock,Meta,Space,Ctrl,Shift,Alt,Esc,Del,'
  + 'Hz,LUFS,BPM,NAM,AU,CLAP,PC,CC,PB,PBend,NoteOn,NoteOff,II,III,IV,VI,VII,I-V-vi-IV,WAV,CSV,JSON,LM,HM,ML,MR,ST,Ag,NSWorkspace,'
  + 'Elements,Soundshed,Frameworks,Preset-Archive-Session,Uncategorized,DesignType,Magnet,Gauge,Resistance,Bearer').split(','));
/** …and these are too in a table's first column or a path, though a button may also say them. */
const KEYS = new Set(['Tab', 'Home', 'End', 'Delete', 'Pause', 'Control', 'Resources']);
const STORED = /^=?:?(category|type|origin|mode|method|unit|font\w*|scope|source|id|key)$/i;
/** Calls in C++ or Rust that take a one-word literal as a name: a parameter, a header, a window class. */
const NATIVE_NAME = /^(http_request|\w*Request|get|write|FindParam|ParamOr|BandKey|SetString|objc_getClass|measure_text|font_descr|FormatTaperedValue|AccessShortcut|join|Named|insert)[({]/;

/** Whether a site a finder returned is text for the user, which belongs in the catalogue. */
export function isTypedText(site) {
  const text = textOf(site.parts).trim();
  if (NAMES.has(text) || /^[A-Z]:\\|^\.\S+$|^Bearer |; charset|^Mozilla|^Copyright \(c\)|^(Ctrl|Cmd)\+\S*$|^\S+\.(dll|exe|json|wav)$/.test(text)) return false;
  if (KEYS.has(text) && /^(\{0|push_back)/.test(site.context ?? '')) return false;
  if (/^[A-Za-z]+,\s*Inter$/.test(text) || (/^Content-|^[A-Z][a-z]+[A-Z]\w*$/.test(text) && !/ /.test(text))) return false;
  if (STORED.test(site.context ?? '')) return false;
  const native = site.kind === 'cpp' || site.kind.startsWith('rust');
  return !native || site.phrase || !NATIVE_NAME.test(site.context);
}

// ── HTML, in a page part or a TypeScript template ───────────────────

const TEXT_ATTRIBUTES = new Set(['title', 'aria-label', 'placeholder', 'alt', 'aria-description', 'aria-valuetext', 'aria-roledescription', 'data-tooltip', 'label']);

/**
 * The text runs and text attributes in `html`, where the characters U+E000 and up stand for
 * expressions. Returns [start, end] ranges into it, with whether each is an attribute.
 */
export function htmlRanges(html, isMarkupExpr = () => false) {
  const ranges = [];
  let at = 0;
  let skip = null;
  // A tag begun in an earlier literal: its attributes run up to the first ">".
  const rest = /^[^<>]*?\w=(?:"[^"]*"|'[^']*')[^<>]*(?:>|$)/.exec(html)?.[0];
  if (rest) {
    for (const m of rest.matchAll(/([a-z-]+)=(["'])([\s\S]*?)\2/gi)) {
      if (TEXT_ATTRIBUTES.has(m[1].toLowerCase())) ranges.push({ start: m.index + m[1].length + 2, end: m.index + m[1].length + 2 + m[3].length, attribute: true });
    }
    at = rest.length;
  }
  while (at < html.length) {
    if (html.startsWith('<!--', at)) { const e = html.indexOf('-->', at); at = e < 0 ? html.length : e + 3; continue; }
    if (html[at] === '<' && /[a-z/!]/i.test(html[at + 1] ?? '')) {
      let i = at + 1;
      let quote = '';
      for (; i < html.length; i++) {
        if (quote) { if (html[i] === quote) quote = ''; } else if (html[i] === '"' || html[i] === "'") quote = html[i]; else if (html[i] === '>') break;
      }
      const tag = html.slice(at, i);
      const name = /^<\/?([a-z0-9-]+)/i.exec(tag)?.[1]?.toLowerCase();
      if (skip) { if (tag.startsWith('</') && name === skip) skip = null; } else if (['style', 'script', 'svg'].includes(name) && !tag.startsWith('</') && !tag.endsWith('/')) skip = name;
      if (!tag.startsWith('</')) {
        for (const m of tag.matchAll(/([a-z-]+)=(["'])([\s\S]*?)\2/gi)) {
          if (TEXT_ATTRIBUTES.has(m[1].toLowerCase())) {
            const s = at + m.index + m[1].length + 2;
            ranges.push({ start: s, end: s + m[3].length, attribute: true });
          }
        }
      }
      at = i + 1;
      continue;
    }
    let e = at;
    while (e < html.length && !(html[e] === '<' && /[a-z/!]/i.test(html[e + 1] ?? ''))) e++;
    if (!skip) {
      let s = at;
      let f = e;
      const trim = () => {
        while (s < f && (/\s/.test(html[s]) || (html[s] >= '\uE000' && html[s] <= '\uF8FF' && isMarkupExpr(html.charCodeAt(s) - 0xe000)))) s++;
        while (f > s && (/\s/.test(html[f - 1]) || (html[f - 1] >= '\uE000' && html[f - 1] <= '\uF8FF' && isMarkupExpr(html.charCodeAt(f - 1) - 0xe000)))) f--;
      };
      trim();
      if (f > s) ranges.push({ start: s, end: f, attribute: false });
    }
    at = e;
  }
  return ranges.filter((r) => /[A-Za-z]{2}/.test(decodeEntities(html.slice(r.start, r.end)).replace(/[\uE000-\uF8FF]/g, ' ')));
}

export function findHtmlText(source) {
  return htmlRanges(source)
    .filter(({ start, end }) => !/^\{\{[^{}]*\}\}$/.test(source.slice(start, end)) && !/^(x|dB|Hz|ms|kHz|dBFS|dBu|BPM|st|cm)$/.test(source.slice(start, end)))
    .map((r) => ({
      ...r, line: lineOf(source, r.start), kind: 'html', context: r.attribute ? 'attribute' : 'text',
      parts: [decodeEntities(source.slice(r.start, r.end)).replace(/\s*\n\s*/g, ' ')],
    }));
}

// ── TypeScript ──────────────────────────────────────────────────────

const TS_NOT_TEXT_CALL = /^(includes|has|get|delete|startsWith|endsWith|indexOf|querySelector(All)?|closest|matches|addEventListener|removeEventListener|CustomEvent|Event|KeyboardEvent|createElement(NS)?|getElementById|setItem|getItem|removeItem|setProperty|getPropertyValue|log|warn|error|debug|info|RegExp|split|join|replace|replaceAll|test|exec|localeCompare|postMessage|dispatchEvent|tr|trHtml|uiIcon|fetch|URL|requestAnimationFrame|toLocaleString|DateTimeFormat|NumberFormat|assert|appendLog|logMessage|DOMException)$/;
const TS_SHOWN_PROPERTY = /^(textContent|innerText|innerHTML|title|label|description|message|text|hint|tooltip|placeholder|ariaLabel|"aria-label"|heading|help|caption|ok|cancel|confirm\w*|cancel\w*|body|empty|subtitle|displayName|shortLabel|longLabel|prompt|status|statusTitle|progress|error|note|summary|used|unused|inUseTitle|unusedTitle|approve|reject|depthLegend|detail|action\w*|kind|\w*Label|\w*Title|\w*Text|\w*Hint|\w*Message|\w*Tooltip|\w*Placeholder)$/;
const TS_SHOWN_CALL = /^(show\w+|setText|setStatus|setUploadStatus|set\w*Busy|set\w*Status|setAttribute|escapeHtml|htmlText|option|command|button|badge|segment|row|numberRow|imageRow|selectRow|toggle|toggleRow|control|\w*Button|\w*Row|\w*Markup|\w*Html|entry|choiceGroup|stepButton|section|buildSelector|notifyImportError|stripRows|deviceOptions|describeCounts|renderCreatorHold|numberInput|append|Option|Error|onError|onProgress|onLoading)$/;

export function findTsText(file, source) {
  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  const K = ts.SyntaxKind;
  const sites = [];
  const push = (start, end, kind, parts, context) => sites.push({ start, end, line: lineOf(source, start), kind, parts, context });
  const exprText = (node) => node.getText(tree);

  const isPlus = (n) => ts.isBinaryExpression(n) && n.operatorToken.kind === K.PlusToken;
  const isText = (n) => ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n) || ts.isTemplateExpression(n);
  const flatten = (n, out = []) => { if (isPlus(n)) { flatten(n.left, out); flatten(n.right, out); } else out.push(n); return out; };
  const partsOf = (n) => {
    if (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) return [n.text];
    if (ts.isTemplateExpression(n)) return [n.head.text, ...n.templateSpans.flatMap((s) => [{ expr: exprText(s.expression), node: s.expression }, s.literal.text])];
    return [{ expr: exprText(n), node: n }];
  };
  const hasMarkup = (parts) => /<\/?[a-z][a-z0-9-]*(?=[\s>/]|$)|^[^<>]*\s(?:title|aria-label|data-[a-z-]+|class|type|value|placeholder)=["']/i.test(parts.filter((p) => typeof p === 'string').join('\uE000'));

  /** Where the value ends up, looking out through ?:, ||, ?? and brackets. */
  const placeOf = (node) => {
    let child = node;
    let p = node.parent;
    while (ts.isParenthesizedExpression(p) || ts.isAsExpression(p) || ts.isSatisfiesExpression?.(p) || isPlus(p)
      || (ts.isConditionalExpression(p) && p.condition !== child)
      || (ts.isBinaryExpression(p) && [K.BarBarToken, K.QuestionQuestionToken, K.AmpersandAmpersandToken].includes(p.operatorToken.kind))) {
      child = p;
      p = p.parent;
    }
    return { child, p };
  };
  const classify = (node) => {
    const { child, p } = placeOf(node);
    if (ts.isImportDeclaration(p) || ts.isExportDeclaration(p) || ts.isLiteralTypeNode(p) || ts.isCaseClause(p) || ts.isExternalModuleReference(p)) return null;
    if (ts.isElementAccessExpression(p) || (ts.isPropertyAssignment(p) && p.name === child) || ts.isEnumMember(p) || ts.isConditionalExpression(p)) return null;
    if (ts.isBinaryExpression(p)) {
      const op = p.operatorToken.kind;
      if (op !== K.EqualsToken && op !== K.PlusEqualsToken) return null;
      const name = ts.isPropertyAccessExpression(p.left) ? p.left.name.text : exprText(p.left);
      if (name === 'className' || name === 'cssText') return null;
      if (ts.isPropertyAccessExpression(p.left) && ts.isPropertyAccessExpression(p.left.expression) && p.left.expression.name.text === 'style') return null;
      return { shown: TS_SHOWN_PROPERTY.test(name), name };
    }
    if (ts.isCallExpression(p) || ts.isNewExpression(p)) {
      const callee = p.expression;
      const name = ts.isPropertyAccessExpression(callee) ? callee.name.text : exprText(callee);
      if (TS_NOT_TEXT_CALL.test(name) && !/^(push|set)$/.test(name)) return null;
      if (name === 'Set' || name === 'Map') return null;
      if (name === 'setAttribute' && !/aria-label|title|placeholder|valuetext|tooltip/.test(p.arguments?.[0]?.getText(tree) ?? '')) return null;
      return { shown: TS_SHOWN_CALL.test(name), name: `${name}()` };
    }
    if (ts.isPropertyAssignment(p) && /^(class|className)$/.test(exprText(p.name))) return null;
    if (ts.isPropertyAssignment(p)) return { shown: TS_SHOWN_PROPERTY.test(exprText(p.name)), name: exprText(p.name) };
    if (ts.isTemplateSpan(p)) {
      const parent = p.parent;
      return { shown: true, name: 'template', html: hasMarkup(partsOf(parent)) };
    }
    if (ts.isVariableDeclaration(p)) return { shown: /label|title|text|message|hint|status|heading|caption|summary|note|tip$|noun|verb|word/i.test(exprText(p.name)), name: exprText(p.name) };
    if (ts.isArrayLiteralExpression(p)) {
      const up = p.parent;
      if (ts.isNewExpression(up)) return null;
      return { shown: false, name: 'array' };
    }
    return { shown: ts.isReturnStatement(p) || ts.isArrowFunction(p), name: K[p.kind] };
  };

  const visitHtml = (node, parts, offsets) => {
    const quote = ts.isStringLiteral(node) ? source[node.getStart(tree)] : '`';
    // One string with a private-use character per expression, and where each character came from.
    let html = '';
    const exprs = [];
    const map = [];
    parts.forEach((part, i) => {
      if (typeof part === 'string') {
        const raw = source.slice(offsets[i][0], offsets[i][1]);
        for (let k = 0; k < raw.length; k++) { html += raw[k]; map.push([offsets[i][0] + k, offsets[i][0] + k + 1]); }
      } else {
        html += String.fromCharCode(0xe000 + exprs.length);
        map.push(offsets[i]);
        exprs.push(part);
      }
    });
    const markup = (i) => {
      const { expr, node: n } = exprs[i];
      const inner = n && ts.isConditionalExpression(n);
      return /icon|svg|html|markup|badge|button|render|\.join\(|chip|attr|class|`</i.test(expr.replace(/escapeHtml|htmlText/g, '')) || (inner && /</.test(expr));
    };
    for (const r of htmlRanges(html, markup)) {
      const slice = html.slice(r.start, r.end);
      const plain = decodeEntities(slice).replace(/[\uE000-\uF8FF]/g, '\uE000');
      if (!/[A-Za-z]{2}/.test(plain.replace(/\uE000/g, ' ')) || /^\s*(x|dB|Hz|ms|kHz|dBFS|dBu|BPM|st|cm)\s*$/.test(plain.replace(/\uE000/g, ''))) continue;
      const out = [];
      for (const piece of slice.split(/([\uE000-\uF8FF])/)) {
        if (!piece) continue;
        if (piece >= '\uE000' && piece <= '\uF8FF') out.push(exprs[piece.charCodeAt(0) - 0xe000]);
        else out.push(decodeEntities(piece.replace(/\\n/g, ' ').replace(/\\([`'"$\\])/g, '$1')).replace(/\s*\n\s*/g, ' '));
      }
      push(map[r.start][0], map[r.end - 1][1], 'ts-html', out, r.attribute ? 'attribute' : 'text');
      sites[sites.length - 1].quote = quote;
    }
  };

  const visit = (node) => {
    if (isPlus(node) && !isPlus(node.parent)) {
      const operands = flatten(node);
      const texts = operands.filter(isText);
      const safe = operands.length > 1 && (isText(operands[0]) || isText(operands[1]));
      if (texts.length > 0 && safe) {
        const parts = [];
        for (const part of operands.flatMap(partsOf)) {
          if (typeof part === 'string' && typeof parts[parts.length - 1] === 'string') parts[parts.length - 1] += part;
          else if (part !== '') parts.push(part);
        }
        if (!hasMarkup(parts)) {
          const where = classify(node);
          const text = spokenOf(parts);
          if (where && (isPhrase(text) || (where.shown && isLabel(text)))) {
            push(node.getStart(tree), node.getEnd(), where.html ? 'ts-in-html' : 'ts', parts, where.name);
            operands.filter((o) => !isText(o)).forEach(visit);
            operands.filter(ts.isTemplateExpression).forEach((t) => t.templateSpans.forEach((s) => visit(s.expression)));
            return;
          }
        }
      }
    } else if (isText(node) && !(ts.isTaggedTemplateExpression(node.parent))) {
      const parts = partsOf(node);
      if (hasMarkup(parts)) {
        const offsets = ts.isTemplateExpression(node)
          ? [[node.head.getStart(tree) + 1, node.head.getEnd() - 2], ...node.templateSpans.flatMap((s) => [
            [s.expression.getFullStart() - 2, s.literal.getStart(tree) + 1],
            [s.literal.getStart(tree) + 1, s.literal.getEnd() - (s.literal.kind === K.TemplateTail ? 1 : 2)]])]
          : [[node.getStart(tree) + 1, node.getEnd() - 1]];
        visitHtml(node, parts, offsets);
      } else {
        const where = classify(node);
        const clean = parts.filter((p) => p !== '');
        const text = textOf(clean);
        if (where && (isPhrase(text) || (where.shown && isLabel(text)))) {
          push(node.getStart(tree), node.getEnd(), where.html ? 'ts-in-html' : 'ts', clean, where.name);
        }
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(tree);
  // Expression parts carry a node only while finding.
  for (const site of sites) site.parts = site.parts.map((p) => (typeof p === 'string' ? p : { expr: p.expr }));
  return sites;
}

/** The catalogue's uses in TypeScript: each key with the names of the arguments it is given. */
export function trCalls(file, source) {
  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  const calls = [];
  const visit = (node) => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && /^(tr|trHtml)$/.test(node.expression.text)
      && node.arguments[0] && ts.isStringLiteral(node.arguments[0])) {
      const args = node.arguments[1];
      const named = !args || (ts.isObjectLiteralExpression(args) && !args.properties.some(ts.isSpreadAssignment));
      calls.push({ key: node.arguments[0].text, given: named ? new Set((args?.properties ?? []).map((p) => p.name.getText(tree))) : null });
    }
    ts.forEachChild(node, visit);
  };
  visit(tree);
  return calls;
}
