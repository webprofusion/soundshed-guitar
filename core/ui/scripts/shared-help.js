/**
 * The help topics in data/ui-shared.json, for one UI. Used by tools/gen-ui-shared.mjs (Nano Q and
 * Rune) and by assemble-html.js, which fills in the web page's.
 */

/** The topics `ui` ("web", "nanoq" or "rune") shows, with its own body where it has one. */
function helpTopicsFor(doc, ui) {
  return doc.helpTopics
    .filter((topic) => !topic.only || topic.only.includes(ui))
    .map((topic) => ({ ...topic, body: topic[`${ui}Body`] ?? topic.body }));
}

const escapeHtml = (text) =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** The web Help page's sections. A topic's link label becomes the link where its body says it. */
function helpTopicsHtml(doc) {
  return helpTopicsFor(doc, 'web').map((topic) => {
    let body = escapeHtml(topic.body);
    if (topic.linkUrl) {
      const label = escapeHtml(topic.linkLabel);
      const link = `<a href="${escapeHtml(topic.linkUrl)}" target="_blank" rel="noopener noreferrer">${label}</a>`;
      body = body.replace(label, () => link);
    }
    return [
      '            <div class="settings-section help-section">',
      `              <h3>${escapeHtml(topic.title)}</h3>`,
      `              <p class="settings-help-copy">${body}</p>`,
      '            </div>',
    ].join('\n');
  }).join('\n\n');
}

module.exports = { helpTopicsFor, helpTopicsHtml };
