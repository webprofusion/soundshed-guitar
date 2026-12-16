/**
 * Fills in the text of the page's markup: {{looper.recNow}} becomes the string of that key in
 * data/strings/en.json, as HTML. Used by assemble-html.js, and by tests that load a page part.
 */

const fs = require('fs');
const path = require('path');

const CATALOGUE = path.join(__dirname, '..', 'data', 'strings', 'en.json');

const escapeHtml = (text) =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

let strings = null;

function applyStrings(html) {
  strings ??= JSON.parse(fs.readFileSync(CATALOGUE, 'utf8'));
  return html.replace(/\{\{([a-z]\w*(?:\.\w+)+)\}\}/g, (_, key) => {
    const entry = strings[key];
    if (typeof entry !== 'string') throw new Error(`"${key}" is not a string in ${path.relative(process.cwd(), CATALOGUE)}`);
    return escapeHtml(entry);
  });
}

module.exports = { applyStrings };
