#!/usr/bin/env node
// Checks the UI specification (docs/ui-spec/*.md) and builds its outline browser.
//
//   node tools/ui-spec.mjs            check, then write docs/ui-spec/index.html
//   node tools/ui-spec.mjs --check    check only (exit code 1 when something is wrong)
//
// The Markdown is the source. Its rules are in docs/ui-spec/README.md ("How to read an entry"):
// headings 1 to 4 are the outline, the first line under a heading is its summary, and below that
// come only the named fields, in order. The page's look and script are in tools/ui-spec/.

import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const toolsDir = dirname(fileURLToPath(import.meta.url));
const root = join(toolsDir, "..");
const specDir = join(root, "docs", "ui-spec");
const outputPath = join(specDir, "index.html");

const FIELDS = [
  "Available", "Opens from", "Shows", "Controls", "Actions",
  "States", "Rules", "Keys", "Small windows", "See also",
];
const MAX_SUMMARY = 200;
/** Documents that are not part of the outline. */
const NOT_AREAS = new Set(["README.md", "open-questions.md"]);

const problems = [];
function report(file, line, text) {
  problems.push(`${relative(root, join(specDir, file)).replaceAll("\\", "/")}:${line}: ${text}`);
}

/** GitHub's heading anchor. */
function slugify(title) {
  return title.trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, "").replace(/\s/g, "-");
}

/** The area documents, in the order the README's Areas table lists them. */
function areaFiles() {
  const readme = readFileSync(join(specDir, "README.md"), "utf8");
  const listed = [...readme.matchAll(/^\| \[([\w-]+\.md)\]/gm)].map((match) => match[1]);
  const present = readdirSync(specDir).filter((name) => name.endsWith(".md") && !NOT_AREAS.has(name));
  for (const name of present.filter((file) => !listed.includes(file))) {
    report("README.md", 1, `${name} is not in the Areas table`);
  }
  for (const name of listed.filter((file) => !present.includes(file))) {
    report("README.md", 1, `${name} is in the Areas table but does not exist`);
  }
  return listed.filter((file) => present.includes(file));
}

function splitCells(row) {
  return row.trim().replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map((cell) => cell.trim().replaceAll("\\|", "|"));
}

/** Reads one document into its outline, reporting whatever breaks the rules. */
function parseArea(file) {
  const lines = readFileSync(join(specDir, file), "utf8").replaceAll("\r\n", "\n").split("\n");
  const area = file.replace(/\.md$/, "");
  const slugs = new Map();
  const stack = [];
  let areaNode = null;
  let node = null;
  let field = null;
  let itemPath = [];
  let table = null;

  const endBlock = () => { table = null; };

  lines.forEach((line, index) => {
    const at = index + 1;
    const heading = /^(#{1,6})\s+(.*?)\s*$/.exec(line);
    if (heading) {
      endBlock();
      field = null;
      itemPath = [];
      const level = heading[1].length;
      const title = heading[2];
      if (level > 4) { report(file, at, `heading level ${level} is deeper than 4`); }
      if (/[`[\]]|^\d+[.)]/.test(title)) { report(file, at, "a heading has no code, links or numbering"); }
      const slug = slugify(title);
      if (slugs.has(slug)) { report(file, at, `heading "${title}" is also on line ${slugs.get(slug)}`); }
      slugs.set(slug, at);
      node = { id: level === 1 ? area : `${area}/${slug}`, title, level, line: at, summary: "", fields: [], children: [] };
      if (level === 1) {
        if (areaNode) { report(file, at, "a document has one level 1 heading"); }
        areaNode ??= node;
        stack.length = 0;
      } else {
        while (stack.length && stack.at(-1).level >= level) { stack.pop(); }
        const parent = stack.at(-1);
        if (!parent || parent.level !== level - 1) { report(file, at, `heading "${title}" skips a level`); }
        (parent ?? areaNode)?.children.push(node);
      }
      stack.push(node);
      return;
    }
    if (!node) {
      if (line.trim()) { report(file, at, "text before the first heading"); }
      return;
    }
    if (!line.trim()) { endBlock(); return; }
    if (/^\s*(```|~~~|>|!\[|\d+\.\s|<\w)/.test(line)) {
      report(file, at, "code blocks, quotes, images, numbered lists and HTML are not used");
    }

    if (line.startsWith("|")) {
      if (!field) { report(file, at, "a table belongs to a field"); return; }
      if (!table) {
        table = { head: splitCells(line), rows: [] };
        field.blocks.push({ table });
      } else if (!/^\|[\s:|-]+\|?$/.test(line)) {
        const cells = splitCells(line);
        if (cells.length !== table.head.length) {
          report(file, at, `table row has ${cells.length} cells, its head ${table.head.length}`);
        }
        table.rows.push(cells);
      }
      return;
    }
    endBlock();

    const bullet = /^(\s*)[-*]\s+(.*)$/.exec(line);
    if (bullet && bullet[1].length === 0) {
      const named = /^\*\*([^*]+?):?\*\*:?\s*(.*)$/.exec(bullet[2]);
      const name = named?.[1];
      if (!named || !FIELDS.includes(name)) {
        report(file, at, `"${bullet[2].slice(0, 40)}" is not one of the fields (${FIELDS.join(", ")})`);
      }
      if (!node.summary) { report(file, at, `"${node.title}" has no summary sentence`); }
      const last = node.fields.at(-1);
      if (last && FIELDS.indexOf(name) >= 0 && FIELDS.indexOf(name) <= FIELDS.indexOf(last.name)) {
        report(file, at, `field ${name} comes before ${last.name}, once each`);
      }
      field = { name: name ?? "", text: named ? named[2] : bullet[2], blocks: [] };
      node.fields.push(field);
      itemPath = [];
      return;
    }
    if (bullet) {
      if (!field) { report(file, at, "a nested item outside a field"); return; }
      const depth = bullet[1].length / 2;
      if (!Number.isInteger(depth) || depth > 3 || depth > itemPath.length + 1) {
        report(file, at, "nested items are indented by 2 spaces, three deep at most");
      }
      const item = { text: bullet[2], items: [] };
      const at0 = Math.min(Math.max(Math.floor(depth), 1), itemPath.length + 1) - 1;
      itemPath.length = at0;
      const parent = itemPath.at(-1);
      if (parent) {
        parent.items.push(item);
      } else {
        let block = field.blocks.at(-1);
        if (!block?.items) { block = { items: [] }; field.blocks.push(block); }
        block.items.push(item);
      }
      itemPath.push(item);
      return;
    }

    const text = line.trim();
    if (!field) {
      node.summary = node.summary ? `${node.summary} ${text}` : text;
      return;
    }
    if (!/^\s/.test(line)) { report(file, at, "text outside the summary and the fields"); }
    if (itemPath.length) { itemPath.at(-1).text += ` ${text}`; } else { field.text += `${field.text ? " " : ""}${text}`; }
  });

  if (!areaNode) { report(file, 1, "no level 1 heading"); }
  return areaNode;
}

function walk(node, visit) {
  visit(node);
  node.children.forEach((child) => walk(child, visit));
}

function fieldTexts(field) {
  const texts = [field.text];
  const addItems = (items) => items.forEach((item) => { texts.push(item.text); addItems(item.items); });
  for (const block of field.blocks) {
    if (block.items) { addItems(block.items); }
    if (block.table) { [block.table.head, ...block.table.rows].forEach((row) => texts.push(...row)); }
  }
  return texts;
}

const LINK = /\[([^\]]+)\]\(([^)\s]+)\)/g;

/** The outline id a Markdown link points at, or null when it leaves the outline. */
function linkTarget(file, href) {
  if (/^[a-z]+:/i.test(href)) { return null; }
  const [path, anchor] = href.split("#");
  const target = path || file;
  if (target.includes("/") || !target.endsWith(".md") || NOT_AREAS.has(target)) { return null; }
  const area = target.replace(/\.md$/, "");
  return anchor ? `${area}/${anchor}` : area;
}

function checkNodes(areas) {
  const ids = new Set();
  areas.forEach(({ node }) => walk(node, (each) => ids.add(each.id)));
  for (const { file, node: areaNode } of areas) {
    const areaAnchor = `${areaNode.id}/${slugify(areaNode.title)}`;
    walk(areaNode, (node) => {
      if (!node.summary) { report(file, node.line, `"${node.title}" has no summary sentence`); }
      if (node.summary.length > MAX_SUMMARY) {
        report(file, node.line, `the summary of "${node.title}" is ${node.summary.length} characters, ${MAX_SUMMARY} at most`);
      }
      for (const field of node.fields) {
        if (!field.text && !field.blocks.length) { report(file, node.line, `${field.name} of "${node.title}" is empty`); }
      }
      for (const text of [node.summary, ...node.fields.flatMap(fieldTexts)]) {
        for (const [, , href] of text.matchAll(LINK)) {
          const target = linkTarget(file, href);
          if (target ? !ids.has(target) && target !== areaAnchor
            : !/^[a-z]+:/i.test(href) && !existsSync(join(specDir, href.split("#")[0]))) {
            report(file, node.line, `the link ${href} in "${node.title}" goes nowhere`);
          }
        }
      }
    });
  }
}

const escapeHtml = (text) => text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

/** Area titles by file name, so a link written as `[shell.md](shell.md)` reads as the area's name. */
const areaTitles = new Map();

function inlineHtml(file, text) {
  return escapeHtml(text)
    .replace(LINK, (_, label, href) => {
      const target = linkTarget(file, href);
      return `<a href="${target ? `#${target}` : href}">${areaTitles.get(label) ?? label}</a>`;
    })
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>")
    .replace(/(^|[\s(])[*_]([^*_]+)[*_](?=[\s).,;:]|$)/g, "$1<em>$2</em>");
}

function itemsHtml(file, items) {
  return `<ul>${items.map((item) =>
    `<li>${inlineHtml(file, item.text)}${item.items.length ? itemsHtml(file, item.items) : ""}</li>`).join("")}</ul>`;
}

function tableHtml(file, { head, rows }) {
  const cells = (tag, row) => `<tr>${row.map((cell) => `<${tag}>${inlineHtml(file, cell)}</${tag}>`).join("")}</tr>`;
  return `<div class="table"><table><thead>${cells("th", head)}</thead><tbody>${rows.map((row) => cells("td", row)).join("")}</tbody></table></div>`;
}

function fieldHtml(file, field) {
  const blocks = field.blocks.map((block) => block.table ? tableHtml(file, block.table) : itemsHtml(file, block.items)).join("");
  return `<dt>${escapeHtml(field.name)}</dt><dd>${field.text ? `<p>${inlineHtml(file, field.text)}</p>` : ""}${blocks}</dd>`;
}

function nodeHtml(file, node) {
  const leaf = !node.children.length && !node.fields.length;
  const fields = node.fields.length ? `<dl>${node.fields.map((field) => fieldHtml(file, field)).join("")}</dl>` : "";
  const children = node.children.length
    ? `<ul role="group">${node.children.map((child) => nodeHtml(file, child)).join("")}</ul>` : "";
  return `<li role="treeitem" class="node l${node.level}" id="${node.id}"${leaf ? "" : ' aria-expanded="false"'} tabindex="-1">`
    + `<div class="row"><span class="twist" aria-hidden="true"></span><span class="title">${escapeHtml(node.title)}</span>`
    + `<span class="summary">${inlineHtml(file, node.summary)}</span>`
    + `<button type="button" class="focus" tabindex="-1" title="Show only this">Focus</button></div>`
    + (leaf ? "" : `<div class="body">${fields}${children}</div>`) + "</li>";
}

function buildPage(areas) {
  const page = readFileSync(join(toolsDir, "ui-spec", "page.html"), "utf8");
  const parts = {
    STYLE: readFileSync(join(toolsDir, "ui-spec", "page.css"), "utf8"),
    TREE: areas.map(({ file, node }) => nodeHtml(file, node)).join("\n"),
    SCRIPT: readFileSync(join(toolsDir, "ui-spec", "page.js"), "utf8"),
  };
  return page.replace(/<!--(STYLE|TREE|SCRIPT)-->/g, (_, name) => parts[name]);
}

const areas = areaFiles().map((file) => ({ file, node: parseArea(file) })).filter(({ node }) => node);
areas.forEach(({ file, node }) => areaTitles.set(file, node.title));
checkNodes(areas);

if (problems.length) {
  console.error(problems.join("\n"));
  console.error(`\n${problems.length} problem(s) in the UI specification.`);
  process.exitCode = 1;
}
let count = 0;
areas.forEach(({ node }) => walk(node, () => { count += 1; }));
if (!process.argv.includes("--check")) {
  writeFileSync(outputPath, buildPage(areas));
  console.log(`Wrote ${relative(root, outputPath)}: ${areas.length} areas, ${count} entries.`);
} else if (!problems.length) {
  console.log(`UI specification is sound: ${areas.length} areas, ${count} entries.`);
}
