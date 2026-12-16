/**
 * Reads the shared icons: core/ui/images/icons holds the effects' artwork and
 * core/ui/images/icons/ui every icon of the interface itself (named ui-*). All three UIs draw
 * these files. The web writes the interface icons into its markup, so that they take the text's
 * colour and cost no request: assemble-html.js fills in <ssg-icon name="ui-save"></ssg-icon>, and
 * tools/gen-ui-icons.mjs writes the ones TypeScript names into ts/generated/uiIcons.ts.
 */

const fs = require('fs');
const path = require('path');

const ICON_FOLDER = path.join(__dirname, '..', 'images', 'icons');

function iconPath(name) {
  return name.startsWith('ui-') ? path.join(ICON_FOLDER, 'ui', `${name}.svg`) : path.join(ICON_FOLDER, `${name}.svg`);
}

function parseAttributes(text) {
  return Object.fromEntries([...text.matchAll(/([\w:-]+)\s*=\s*"([^"]*)"/g)].map((match) => [match[1], match[2]]));
}

/** An SVG's own attributes, without its size, and what it draws. */
function parseIcon(svg, name) {
  const match = /<svg([^>]*)>([\s\S]*)<\/svg>/.exec(svg);
  if (!match) {
    throw new Error(`${name}: not an SVG`);
  }
  const { xmlns: _xmlns, version: _version, width: _width, height: _height, ...attrs } = parseAttributes(match[1]);
  const body = match[2]
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/\s+/g, ' ')
    .replace(/> </g, '><')
    .replace(/ \/>/g, '/>')
    .trim();
  return { attrs, body };
}

function loadIcon(name) {
  const file = iconPath(name);
  if (!fs.existsSync(file)) {
    throw new Error(`No icon ${path.relative(path.join(__dirname, '..', '..', '..'), file)}`);
  }
  return parseIcon(fs.readFileSync(file, 'utf8'), name);
}

/** The icon as inline markup; `attrs` (class, width, stroke-width...) win over the file's. */
function iconMarkup(name, attrs = {}) {
  const icon = loadIcon(name);
  const all = { ...attrs, ...Object.fromEntries(Object.entries(icon.attrs).filter(([key]) => !(key in attrs))) };
  const text = Object.entries(all).map(([key, value]) => `${key}="${value}"`).join(' ');
  return `<svg ${text} aria-hidden="true" focusable="false">${icon.body}</svg>`;
}

/** Fills in every <ssg-icon name="..."></ssg-icon>. */
function applyIcons(html) {
  return html.replace(/<ssg-icon\b([^>]*)><\/ssg-icon>/g, (_tag, text) => {
    const { name, ...attrs } = parseAttributes(text);
    if (!name) {
      throw new Error(`<ssg-icon${text}> has no name`);
    }
    return iconMarkup(name, attrs);
  });
}

module.exports = { ICON_FOLDER, applyIcons, iconMarkup, iconPath, loadIcon, parseIcon };
