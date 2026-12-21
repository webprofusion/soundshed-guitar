#!/usr/bin/env node
/**
 * Formats our Rust (nano-rune) to the repo standard: rustfmt (nano-rune/rustfmt.toml) for
 * everything it covers, then the blank lines around control flow that our C++ has
 * (tools/uncrustify.cfg: nl_before_* / nl_after_*), which rustfmt cannot add.
 *
 *   node tools/format-rust.mjs                  # format every file in scope
 *   node tools/format-rust.mjs --changed        # only files changed against main, and new ones
 *   node tools/format-rust.mjs <files...>       # only these (files out of scope are skipped)
 *   node tools/format-rust.mjs --check [...]    # change nothing; list what is off the standard
 *                                               # and fail (the CI gate, rust-format.yml)
 *
 * The blank-line rule, as in the C++: a statement that opens a block with `if`, `for`, `while`,
 * `loop` or `match` (Rust's `do` and `switch`) gets a blank line before it and after the end of
 * its block, unless it is first or last in its enclosing block. A comment or attribute directly
 * above the statement belongs to it, so the blank line goes above that. A `let` whose value is a
 * `match` spread over lines (`let x = match y {`) is spaced the same way, since it reads as a
 * block too. Other blocks inside an expression (an `if` passed as an argument, `x = loop {`)
 * are left alone, as uncrustify leaves them in the C++.
 *
 * rustfmt is found through RUSTFMT, then PATH. A file is run through both steps until it stops
 * changing. Its line endings are kept.
 */

import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SCOPE = ['nano-rune/'];
const EXCLUDE = new Set([
  'nano-rune/src/app_config.rs',
  'nano-rune/src/ui_shared.rs',
  'nano-rune/src/strings_en.rs',
]);
const CONFIG = 'nano-rune/rustfmt.toml';
const EDITION = '2024';
const MAX_PASSES = 4;

const BLOCK_STATEMENT = /^(?:'[A-Za-z_]\w*:\s*)?(?:if|for|while|loop|match)\b(?!\s*<)/;
// `let x = match y {`, `let (a, b): T = match y {`: the value is a match that opens a block
const LET_MATCH = /^let\b.*[^=!<>]=\s+match\b.*\{$/;

function inScope(file) {
  return SCOPE.some((dir) => file.startsWith(dir)) && file.endsWith('.rs') && !EXCLUDE.has(file) && !file.includes('.generated.');
}

function git(...args) {
  return execFileSync('git', args, { cwd: ROOT, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] })
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean);
}

function allFiles() {
  return [...new Set([...git('ls-files', '--', ...SCOPE), ...git('ls-files', '--others', '--exclude-standard', '--', ...SCOPE)])]
    .filter(inScope)
    .sort();
}

/** Files changed since this branch left main, uncommitted changes, and new untracked files. */
function changedFiles() {
  let base = null;
  for (const ref of ['origin/main', 'main']) {
    try {
      base = git('merge-base', 'HEAD', ref)[0];
      break;
    } catch {
      // try the next
    }
  }
  const files = new Set([
    ...(base ? git('diff', '--name-only', '--diff-filter=d', base, 'HEAD') : []),
    ...git('diff', '--name-only', '--diff-filter=d', 'HEAD'),
    ...git('ls-files', '--others', '--exclude-standard', '--', ...SCOPE),
  ]);
  return [...files].filter(inScope).sort();
}

const isIdent = (c) => c !== undefined && /[A-Za-z0-9_]/.test(c);

/**
 * Reads Rust source a character at a time, enough to tell code from comments and literals.
 * For each line: whether it starts inside a string or block comment, its last code character
 * (null when it has none), and the bracket depth at its start and end.
 */
export function scanLines(text) {
  const lines = [];
  let line = { startsInLiteral: false, lastCode: null, depthStart: 0, depthEnd: 0 };
  let depth = 0;
  let state = 'code';
  let blockDepth = 0;
  let rawHashes = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === '\n') {
      line.depthEnd = depth;
      lines.push(line);
      if (state === 'line-comment') state = 'code';
      line = { startsInLiteral: state !== 'code', lastCode: null, depthStart: depth, depthEnd: depth };
      continue;
    }
    if (state === 'line-comment') continue;
    if (state === 'block-comment') {
      if (c === '/' && text[i + 1] === '*') {
        blockDepth++;
        i++;
      } else if (c === '*' && text[i + 1] === '/') {
        i++;
        if (--blockDepth === 0) state = 'code';
      }
      continue;
    }
    if (state === 'string') {
      if (c === '\\') i++;
      else if (c === '"') {
        state = 'code';
        line.lastCode = c;
      }
      continue;
    }
    if (state === 'raw-string') {
      if (c === '"' && text.substr(i + 1, rawHashes) === '#'.repeat(rawHashes)) {
        i += rawHashes;
        state = 'code';
        line.lastCode = '"';
      }
      continue;
    }
    // code
    if (c === '/' && text[i + 1] === '/') {
      state = 'line-comment';
      i++;
      continue;
    }
    if (c === '/' && text[i + 1] === '*') {
      state = 'block-comment';
      blockDepth = 1;
      i++;
      continue;
    }
    if (c === ' ' || c === '\t' || c === '\r') continue;
    line.lastCode = c;
    if (c === '"') {
      state = 'string';
      continue;
    }
    if ((c === 'r' || c === 'b' || c === 'c') && !isIdent(text[i - 1])) {
      // r"..", r#".."#, br"..", cr".."; b".." and c".." are ordinary strings
      let j = i;
      if ((c === 'b' || c === 'c') && text[j + 1] === 'r') j++;
      if (text[j] === 'r' || j > i) {
        let k = j + 1;
        while (text[k] === '#') k++;
        if (text[k] === '"') {
          rawHashes = k - j - 1;
          state = 'raw-string';
          i = k;
          continue;
        }
      }
      if ((c === 'b' || c === 'c') && text[i + 1] === '"') {
        state = 'string';
        i++;
        continue;
      }
    }
    if (c === "'") {
      // a char literal ('x', '\n', '\u{..}', or one astral character), else a lifetime or label
      if (text[i + 1] === '\\') {
        let k = i + 2;
        while (k < text.length && text[k] !== "'" && text[k] !== '\n') k++;
        i = k;
      } else if (text[i + 2] === "'") i += 2;
      else if (text.codePointAt(i + 1) > 0xffff && text[i + 3] === "'") i += 3;
      continue;
    }
    if (c === '{' || c === '(' || c === '[') depth++;
    else if (c === '}' || c === ')' || c === ']') depth--;
  }
  line.depthEnd = depth;
  lines.push(line);
  return lines;
}

/** Adds the blank lines the C++ has around `if`/`for`/`while`/`loop`/`match` statements. */
export function addBlankLines(text) {
  const src = text.split('\n');
  const info = scanLines(text);
  const blankBefore = new Set();
  const isBlank = (i) => src[i].trim() === '';
  // a line with no code on it (a comment) or an attribute: it belongs to the statement below
  const isAttached = (i) =>
    !isBlank(i) && (info[i].lastCode === null || (!info[i].startsInLiteral && /^#!?\[.*\]$/.test(src[i].trim())));

  for (let i = 0; i < src.length; i++) {
    const head = src[i].trim();
    if (info[i].startsInLiteral) continue;
    const letMatch = LET_MATCH.test(head);
    if (!letMatch && !BLOCK_STATEMENT.test(head)) continue;

    // Only a statement: the code above it ends a statement or opens the block.
    let top = i;
    while (top > 0 && isAttached(top - 1)) top--;
    if (top === 0 || isBlank(top - 1)) {
      // nothing to add above
    } else if (info[top - 1].startsInLiteral) {
      continue;
    } else {
      const prev = info[top - 1].lastCode;
      if (prev !== ';' && prev !== '}' && prev !== '{') continue;
      if (prev !== '{') blankBefore.add(top);
    }

    // The statement ends where the depth comes back down on a closing `}` or `};`.
    const d = info[i].depthStart;
    let end = -1;
    for (let j = i; j < src.length; j++) {
      if (info[j].depthEnd < d) break;
      if (info[j].depthEnd === d && (info[j].lastCode === '}' || info[j].lastCode === ';')) {
        if (/^\}\s*;?$/.test(src[j].trim()) || j === i) end = j;
        break;
      }
    }
    if (end < 0 || end + 1 >= src.length) continue;
    const after = src[end + 1].trim();
    if (after === '' || /^[}\])]/.test(after)) continue;
    blankBefore.add(end + 1);
  }

  if (blankBefore.size === 0) return text;
  const out = [];
  for (let i = 0; i < src.length; i++) {
    if (blankBefore.has(i)) out.push('');
    out.push(src[i]);
  }
  return out.join('\n');
}

function rustfmtExe() {
  const candidates = [process.env.RUSTFMT, 'rustfmt'].filter(Boolean);
  for (const exe of candidates) {
    try {
      execFileSync(exe, ['--version'], { stdio: 'ignore' });
      return exe;
    } catch {
      // try the next
    }
  }
  throw new Error('rustfmt not found. Install it with: rustup component add rustfmt');
}

function run(exe, args, input) {
  return new Promise((resolve, reject) => {
    const child = spawn(exe, args, { cwd: ROOT, stdio: ['pipe', 'pipe', 'pipe'] });
    const out = [];
    const err = [];
    child.stdout.on('data', (chunk) => out.push(chunk));
    child.stderr.on('data', (chunk) => err.push(chunk));
    child.on('error', reject);
    child.on('close', (code) => {
      if (code === 0) resolve(Buffer.concat(out).toString('utf8'));
      else reject(new Error(`rustfmt exited ${code}: ${Buffer.concat(err).toString().trim()}`));
    });
    child.stdin.end(input, 'utf8');
  });
}

async function format(exe, file, text) {
  let current = text;
  for (let pass = 0; pass < MAX_PASSES; pass++) {
    const formatted = await run(exe, ['--edition', EDITION, '--config-path', CONFIG], current);
    const next = addBlankLines(formatted.replace(/\r\n/g, '\n'));
    if (next === current) return current;
    current = next;
  }
  throw new Error(`${file}: still changing after ${MAX_PASSES} passes`);
}

async function main() {
  const args = process.argv.slice(2);
  const check = args.includes('--check');
  const named = args.filter((a) => !a.startsWith('--')).map((f) => path.relative(ROOT, path.resolve(f)).replaceAll('\\', '/'));
  let files;
  if (named.length > 0) {
    files = named.filter(inScope);
    for (const f of named.filter((f) => !inScope(f))) console.log(`skipped (not our Rust): ${f}`);
  } else {
    files = args.includes('--changed') ? changedFiles() : allFiles();
  }
  if (files.length === 0) {
    console.log('No Rust files to format.');
    return;
  }

  const exe = rustfmtExe();
  const off = [];
  const failures = [];
  for (const file of files) {
    const full = path.join(ROOT, file);
    try {
      const original = fs.readFileSync(full, 'utf8');
      const lf = original.replace(/\r\n/g, '\n');
      const formatted = await format(exe, file, lf);
      if (formatted === lf) continue;
      off.push(file);
      if (!check) fs.writeFileSync(full, original.includes('\r\n') ? formatted.replace(/\n/g, '\r\n') : formatted, 'utf8');
    } catch (error) {
      failures.push(`${file}: ${error.message}`);
    }
  }

  for (const f of failures) console.error(f);
  if (check) {
    for (const f of off) console.log(`off the standard: ${f}`);
    console.log(`${off.length} of ${files.length} files off the standard.`);
    if (off.length > 0) console.log('Fix with: node tools/format-rust.mjs <files>');
    if (off.length > 0 || failures.length > 0) process.exit(1);
  } else {
    console.log(`${off.length} of ${files.length} files formatted.`);
    if (failures.length > 0) process.exit(1);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error.message);
    process.exit(1);
  });
}
