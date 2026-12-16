/** What the generators of shared UI data have in common: string literals, and writing or checking files. */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

export const readJson = (file) => JSON.parse(fs.readFileSync(path.join(ROOT, file), 'utf8'));

/** A C++ string literal in ASCII: other characters as octal bytes, which cannot run into what follows. */
export function cppString(text) {
  let out = '';
  for (const byte of Buffer.from(text, 'utf8')) {
    const ch = String.fromCharCode(byte);
    if (byte >= 0x80 || byte < 0x20) {
      out += `\\${byte.toString(8).padStart(3, '0')}`;
    } else {
      out += ch === '"' || ch === '\\' ? `\\${ch}` : ch;
    }
  }
  return `"${out}"`;
}

/** JSON's escapes are Rust's too, except \b, \f and \uXXXX, which none of this text has. */
export function rustString(text) {
  const literal = JSON.stringify(text);
  if (/\\[bfu]/.test(literal)) {
    throw new Error(`No Rust spelling for ${literal}`);
  }
  return literal;
}

/** A floating-point literal. */
export const real = (value) => (Number.isInteger(value) ? value.toFixed(1) : String(value));

/** "audio.nam.fusedEngine" as "audioNamFusedEngine", "AudioNamFusedEngine" and "AUDIO_NAM_FUSED_ENGINE". */
export const camel = (key) => key.replace(/[.\-_]+([A-Za-z0-9])/g, (_, c) => c.toUpperCase());
export const pascal = (key) => camel(key).replace(/^./, (c) => c.toUpperCase());
export const screaming = (key) => camel(key).replace(/([a-z0-9])([A-Z])/g, '$1_$2').toUpperCase();

/** Writes each [file, text], or with --check fails when one differs from what is committed. */
export function writeOrCheck(tool, outputs) {
  if (process.argv.includes('--check')) {
    const stale = outputs.filter(([file, text]) => {
      const out = path.join(ROOT, file);
      return !fs.existsSync(out) || fs.readFileSync(out, 'utf8').replace(/\r\n/g, '\n') !== text;
    });
    if (stale.length > 0) {
      console.error(`[${tool}] out of date: ${stale.map(([file]) => file).join(', ')}; run: node tools/${tool}.mjs`);
      process.exit(1);
    }
    console.log(`[${tool}] OK`);
    return;
  }
  for (const [file, text] of outputs) {
    fs.writeFileSync(path.join(ROOT, file), text, 'utf8');
    console.log(`[${tool}] wrote`, file);
  }
}
