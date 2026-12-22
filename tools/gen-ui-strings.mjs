#!/usr/bin/env node
/**
 * Builds the app's text into each UI, and checks nothing else is typed in.
 *
 *   core/ui/data/strings/en.json    every string, by key
 *
 * writes
 *
 *   core/ui/ts/generated/strings.ts              read by ts/i18n.ts: tr("looper.recNow")
 *   core/src/i18n/Strings.generated.cpp          read by i18n/Strings.h: Tr("looper.recNow")
 *   nano-rune/src/strings_en.rs                  read by i18n.rs: tr("looper.recNow")
 *
 * The text in the other shared data files (features.json's labels, ui-shared.json's help topics) is
 * theirs; each piece gets a key here (data.features.looper.label) for a translation to name.
 *
 * A translation is core/ui/data/strings/<code>.json, the same keys with the language's text, listed
 * in languages.json. It may lack any of them: those show in English.
 *
 * A string is text with {placeholders}, or { "one": …, "other": … } to choose by its {count}.
 * The web page's markup names a key as {{looper.recNow}}.
 *
 *   node tools/gen-ui-strings.mjs              write the files
 *   node tools/gen-ui-strings.mjs --check      fail when one is out of date, when code names a key
 *                                              the catalogue lacks or passes the wrong arguments,
 *                                              when a key is unused, or when a file has more text
 *                                              typed into it than strings-ratchet.json allows
 *   node tools/gen-ui-strings.mjs --export [CODE]  print the English a translation still lacks (all of
 *                                              it without a code), to hand to a translator
 *   node tools/gen-ui-strings.mjs --list PATH  show the text typed into one file
 *   node tools/gen-ui-strings.mjs --update     lower the allowance to what is there now
 */

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

import { ROOT, camel, cppString, pascal, readJson, rustString, writeOrCheck } from './lib/codegen.mjs';
import { findHtmlText, findTsText, isTypedText, textOf, trCalls } from './lib/ui-text.mjs';
import { findCppText, findEngineText, findRustText, nativeTrCalls } from './lib/ui-text-native.mjs';

const CATALOGUE = 'core/ui/data/strings/en.json';
const RATCHET = 'tools/strings-ratchet.json';
const check = process.argv.includes('--check');
const strings = readJson(CATALOGUE);
const keys = Object.keys(strings);
const problems = [];

const placeholders = (entry) => new Set([...(typeof entry === 'string' ? entry : entry.one + entry.other).matchAll(/\{(\w+)\}/g)].map((m) => m[1]));

for (const [key, entry] of Object.entries(strings)) {
  if (!/^[a-z]\w*(\.\w+)+$/.test(key)) problems.push(`${CATALOGUE}: "${key}" is not an area.name key`);
  if (typeof entry !== 'string' && (typeof entry.one !== 'string' || typeof entry.other !== 'string')) problems.push(`${CATALOGUE}: "${key}" needs "one" and "other"`);
}
for (let i = 1; i < keys.length; i++) if (keys[i] < keys[i - 1]) { problems.push(`${CATALOGUE}: "${keys[i]}" is out of order; keep the keys sorted`); break; }

// ── Text in the other data files, and the translations ──────────────

const LANGUAGES = 'core/ui/data/strings/languages.json';
const languages = readJson(LANGUAGES);

const dataStrings = {};
function addData(key, text) { if (typeof text === 'string' && /[A-Za-z]{2}/.test(text)) dataStrings[`data.${key}`] = text; }
{
  const shared = readJson('core/ui/data/ui-shared.json');
  for (const topic of shared.helpTopics) for (const part of ['title', 'body', 'webBody', 'nanoqBody', 'runeBody']) addData(`help.${camel(topic.id)}.${part}`, topic[part]);
  for (const [code, text] of Object.entries(shared.looperNotices)) addData(`looperNotices.${code}`, text);
  for (const spec of shared.blendParamSpecs) addData(`blendParams.${spec.id}`, spec.label);
  for (const [id, spec] of Object.entries(shared.practiceFaderSpecs)) addData(`practiceFaders.${id}`, spec.label);
  for (const rate of shared.renderSampleRates) addData(`renderSampleRates.r${rate.value}`, /^[\d.]+ k?Hz$/.test(rate.label) ? '' : rate.label);
  for (const group of readJson('core/ui/data/features.json').groups) {
    for (const part of ['title', 'description']) addData(`featureGroups.${group.id}.${part}`, group[part]);
    for (const feature of group.features) for (const part of ['label', 'description']) addData(`features.${feature.id}.${part}`, feature[part]);
  }
  const licences = readJson('core/ui/data/licences.json');
  for (const licence of [...licences.creativeCommons, ...licences.otherImageLicences]) addData(`licences.${camel(licence.id)}`, licence.label);
  for (const [id, category] of Object.entries(readJson('core/ui/data/effect-presentation.json').categories)) addData(`effectCategories.${id}`, category.name);
}

const english = { ...strings, ...dataStrings };
const translations = {};
for (const { code, test } of languages) {
  if (code === 'en' || test) continue;
  const file = `core/ui/data/strings/${code}.json`;
  const given = readJson(file);
  translations[code] = {};
  for (const [key, entry] of Object.entries(given)) {
    if (!(key in english)) { problems.push(`${file}: "${key}" is not a key`); continue; }
    if ((typeof entry === 'string') !== (typeof english[key] === 'string')) { problems.push(`${file}: "${key}" needs ${typeof entry === 'string' ? '"one" and "other"' : 'one text'}`); continue; }
    const wanted = placeholders(english[key]);
    for (const name of wanted) if (!placeholders(entry).has(name)) problems.push(`${file}: "${key}" leaves out {${name}}`);
    for (const name of placeholders(entry)) if (!wanted.has(name)) problems.push(`${file}: "${key}" has {${name}}, which it is not given`);
    translations[code][key] = entry;
  }
}

const exporting = process.argv.indexOf('--export');
if (exporting > 0) {
  const done = translations[process.argv[exporting + 1]] ?? {};
  console.log(JSON.stringify(Object.fromEntries(Object.entries(english).filter(([key]) => !(key in done))), null, 2));
  process.exit(0);
}

// ── The generated files ─────────────────────────────────────────────

const NOTE = `Generated by tools/gen-ui-strings.mjs from ${CATALOGUE}. Do not edit.`;

const tsFile = [
  `/** ${NOTE} */`,
  '',
  'export const STRINGS = {',
  ...Object.entries(strings).map(([key, entry]) => `  ${JSON.stringify(key)}: ${typeof entry === 'string'
    ? JSON.stringify(entry) : `{ one: ${JSON.stringify(entry.one)}, other: ${JSON.stringify(entry.other)} }`},`),
  '} as const;',
  '',
  '/** The text in the other shared data files, for a translation to find by its English. */',
  `export const DATA_STRINGS: Readonly<Record<string, string>> = ${JSON.stringify(dataStrings, null, 2)};`,
  '',
  '/** Each language other than English, by its code. */',
  `export const TRANSLATIONS: Readonly<Record<string, Readonly<Record<string, string | { readonly one: string; readonly other: string }>>>> = ${JSON.stringify(translations, null, 2)};`,
  '',
  'export type StringKey = keyof typeof STRINGS;',
  '',
].join('\n');

const cppEntry = ([key, entry]) => `    {${cppString(key)}, ${typeof entry === 'string'
  ? `nullptr, ${cppString(entry)}` : `${cppString(entry.one)}, ${cppString(entry.other)}`}},`;
const cppName = (code) => `k${pascal(code)}`;

// MSVC takes at most 16 KB in one literal; none is near it.
const cppFile = [
  `// ${NOTE}`,
  '',
  '#include "i18n/Strings.h"',
  '',
  'namespace guitarfx',
  '{',
  '// clang-format off',
  'extern const StringEntry kEnglishStrings[] = {',
  ...Object.entries(strings).map(cppEntry),
  '};',
  '',
  'extern const StringEntry kDataStrings[] = {',
  ...Object.entries(dataStrings).map(([key, text]) => `    {${cppString(key)}, nullptr, ${cppString(text)}},`),
  '};',
  ...Object.entries(translations).flatMap(([code, entries]) => ['', `static const StringEntry ${cppName(code)}[] = {`, ...Object.entries(entries).map(cppEntry), '};']),
  '',
  '// The one without a code ends it: a list may not be empty.',
  'extern const Translation kTranslations[] = {',
  ...Object.keys(translations).map((code) => `    {${cppString(code)}, ${cppName(code)}, std::size(${cppName(code)})},`),
  '    {"", nullptr, 0},',
  '};',
  '',
  'extern const LanguageInfo kLanguages[] = {',
  ...languages.map(({ code, name, test }) => `    {${cppString(code)}, ${cppString(name)}, ${test === true}},`),
  '};',
  '// clang-format on',
  '',
  'extern const std::size_t kEnglishStringCount = std::size(kEnglishStrings);',
  'extern const std::size_t kDataStringCount = std::size(kDataStrings);',
  'extern const std::size_t kTranslationCount = std::size(kTranslations) - 1;',
  'extern const std::size_t kLanguageCount = std::size(kLanguages);',
  '} // namespace guitarfx',
  '',
].join('\n');

const rustEntry = ([key, entry]) => `    StringEntry { key: ${rustString(key)}, one: ${rustString(typeof entry === 'string' ? '' : entry.one)}, other: ${rustString(typeof entry === 'string' ? entry : entry.other)} },`;

const rustFile = [
  `//! ${NOTE}`,
  '',
  'use crate::i18n::StringEntry;',
  '',
  '#[rustfmt::skip]',
  'pub static ENGLISH: &[StringEntry] = &[',
  ...Object.entries(strings).map(rustEntry),
  '];',
  '',
  '/// The text in the other shared data files, for a translation to find by its English.',
  '#[rustfmt::skip]',
  'pub static DATA: &[StringEntry] = &[',
  ...Object.entries(dataStrings).map(rustEntry),
  '];',
  '',
  '/// Each language other than English, by its code.',
  '#[rustfmt::skip]',
  'pub static TRANSLATIONS: &[(&str, &[StringEntry])] = &[',
  ...Object.entries(translations).flatMap(([code, entries]) => [`    (${rustString(code)}, &[`, ...Object.entries(entries).map((entry) => `    ${rustEntry(entry)}`), '    ]),']),
  '];',
  '',
].join('\n');

// ── The code that names them ────────────────────────────────────────

const git = (...paths) => execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', ...paths], { cwd: ROOT, maxBuffer: 1 << 26 }).toString().trim().split('\n').filter((f) => fs.existsSync(path.join(ROOT, f)));
const SOURCES = [
  { files: git('core/ui/ui-components').filter((f) => f.endsWith('.html')), find: (_, source) => findHtmlText(source) },
  { files: git('core/ui/ts').filter((f) => f.endsWith('.ts') && !/\/generated\/|\.d\.ts$|\/themes\.ts$|\/effectGuids\.ts$/.test(f)), find: findTsText },
  { files: git('nanoq/src', 'core/src/uiclient').filter((f) => /\.(cpp|h|mm)$/.test(f) && !/generated|\/debug\/|DevDriver|nanoq_entry/.test(f)), find: (_, source) => findCppText(source) },
  { files: git('core/src').filter((f) => /\.(cpp|h)$/.test(f) && !/\/(uiclient|dsp|storage|i18n|compat)\/|generated/.test(f)), find: findEngineText },
  { files: git('juce/source').filter((f) => /\.(cpp|h|mm)$/.test(f)), find: () => [] },
  { files: git('nano-rune/src').filter((f) => f.endsWith('.rs') && !/(ui_shared|app_config|i18n|strings_en|rehearsal|embed_ffi|embed_ffi_win|src\/lib|\/tests)\.rs$|\.generated\.rs$/.test(f)), find: (_, source) => findRustText(source) },
];

function checkUses() {
  const used = new Set();
  const typed = {};
  for (const { files, find } of SOURCES) {
    for (const file of files) {
      const source = fs.readFileSync(path.join(ROOT, file), 'utf8');
      const uses = file.endsWith('.html') ? source.matchAll(/\{\{([\w.]+)\}\}/g) : source.matchAll(/\b(?:tr|trHtml|tr_args|tr_upper|Tr|TrUpper)\(\s*"([^"]+)"/g);
      for (const [, key] of uses) {
        used.add(key);
        if (!(key in strings)) problems.push(`${file}: "${key}" is not in ${CATALOGUE}`);
        else if (file.endsWith('.html') && placeholders(strings[key]).size > 0) problems.push(`${file}: "${key}" needs arguments, which markup cannot give it`);
      }
      // A key kept in a table and looked up later.
      for (const [, key] of source.matchAll(/"([a-z]\w*(?:\.\w+)+)"/g)) if (key in strings) used.add(key);
      const calls = file.endsWith('.ts') ? trCalls(file, source) : file.endsWith('.html') ? [] : nativeTrCalls(source, file.endsWith('.rs'));
      for (const { key, given } of calls) {
        for (const name of strings[key] && given ? placeholders(strings[key]) : []) if (!given.has(name)) problems.push(`${file}: "${key}" is not given {${name}}`);
      }
      const count = find(file, source).filter((site) => isTypedText(site)).length;
      if (count > 0) typed[file] = count;
    }
  }
  for (const key of keys) if (!used.has(key)) problems.push(`${CATALOGUE}: "${key}" is not used`);
  return typed;
}

const listed = process.argv.indexOf('--list');
if (listed > 0) {
  const file = process.argv[listed + 1].replace(/\\/g, '/');
  const { find } = SOURCES.find(({ files }) => files.includes(file)) ?? {};
  if (!find) throw new Error(`${file} is not one of the UIs' sources`);
  for (const site of find(file, fs.readFileSync(path.join(ROOT, file), 'utf8')).filter((s) => isTypedText(s))) console.log(`${file}:${site.line}  ${textOf(site.parts).replace(//g, '{}')}`);
  process.exit(0);
}

writeOrCheck('gen-ui-strings', [
  ['core/ui/ts/generated/strings.ts', tsFile],
  ['core/src/i18n/Strings.generated.cpp', cppFile],
  ['nano-rune/src/strings_en.rs', rustFile],
]);

if (check || process.argv.includes('--update')) {
  const typed = checkUses();
  const allowed = fs.existsSync(path.join(ROOT, RATCHET)) ? readJson(RATCHET) : {};
  if (process.argv.includes('--update')) fs.writeFileSync(path.join(ROOT, RATCHET), `${JSON.stringify(typed, Object.keys(typed).sort(), 2)}\n`);
  else {
    for (const [file, count] of Object.entries(typed)) {
      if (count > (allowed[file] ?? 0)) problems.push(`${file}: ${count} pieces of text typed in, where ${allowed[file] ?? 0} are allowed. Put it in ${CATALOGUE}, then see: node tools/gen-ui-strings.mjs --list ${file}`);
    }
  }
}
if (problems.length > 0) {
  for (const problem of problems.slice(0, 60)) console.error(`[gen-ui-strings] ${problem}`);
  if (problems.length > 60) console.error(`[gen-ui-strings] … and ${problems.length - 60} more`);
  process.exit(1);
}
