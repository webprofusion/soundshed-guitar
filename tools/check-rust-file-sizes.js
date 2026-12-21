#!/usr/bin/env node
/**
 * File-size budget for the Rust UI source tree (`nano-rune/src/`).
 *
 * Mirrors `tools/check-cpp-file-sizes.js` and `core/ui/scripts/check-file-sizes.js`:
 * new files must stay under BUDGET; existing large files are explicitly pinned in
 * `tools/rust-file-size-allowlist.json` with headroom so ordinary edits pass while
 * unchecked growth fails CI. Generated string tables (`strings_en.rs`) are excluded.
 *
 *   node tools/check-rust-file-sizes.js            # verify
 *   node tools/check-rust-file-sizes.js --update   # tighten pins to what the files now need
 *   node tools/check-rust-file-sizes.js --repin    # re-pin everything, raising pins too
 */

const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const ALLOWLIST = path.join(__dirname, 'rust-file-size-allowlist.json');

/// What a file not already in the allowlist has to come in under.
const BUDGET = 800;

/// Growth allowed above a pinned file's measured size before the check fires.
const HEADROOM = 1.2;

/// Pins are rounded up to a multiple of this, so small edits do not churn the allowlist.
const PIN_STEP = 250;

const ceilingFor = (lines) => Math.ceil(Math.ceil(lines * HEADROOM) / PIN_STEP) * PIN_STEP;

const TARGETS = [path.join(ROOT, 'nano-rune', 'src'), path.join(ROOT, 'nano-rune', 'build.rs')];
const EXCLUDED_DIRS = new Set(['target', 'node_modules']);
const EXCLUDED_FILES = new Set(['strings_en.rs']);

const toPosix = (p) => p.split(path.sep).join('/');

function listFiles(dir, acc = []) {
  if (!fs.existsSync(dir)) return acc;
  if (fs.statSync(dir).isFile()) {
    acc.push(dir);
    return acc;
  }
  const entries = fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name));
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!EXCLUDED_DIRS.has(entry.name)) listFiles(full, acc);
    } else if (entry.name.endsWith('.rs') && !EXCLUDED_FILES.has(entry.name) && !entry.name.includes('.generated.')) {
      acc.push(full);
    }
  }
  return acc;
}

function measure() {
  const sizes = new Map();
  for (const dir of TARGETS) {
    for (const file of listFiles(dir)) {
      const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/).length;
      sizes.set(toPosix(path.relative(ROOT, file)), lines);
    }
  }
  return sizes;
}

const STALE_SLACK = 0.05;

function main() {
  const sizes = measure();
  const over = [...sizes.entries()].filter(([, lines]) => lines > BUDGET).sort((a, b) => b[1] - a[1]);

  if (process.argv.includes('--update') && fs.existsSync(ALLOWLIST)) {
    const previous = JSON.parse(fs.readFileSync(ALLOWLIST, 'utf8')).allowed;
    const allowed = Object.fromEntries(
      over.filter(([file]) => previous[file] !== undefined).map(([file, lines]) => [file, Math.min(previous[file], ceilingFor(lines))])
    );
    fs.writeFileSync(ALLOWLIST, `${JSON.stringify({ budget: BUDGET, headroom: HEADROOM, pinStep: PIN_STEP, allowed }, null, 2)}\n`, 'utf8');
    console.log(`[check-rust-file-sizes] allowlist tightened: ${Object.keys(allowed).length} file(s) pinned over ${BUDGET} lines.`);
    return;
  }

  if (process.argv.includes('--repin') || process.argv.includes('--update')) {
    const allowed = Object.fromEntries(over.map(([file, lines]) => [file, ceilingFor(lines)]));
    fs.writeFileSync(ALLOWLIST, `${JSON.stringify({ budget: BUDGET, headroom: HEADROOM, pinStep: PIN_STEP, allowed }, null, 2)}\n`, 'utf8');
    console.log(
      `[check-rust-file-sizes] allowlist re-pinned: ${over.length} file(s) over ${BUDGET} lines, ` +
        `each with ${Math.round((HEADROOM - 1) * 100)}% headroom, rounded up to a multiple of ${PIN_STEP}.`
    );
    return;
  }

  if (!fs.existsSync(ALLOWLIST)) {
    console.error('[check-rust-file-sizes] no allowlist found. Run: node tools/check-rust-file-sizes.js --repin');
    process.exitCode = 1;
    return;
  }

  const { allowed } = JSON.parse(fs.readFileSync(ALLOWLIST, 'utf8'));
  const failures = [];
  const improvements = [];
  const stale = [];

  for (const [file, lines] of over) {
    const ceiling = allowed[file];
    if (ceiling === undefined) failures.push(`${file} — ${lines} lines, over the ${BUDGET}-line budget and not pinned`);
    else if (lines > ceiling) failures.push(`${file} — grew to ${lines} lines, was ${ceiling}`);
  }

  for (const [file, ceiling] of Object.entries(allowed)) {
    const lines = sizes.get(file);
    if (lines === undefined) {
      stale.push(`${file} — gone, still pinned at ${ceiling}`);
      continue;
    }
    const tightened = ceilingFor(lines);
    if (lines <= BUDGET) stale.push(`${file} — now ${lines} lines, under the budget, and still pinned`);
    else if (ceiling > tightened * (1 + STALE_SLACK)) stale.push(`${file} — ${lines} lines needs a ceiling of ${tightened}, pinned at ${ceiling}`);
    else if (tightened < ceiling) improvements.push(`${file} — ceiling ${ceiling} to ${tightened} (${lines} lines)`);
  }

  for (const note of improvements) console.log(`[check-rust-file-sizes] improved: ${note}`);

  if (stale.length > 0) {
    console.error(`[check-rust-file-sizes] FAIL — ${stale.length} pin(s) looser than the files need; a file could grow back unnoticed:`);
    for (const note of stale) console.error(`  ${note}`);
    console.error('\nTighten them: node tools/check-rust-file-sizes.js --update');
    process.exitCode = 1;
  }

  if (failures.length > 0) {
    console.error(`[check-rust-file-sizes] FAIL — ${failures.length} file(s) over budget:`);
    for (const failure of failures) console.error(`  ${failure}`);
    console.error('\nSplit the file, or raise its pin deliberately with: node tools/check-rust-file-sizes.js --repin');
    process.exitCode = 1;
    return;
  }

  if (stale.length > 0) {
    return;
  }

  console.log(
    `[check-rust-file-sizes] OK — ${sizes.size} files checked, ` +
      `${over.length} over the ${BUDGET}-line budget (all known).`
  );

  if (improvements.length > 0) {
    console.log('Allowlist can be tightened: node tools/check-rust-file-sizes.js --update');
  }
}

main();
