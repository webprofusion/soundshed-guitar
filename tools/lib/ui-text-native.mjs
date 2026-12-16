/** The C++ and Rust halves of ui-text.mjs: see there for what a finder returns. */

import { isLabel, isPhrase, lineOf, spokenOf } from './ui-text.mjs';

// ── Reading the source ──────────────────────────────────────────────

const CPP_ESCAPES = { n: '\n', t: '\t', r: '\r', 0: '\0', a: '\x07', b: '\b', f: '\f', v: '\v' };

/** A C++ literal's text: \xE2\x80\x93 and the like are UTF-8 bytes. */
export function cppText(body) {
  const bytes = [];
  for (let i = 0; i < body.length;) {
    if (body[i] !== '\\') {
      const point = body.codePointAt(i);
      const char = String.fromCodePoint(point);
      bytes.push(...Buffer.from(char, 'utf8'));
      i += char.length;
      continue;
    }
    const hex = /^\\x([0-9a-f]+)/i.exec(body.slice(i, i + 6));
    const uni = /^\\u([0-9a-f]{4})|^\\U([0-9a-f]{8})/i.exec(body.slice(i, i + 10));
    if (hex) { bytes.push(parseInt(hex[1].slice(0, 2), 16)); i += 2 + Math.min(hex[1].length, 2); }
    else if (uni) { bytes.push(...Buffer.from(String.fromCodePoint(parseInt(uni[1] ?? uni[2], 16)), 'utf8')); i += uni[0].length; }
    else { bytes.push(...Buffer.from(CPP_ESCAPES[body[i + 1]] ?? body[i + 1], 'utf8')); i += 2; }
  }
  return Buffer.from(bytes).toString('utf8');
}

export function rustText(body) {
  return body.replace(/\\\r?\n\s*/g, '').replace(/\\(?:u\{([0-9a-f]+)\}|x([0-9a-f]{2})|(.))/gi, (_, uni, hex, char) =>
    uni ? String.fromCodePoint(parseInt(uni, 16)) : hex ? String.fromCharCode(parseInt(hex, 16)) : CPP_ESCAPES[char] ?? char);
}

const OPERATORS = ['<<=', '>>=', '...', '..=', '::', '->', '=>', '==', '!=', '<=', '>=', '&&', '||', '<<', '>>', '+=', '-=', '*=', '/=', '..', '++', '--'];

/** Tokens with their place in the source: { t: 'str'|'char'|'id'|'op', v, start, end }. */
export function tokenise(source, rust) {
  const out = [];
  const n = source.length;
  let i = 0;
  const push = (t, v, start, end) => out.push({ t, v, start, end });
  while (i < n) {
    const c = source[i];
    if (/\s/.test(c)) { i++; continue; }
    if (c === '/' && source[i + 1] === '/') { i = source.indexOf('\n', i); if (i < 0) break; continue; }
    if (c === '/' && source[i + 1] === '*') { i = source.indexOf('*/', i + 2); if (i < 0) break; i += 2; continue; }
    if (!rust && c === '#') { // a preprocessor line, with its continuations
      while (i < n && source[i] !== '\n') i += source[i] === '\\' ? (source[i + 1] === '\r' ? 3 : 2) : 1;
      continue;
    }
    const raw = rust ? /^b?r(#*)"/.exec(source.slice(i, i + 8)) : /^(?:u8|L)?R"([^(\s]*)\(/.exec(source.slice(i, i + 24));
    if (raw) {
      const close = rust ? `"${raw[1]}` : `)${raw[1]}"`;
      const e = source.indexOf(close, i + raw[0].length);
      push('raw', source.slice(i + raw[0].length, e), i, e + close.length);
      i = e + close.length;
      continue;
    }
    if (c === '"' || (rust && c === 'b' && source[i + 1] === '"')) {
      let e = i + (c === 'b' ? 2 : 1);
      while (source[e] !== '"') e += source[e] === '\\' ? 2 : 1;
      const wide = !rust && out[out.length - 1]?.end === i && /^(L|u|U|u8)$/.test(out[out.length - 1].v);
      push(wide ? 'wide' : c === 'b' ? 'bytes' : 'str', rust ? rustText(source.slice(i + 1, e)) : source.slice(i + 1, e), i, e + 1);
      i = e + 1;
      continue;
    }
    if (c === "'") {
      const m = /^'(\\(?:u\{[0-9a-f]+\}|x[0-9a-f]{2}|.)|[^'\\])'/iu.exec(source.slice(i, i + 14));
      if (m) { push('char', rust ? rustText(m[1]) : cppText(m[1]), i, i + m[0].length); i += m[0].length; continue; }
      if (rust) { const m2 = /^'\w+/.exec(source.slice(i, i + 40)); push('id', m2?.[0] ?? c, i, i + (m2?.[0].length ?? 1)); i += m2?.[0].length ?? 1; continue; }
    }
    const word = /^(?:[A-Za-z_]\w*|\d(?:[\w']|\.(?=\d)|\.(?!\.|[a-z_])(?![a-z]))*f?)/i.exec(source.slice(i, i + 80));
    if (word) { push('id', word[0], i, i + word[0].length); i += word[0].length; continue; }
    const op = OPERATORS.find((o) => source.startsWith(o, i)) ?? c;
    push('op', op, i, i + op.length);
    i += op.length;
  }
  if (!rust) { // adjacent literals are one
    const joined = [];
    for (const token of out) {
      const last = joined[joined.length - 1];
      if (token.t === 'str' && last?.t === 'str') { last.v += token.v; last.end = token.end; last.body = undefined; } else joined.push(token);
    }
    for (const token of joined) if (token.t === 'str') token.v = cppText(token.v);
    return joined;
  }
  return out;
}

const OPEN = { '(': ')', '[': ']', '{': '}' };
const CLOSE = { ')': '(', ']': '[', '}': '{' };

/** For each token, its matching bracket's index; and the bracket it is directly inside. */
function brackets(tokens) {
  const match = new Array(tokens.length).fill(-1);
  const inside = new Array(tokens.length).fill(-1);
  const stack = [];
  tokens.forEach((token, i) => {
    if (token.t === 'op' && CLOSE[token.v]) { const o = stack.pop() ?? -1; match[i] = o; if (o >= 0) match[o] = i; }
    inside[i] = stack[stack.length - 1] ?? -1;
    if (token.t === 'op' && OPEN[token.v]) stack.push(i);
  });
  return { match, inside };
}

/** What comes before an opening bracket: the call's, macro's or type's name. */
function nameBefore(tokens, match, open) {
  let k = open - 1;
  if (tokens[k]?.v === '!' && tokens[k - 1]?.t === 'id') return `${tokens[k - 1].v}!`;
  if (tokens[k]?.v === '>') { let depth = 0; for (; k >= 0; k--) { if (tokens[k].v === '>') depth++; if (tokens[k].v === '>>') depth += 2; if (tokens[k].v === '<') depth--; if (depth <= 0) break; } k--; if (tokens[k]?.v === '::') k--; }
  return tokens[k]?.t === 'id' ? tokens[k].v : '';
}

/**
 * Where a value at tokens [from, to] goes: { call, arg } | { set: name } | { returned } | null when
 * it is compared, indexed or matched. `constant` marks a compile-time initialiser.
 */
function placeOf(tokens, { match, inside }, from, to, rust) {
  const before = tokens[from - 1];
  const after = tokens[to + 1];
  if (['==', '!='].includes(before?.v) || ['==', '!='].includes(after?.v)) return null;
  if (before?.v === 'case' || (rust && (after?.v === '=>' || before?.v === '|' && !/\w/.test(tokens[from - 2]?.v ?? '') || (after?.v === '|' && tokens[to + 2]?.t === 'str') || (after?.v === 'if' && false)))) return null;
  if (before?.v === '[' && after?.v === ']' && from > 1 && (tokens[from - 2].t === 'id' || [']', ')'].includes(tokens[from - 2].v))) return null;
  // The statement or declaration it starts.
  const open = inside[from];
  let start = from - 1;
  let depthStart = open;
  let args = 0;
  while (start > depthStart) {
    const token = tokens[start];
    if (CLOSE[token.v] && match[start] >= 0) { start = match[start] - 1; continue; }
    if (token.v === ';') break;
    if (token.v === ',') args++;
    start--;
  }
  const lead = tokens.slice(start + 1, from).map((t) => t.v);
  let constant = false;
  for (let o = from; o >= 0;) { // out through nested braces, to a const declaration
    const b = inside[o];
    let s = o - 1;
    while (s > b && tokens[s].v !== ';' && !(tokens[s].v === '}' && !rust && false)) { if (CLOSE[tokens[s].v] && match[s] >= 0) { if (tokens[s].v === '}' && tokens[s + 1]?.t === 'id') break; s = match[s] - 1; continue; } s--; }
    const words = tokens.slice(s + 1, o).map((t) => t.v);
    if (words.includes('=') || words.includes('constexpr')) {
      const head = words.slice(0, words.includes('=') ? words.indexOf('=') : words.length);
      if (rust ? head.includes('const') || head.includes('static') : head.includes('constexpr')) constant = true;
    }
    if (!rust && b < 0 && words.includes('=') && !words.includes('class') && !words.includes('struct')) constant = true;
    if (!rust && b >= 0 && tokens[b].v === '{' && words.includes('=')) { // directly in a namespace
      let q = b; let inCode = false;
      while (q >= 0) { const prev = tokens[q - 1]?.v; if (tokens[q].v !== '{' || [')', 'const', 'noexcept', 'override', 'mutable', 'else', 'do', 'try', ']'].includes(prev)) inCode = true; let z = q - 1; while (z >= 0 && !['{', '}', ';'].includes(tokens[z].v)) { if (['struct', 'class', 'union', 'enum', '->'].includes(tokens[z].v)) inCode = true; z--; } q = inside[q]; }
      if (!inCode) constant = true;
    }
    if (b < 0 || !['{', '[', '('].includes(tokens[b].v) || (!rust && tokens[b].v === '{' && tokens[b - 1]?.v === ')')) break;
    o = b;
  }
  const eq = lead.lastIndexOf('=');
  if (args === 0 && eq > 0) return { set: lead.slice(0, eq).filter((w) => /^\w+$/.test(w)).pop() ?? '', constant };
  if (args === 0 && lead[0] === 'return') return { returned: true, constant };
  if (open < 0) return { set: '', constant };
  const bracket = tokens[open].v;
  const name = nameBefore(tokens, match, open);
  if (bracket === '(') return { call: name, arg: args, constant, open };
  if (rust && bracket === '{' && before?.v === ':' ) return { field: tokens[from - 2]?.v, constant };
  if (bracket === '{' && !rust) return { list: name, arg: args, constant, open };
  if (bracket === '[') return { list: '[', arg: args, constant, open };
  return { block: true, constant, name };
}

// ── C++ ─────────────────────────────────────────────────────────────

const CPP_NOT_TEXT = /^(value|find|contains|at|erase|count|rfind|starts|starts_with|ends_with|StartsWith|EndsWith|compare|Send\w*|Log\w*|log\w*|LOG\w*|printf|fprintf|snprintf|sscanf|OutputDebug\w*|Check|Expect|assert|static_assert|getenv|fopen|Is\w*|Has\w*|parse|Field|dump|Family|SetSetting|GetSetting|boolOr|RegisterClass\w*|CreateWindow\w*|Debug\w*|Trace\w*|StringOr|NumberOr|BoolOr|StringValue|GetProcAddress|GetModuleHandle\w*|runtime_error|logic_error|Tr|Font|UiFont|Typeface|substr|find_first_of|find_last_of|find_first_not_of|find_last_not_of|strftime|put_time|Key|eraseKeyIfPresent|ShellExecute\w*|RegOpen\w*)$/;

const CPP_STOP = new Set([',', ';', '?', ':', '=', '==', '!=', '<', '>', '<=', '>=', '&&', '||', '<<', '+=', 'return', '(', '[', '{', ')', ']', '}']);

export function findCppText(source, { labels = null } = {}) {
  const tokens = tokenise(source, false);
  const b = brackets(tokens);
  const sites = [];
  const done = new Set();
  for (let i = 0; i < tokens.length; i++) {
    if (tokens[i].t !== 'str' || done.has(i)) continue;
    // The whole `a + "b" + c` it belongs to.
    const operand = (k, step) => { // index of the operand's far end, starting at k
      let j = k;
      while (tokens[j]) {
        const token = tokens[j];
        if (step > 0 && OPEN[token.v] && token.t === 'op') { if (j !== k && token.v === '{' && false) break; j = b.match[j] + 1; continue; }
        if (step < 0 && CLOSE[token.v] && token.t === 'op') { j = b.match[j] - 1; continue; }
        if (token.t !== 'str' && token.t !== 'char' && (token.v === '+' || CPP_STOP.has(token.v))) {
          if (token.v === '<' && false) break;
          break;
        }
        j += step;
      }
      return j - step;
    };
    let from = i;
    let to = i;
    const pieces = [[i, i]];
    while (tokens[to + 1]?.v === '+') { const e = operand(to + 2, 1); pieces.push([to + 2, e]); to = e; }
    while (tokens[from - 1]?.v === '+') { const s = operand(from - 2, -1); pieces.unshift([s, from - 2]); from = s; }
    const parts = [];
    for (const [s, e] of pieces) {
      let text = null;
      if (s === e && ['str', 'char'].includes(tokens[s].t)) { text = tokens[s].v; done.add(s); }
      else if (tokens[s].v === 'std' && tokens[s + 2]?.v === 'string' && ['(', '{'].includes(tokens[s + 3]?.v) && s + 5 === e && tokens[s + 4].t === 'str') { text = tokens[s + 4].v; done.add(s + 4); }
      if (text !== null) { if (typeof parts[parts.length - 1] === 'string') parts[parts.length - 1] += text; else if (text) parts.push(text); }
      else parts.push({ expr: source.slice(tokens[s].start, tokens[e].end) });
    }
    const text = spokenOf(parts);
    const phrase = isPhrase(text);
    if (!phrase && !isLabel(text)) continue;
    const place = placeOf(tokens, b, from, to, false);
    if (!place) continue;
    const name = place.call ?? place.list ?? '';
    if (CPP_NOT_TEXT.test(name)) continue;
    // for (const char* suffix : {"Gain", "Freq"}): parts of names.
    if (place.list === '' && !phrase && tokens[place.open - 1]?.v === ':' && tokens[b.match[place.open] + 1]?.v === ')') continue;
    const context = place.call !== undefined ? `${place.call}(${place.arg}` : place.list !== undefined ? `${place.list}{${place.arg}` : place.set !== undefined ? `=${place.set}` : 'return';
    if (!phrase && labels && !labels(context, text, place)) continue;
    sites.push({ start: tokens[from].start, end: tokens[to].end, line: lineOf(source, tokens[from].start), kind: 'cpp', parts, context, constant: place.constant, phrase });
  }
  return sites;
}

// ── Rust ────────────────────────────────────────────────────────────

const RUST_NOT_TEXT = /^(expect|get|get_mut|contains|starts_with|ends_with|strip_prefix|strip_suffix|split|split_once|find|rfind|eprintln!|println!|panic!|assert!|assert_eq!|assert_ne!|debug_assert!|unreachable!|tr|tr_args|tr_upper|include_str!|include_bytes!|env!|concat!|json!|matches!|send\w*|trim_matches|trim_start_matches|trim_end_matches|replace|replacen|eq_ignore_ascii_case|contains_key|remove|var|create_dir_all|pointer|cfg|doc|bail!|anyhow!|log\w*|trace\w*|write_all|get_bool|get_string|setting|setting_(?:bool|str|f\w+|i\w+|u\w+|num\w*|value)|set_setting|parse|from_str)$/;

/** `format!`'s text and arguments as parts; null when a placeholder is not one this can follow. */
export function formatParts(text, args) {
  const parts = [];
  let next = 0;
  const pattern = /\{\{|\}\}|\{([^{}]*)\}/g;
  let at = 0;
  const add = (t) => { if (!t) return; if (typeof parts[parts.length - 1] === 'string') parts[parts.length - 1] += t; else parts.push(t); };
  for (const m of text.matchAll(pattern)) {
    add(text.slice(at, m.index));
    at = m.index + m[0].length;
    if (m[0] === '{{') { add('{'); continue; }
    if (m[0] === '}}') { add('}'); continue; }
    const [name, spec = ''] = m[1].split(/:(.*)/s);
    const named = args.find((a) => a.name && a.name === name);
    let expr = named ? named.expr : name === '' ? args.filter((a) => !a.name)[next++]?.expr : /^\d+$/.test(name) ? args[Number(name)]?.expr : name;
    if (!expr || spec.includes('$') || spec.includes('*')) return null;
    parts.push({ expr: spec ? `format!("{:${spec}}", ${expr})` : expr, plain: !spec });
  }
  add(text.slice(at));
  return parts;
}

export function findRustText(source, { labels = null } = {}) {
  const body = source;
  const tokens = tokenise(body, true);
  const b = brackets(tokens);
  const tests = [...source.matchAll(/#\[cfg\(test\)\]\s*(?:pub )?mod \w+ /g)].map((m) => tokens.findIndex((t) => t.start >= m.index + m[0].length));
  const sites = [];
  for (let i = 0; i < tokens.length; i++) {
    if (tests.includes(i)) { i = b.match[i]; continue; }
    if (tokens[i].t !== 'str') continue;
    const open = b.inside[i];
    const macro = open > 0 && tokens[open - 1]?.v === '!' ? tokens[open - 2]?.v : '';
    let from = i;
    let to = i;
    let parts = [tokens[i].v];
    let kind = 'rust';
    if (macro === 'format' && open === i - 1) {
      const close = b.match[open];
      const args = [];
      let s = i + 2;
      for (let k = i + 1; k <= close; k++) {
        if (OPEN[tokens[k].v] && tokens[k].t === 'op') { k = b.match[k]; continue; }
        if (k === close || tokens[k].v === ',') {
          if (k > s && k !== i + 1) {
            const named = tokens[s].t === 'id' && tokens[s + 1]?.v === '=';
            args.push({ name: named ? tokens[s].v : undefined, expr: body.slice(tokens[named ? s + 2 : s].start, tokens[k - 1].end) });
          }
          s = k + 1;
        }
      }
      parts = formatParts(tokens[i].v, args);
      if (!parts) continue;
      from = open - 2;
      to = close;
      kind = 'rust-format';
    } else if (macro && /^(format|write|writeln|print|println|eprintln)$/.test(macro)) continue;
    const text = spokenOf(parts);
    const phrase = isPhrase(text);
    const upper = /^[^a-z]*[A-Z]{2}[^a-z]*$/.test(tokens[i].v.replace(/\{[^}]*\}/g, ''));
    if (!phrase && !isLabel(text)) continue;
    const place = placeOf(tokens, b, from, to, true);
    if (!place) continue;
    const name = place.call ?? '';
    if (RUST_NOT_TEXT.test(name)) continue;
    if (place.list === '[' && !phrase && tokens[place.open - 1]?.v === 'in') continue; // for suffix in ["Gain", "Freq"]
    // Inside json!, only a value's own text: the keys are the protocol's.
    let inJson = false;
    for (let o = b.inside[from]; o >= 0; o = b.inside[o]) if (tokens[o - 1]?.v === '!' && tokens[o - 2]?.v === 'json') inJson = true;
    if (inJson) continue;
    const context = place.call !== undefined ? `${place.call}(${place.arg}` : place.list !== undefined ? `[${place.arg}` : place.field !== undefined ? `:${place.field}` : place.set !== undefined ? `=${place.set}` : place.returned ? 'return' : 'block';
    if (!phrase && labels && !labels(context, text, place)) continue;
    sites.push({ start: tokens[from].start, end: tokens[to].end, line: lineOf(source, tokens[from].start), kind, parts, context, constant: place.constant, phrase, upper });
  }
  return sites;
}

/** The catalogue's uses in C++ or Rust that pass arguments: each key with the names it is given. */
export function nativeTrCalls(source, rust) {
  const tokens = tokenise(source, rust);
  const { match, inside } = brackets(tokens);
  const calls = [];
  tokens.forEach((token, i) => {
    if (token.t !== 'id' || token.v !== (rust ? 'tr_args' : 'Tr') || tokens[i + 1]?.v !== '(' || tokens[i + 2]?.t !== 'str' || tokens[i + 3]?.v !== ',') return;
    const list = rust ? i + 5 : i + 4; // tr_args("key", &[("name", …)]) and Tr("key", {{"name", …}})
    if (tokens[list]?.v !== (rust ? '[' : '{')) return;
    const given = new Set();
    for (let k = list + 1; k < match[list]; k++) if (tokens[k].t === 'str' && inside[inside[k]] === list && k === inside[k] + 1) given.add(tokens[k].v);
    calls.push({ key: tokens[i + 2].v, given });
  });
  return calls;
}

// ── The engine ──────────────────────────────────────────────────────
// Most of its English is for the session log or is a name kept in saved data, so only the places
// that reach a person count: error reports, the messages sent to a UI and the file dialogs' titles.

const REPORTS = /^(ReportErrorToUI|mReportError|reportError|fail|failOnMain|finishWithError|sendRenderFailure|sendFailure|reportFailure|reply|BrowseFileAsync|SaveFileAsync|ExtractApiErrorMessage|AnnounceLocalResourceSaveFailure|SetError|=error|=detail|=dialogTitle|=message|=mStemStage)/;

/** The text in one of the engine's files that a person sees. */
export function findEngineText(file, source) {
  return findCppText(source).filter((site) => {
    const before = source.slice(Math.max(0, site.start - 60), site.start);
    return REPORTS.test(site.context ?? '')
      || /\{\s*"(message|error|detail)",\s*[^"{}]*$/.test(before)
      || (/return/.test(site.context ?? before) && /net\/Http|PluginBinaryInfo|SplitBranchSupport/.test(file));
  });
}
