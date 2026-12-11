/**
 * The Tone 3000 tab's tone page: one tone as a page of its own, in place of the old Details
 * dialog. A banner with the tone's picture, title, creator, facts and the import actions; the
 * description, tags and gear beside the model list; then "More from <creator>" and "Similar
 * tones" rows, whose cards open their tone's page on top of this one (Back steps down again).
 *
 * Requests: the model list when a tone's page first opens (kept with that page, so Back does
 * not fetch it again), and one search per row, sent only when the row scrolls into view and
 * kept for an hour (tone3000TonePageModel.ts).
 */

import { escapeHtml } from "./utils.js";
import { dispatchResourceItemDragStart, inferTone3000ResourceType } from "./signalPath/resourceItemDragEvents.js";
import { showNotification } from "./notifications.js";
import { ensureTone3000Session, isTone3000AuthReady, isTone3000SignedIn, tone3000AuthenticatedFetch } from "./tone3000.js";
import {
  ensureTone3000FavoritesLoaded,
  isTone3000ToneFavoritePending,
  isTone3000ToneFavorited,
  toggleTone3000ToneFavorite,
} from "./tone3000Favorites.js";
import { buildTone3000SearchUrl, extractTone3000Tones } from "./tone3000Api.js";
import { backfillTone3000ResourceImages, getTone3000ImageUrl } from "./tone3000Shared.js";
import type { Tone3000Model, Tone3000Tone } from "./tone3000ApiTypes.js";
import {
  describeTone3000Contents,
  describeTone3000Gear,
  formatTone3000CompactCount,
  getTone3000CreatorLabel,
  getTone3000Initials,
  isLoadableTone3000Tone,
  isTone3000IrTone,
  safeTone3000PictureUrl,
} from "./tone3000DiscoverModel.js";
import {
  describeTone3000Licence,
  describeTone3000Published,
  formatTone3000Description,
  getCachedTone3000Row,
  initialTone3000ModelSelection,
  pickTone3000SimilarSearch,
  storeTone3000Row,
} from "./tone3000TonePageModel.js";
import { licenceUrl } from "./remoteResources.js";
import { avatarMarkup, creatorButtonMarkup } from "./tone3000Markup.js";
import { getTone3000HotListRank } from "./tone3000Discover.js";
import { getImportedTone3000ModelIds, getTone3000ImportStatus } from "./tone3000LibraryStatus.js";

export interface Tone3000TonePageHooks {
  fetchModels(tone: Tone3000Tone): Promise<Tone3000Model[]>;
  importModels(tone: Tone3000Tone, models: Tone3000Model[], createBlend: boolean, onProgress: (done: number, total: number) => void): Promise<void>;
  /** Shows a creator's tones in Search. */
  browseCreator(username: string, label: string): void;
  /** Shows a search in Search, kept to the gear's category when there is one. */
  searchFor(query: string, gear?: string): void;
  /** Opens Tone2Vec similarity search seeded by an A2 model from this tone. */
  findSimilarModel?: (tone: Tone3000Tone, model: Tone3000Model) => void;
  /** "Back to Discover", "Back to results": where Back goes once the last page is closed. */
  backLabel(): string;
  /** The last page closed: the tab shows its list again. */
  onClose(): void;
}

interface PageEntry {
  tone: Tone3000Tone;
  /** null while loading. */
  models: Tone3000Model[] | null;
  modelsError: string | null;
  selected: Set<string>;
  importing: boolean;
  progress: string;
  descriptionOpen: boolean;
  scrollTop: number;
}

type RowKind = "creator" | "similar";

const ROW_SIZE = 12;

let root: HTMLElement | null = null;
let hooks: Tone3000TonePageHooks | null = null;
const stack: PageEntry[] = [];
let rowObserver: IntersectionObserver | null = null;

function current(): PageEntry | null {
  return stack[stack.length - 1] ?? null;
}

export function isTone3000TonePageOpen(): boolean {
  return stack.length > 0;
}

// ── Markup ──────────────────────────────────────────────────────────────────────

function pictureMarkup(tone: Tone3000Tone, className: string): string {
  const picture = getTone3000ImageUrl(tone);
  return `<span class="${escapeHtml(className)}" aria-hidden="true">
      <span>${escapeHtml(getTone3000Initials(tone.title ?? ""))}</span>
      ${picture ? `<img src="${escapeHtml(picture)}" alt="" loading="lazy" />` : ""}
    </span>`;
}

function factsMarkup(tone: Tone3000Tone): string {
  const facts: string[] = [`<span class="t3k-fact">${escapeHtml(describeTone3000Contents(tone))}</span>`];
  const rank = getTone3000HotListRank(tone);
  if (rank) {
    facts.unshift(`<span class="t3k-fact t3k-fact--hot">#${rank} on the hot list</span>`);
  }
  const licence = describeTone3000Licence(tone.license);
  if (licence) {
    const url = licenceUrl(tone.license);
    facts.push(url
      ? `<a class="t3k-fact t3k-fact--link" href="${escapeHtml(url)}" rel="noopener">${escapeHtml(licence)}</a>`
      : `<span class="t3k-fact">${escapeHtml(licence)}</span>`);
  }
  const published = describeTone3000Published(tone);
  if (published) {
    facts.push(`<span class="t3k-fact">Published ${escapeHtml(published)}</span>`);
  }
  const status = getTone3000ImportStatus(tone).status;
  if (status !== "none") {
    facts.push(`<span class="t3k-fact t3k-fact--library">${status === "imported" ? "✓ In your library" : "Partly in your library"}</span>`);
  }
  return facts.join("");
}

function actionsMarkup(entry: PageEntry): string {
  const tone = entry.tone;
  const count = entry.selected.size;
  const ready = Boolean(entry.models?.length) && !entry.importing;
  const sourceUrl = safeTone3000PictureUrl(tone.url);
  const blend = isTone3000IrTone(tone)
    ? ""
    : `<button type="button" class="t3k-btn t3k-btn--glass" data-t3k-action="blend"${ready && count ? "" : " disabled"} title="Import the selected models and blend them in one slot">Import &amp; create blend</button>`;
  const label = entry.importing
    ? "Importing…"
    : entry.models === null
      ? "Import"
      : `Import ${count === 1 ? "1 model" : `${count} models`}`;
  const signedIn = isTone3000SignedIn();
  const favorited = signedIn && isTone3000ToneFavorited(tone.id);
  const favPending = signedIn && isTone3000ToneFavoritePending(tone.id);
  const favTitle = favorited ? "Remove from Tone3000 favourites" : "Add to Tone3000 favourites";
  const favButton = signedIn
    ? `<button type="button" class="t3k-btn t3k-btn--glass t3k-btn--favorite${favorited ? " is-active" : ""}"`
      + ` data-t3k-action="favorite"`
      + ` title="${escapeHtml(favTitle)}" aria-label="${escapeHtml(favTitle)}"`
      + ` aria-pressed="${favorited ? "true" : "false"}"${favPending ? " disabled" : ""}>`
      + `<span class="t3k-fav-heart" aria-hidden="true">${favorited ? "♥" : "♡"}</span>`
      + ` ${favorited ? "Favourited" : "Favourite"}</button>`
    : "";
  return `
    <button type="button" class="t3k-btn t3k-btn--solid" data-t3k-action="import"${ready && count ? "" : " disabled"}>${escapeHtml(label)}</button>
    ${blend}
    ${favButton}
    ${sourceUrl ? `<a class="t3k-btn t3k-btn--glass t3k-btn--link" href="${escapeHtml(sourceUrl)}" rel="noopener" title="Open this tone on tone3000.com">Tone3000 <span aria-hidden="true">↗</span></a>` : ""}
    <span class="t3k-page-progress" aria-live="polite">${escapeHtml(entry.progress)}</span>`;
}

function chipsMarkup(values: string[], gear: string | undefined): string {
  return values.map((value) =>
    `<button type="button" class="t3k-chip" data-t3k-action="search" data-query="${escapeHtml(value)}" data-gear="${escapeHtml(gear ?? "")}" title="Search for ${escapeHtml(value)}">${escapeHtml(value)}</button>`).join("");
}

function aboutMarkup(entry: PageEntry): string {
  const tone = entry.tone;
  const description = formatTone3000Description(tone.description);
  const tags = (tone.tags ?? []).map((tag) => tag?.name?.trim() ?? "").filter(Boolean);
  const makes = (tone.makes ?? []).map((make) => make?.name?.trim() ?? "").filter(Boolean);
  const gear = String(tone.gear ?? "") || undefined;
  return `
    <section class="t3k-page-about" aria-label="About this tone">
      <h3>About this tone</h3>
      ${description
        ? `<div class="t3k-page-description${entry.descriptionOpen ? "" : " is-clamped"}">${description}</div>
           <button type="button" class="t3k-text-btn t3k-page-more" data-t3k-action="description" hidden>${entry.descriptionOpen ? "Show less" : "Show more"}</button>`
        : `<p class="t3k-page-muted">The creator has not written a description.</p>`}
      ${makes.length ? `<h4>Captured gear</h4><div class="t3k-chips">${chipsMarkup(makes, gear)}</div>` : ""}
      ${tags.length ? `<h4>Tags</h4><div class="t3k-chips">${chipsMarkup(tags, gear)}</div>` : ""}
    </section>`;
}

function modelRowsMarkup(entry: PageEntry): string {
  if (entry.modelsError) {
    return `<p class="t3k-page-muted">Models could not be loaded: ${escapeHtml(entry.modelsError)}</p>`;
  }
  if (entry.models === null) {
    return `<p class="t3k-page-muted">Loading models…</p>`;
  }
  if (!entry.models.length) {
    return `<p class="t3k-page-muted">This tone has no models to import.</p>`;
  }
  const imported = getImportedTone3000ModelIds(entry.tone);
  const allowSimilar = Boolean(hooks?.findSimilarModel) && !isTone3000IrTone(entry.tone);
  return `<ul class="t3k-model-list">${entry.models.map((model) => {
    const id = String(model.id);
    const architecture = model.architecture_version === "2" ? "A2" : model.architecture_version === "1" ? "A1" : "";
    const facts = [architecture, model.size && model.size !== "custom" ? model.size : ""].filter(Boolean).join(" · ");
    const similarBtn = allowSimilar && model.architecture_version === "2"
      ? `<button type="button" class="t3k-text-btn t3k-model-similar-btn" data-t3k-action="similar-model" data-model-id="${escapeHtml(id)}" title="Find similar A2 captures using Tone2Vec">Find similar</button>`
      : "";
    return `
      <li class="t3k-model-row" data-resource-drag-item="true" data-model-id="${escapeHtml(id)}">
        <label>
          <input type="checkbox" class="t3k-model-select" data-model-id="${escapeHtml(id)}"${entry.selected.has(id) ? " checked" : ""}${entry.importing ? " disabled" : ""} />
          <span class="t3k-model-name">${escapeHtml(model.name || id)}</span>
          ${facts ? `<span class="t3k-model-facts">${escapeHtml(facts)}</span>` : ""}
          ${imported.has(id) ? `<span class="t3k-model-owned" title="Already in your library">✓</span>` : ""}
        </label>
        ${similarBtn}
      </li>`;
  }).join("")}</ul>`;
}

function modelsMarkup(entry: PageEntry): string {
  const total = entry.models?.length ?? 0;
  const ir = isTone3000IrTone(entry.tone);
  return `
    <section class="t3k-page-models" aria-label="${ir ? "IRs" : "Models"}">
      <header class="t3k-page-models-head">
        <h3>${ir ? "IRs" : "Models"}${total ? ` <span>${entry.selected.size} of ${total} selected</span>` : ""}</h3>
        ${total > 1 ? `<div class="t3k-page-models-select">
          <button type="button" class="t3k-text-btn" data-t3k-action="select-all"${entry.importing ? " disabled" : ""}>All</button>
          <button type="button" class="t3k-text-btn" data-t3k-action="select-none"${entry.importing ? " disabled" : ""}>None</button>
        </div>` : ""}
      </header>
      <div class="t3k-page-model-body">${modelRowsMarkup(entry)}</div>
    </section>`;
}

function rowShellMarkup(kind: RowKind, entry: PageEntry): string {
  const tone = entry.tone;
  if (kind === "creator") {
    const username = (tone.user?.username ?? "").replace(/^@+/, "");
    if (!username) return "";
    const label = getTone3000CreatorLabel(tone.user);
    return `
      <section class="t3k-page-row" data-row="creator" aria-label="More from ${escapeHtml(label)}">
        <header class="t3k-section-head">
          <div class="t3k-page-row-title">${avatarMarkup(tone.user, "sm")}<h4>More from ${escapeHtml(label)}</h4></div>
          <button type="button" class="t3k-text-btn" data-t3k-action="creator" data-username="${escapeHtml(username)}" data-label="${escapeHtml(label)}">See all →</button>
        </header>
        <div class="t3k-poster-strip" data-row-body="creator"><p class="t3k-page-muted">Loading…</p></div>
      </section>`;
  }
  const similar = pickTone3000SimilarSearch(tone);
  if (!similar) return "";
  return `
    <section class="t3k-page-row" data-row="similar" aria-label="Similar tones">
      <header class="t3k-section-head">
        <div class="t3k-page-row-title"><h4>Similar tones</h4><span class="t3k-page-row-sub">${escapeHtml(similar.label)}</span></div>
        <button type="button" class="t3k-text-btn" data-t3k-action="search" data-query="${escapeHtml(similar.query)}" data-gear="${escapeHtml(String(tone.gear ?? ""))}">See all →</button>
      </header>
      <div class="t3k-poster-strip" data-row-body="similar"><p class="t3k-page-muted">Loading…</p></div>
    </section>`;
}

function posterMarkup(tone: Tone3000Tone): string {
  const owned = getTone3000ImportStatus(tone).status !== "none";
  return `
    <button type="button" class="t3k-poster" data-t3k-action="tone" data-tone-id="${escapeHtml(String(tone.id))}" title="${escapeHtml(tone.title ?? "")}">
      ${pictureMarkup(tone, "t3k-poster-art")}
      ${owned ? `<span class="t3k-poster-owned" title="In your library">✓</span>` : ""}
      <span class="t3k-poster-title">${escapeHtml(tone.title?.trim() || "Untitled tone")}</span>
      <span class="t3k-poster-meta">${escapeHtml(describeTone3000Gear(tone.gear))} · <span aria-hidden="true">↓</span> ${formatTone3000CompactCount(tone.downloads_count)}</span>
    </button>`;
}

function pageMarkup(entry: PageEntry): string {
  const tone = entry.tone;
  const picture = getTone3000ImageUrl(tone);
  const previous = stack[stack.length - 2];
  const back = previous ? `Back to ${previous.tone.title?.trim() || "the last tone"}` : hooks?.backLabel() ?? "Back";
  const format = isTone3000IrTone(tone) ? "IR" : "NAM";
  return `
    <div class="t3k-page-bar">
      <button type="button" class="t3k-back" data-t3k-action="back"><span aria-hidden="true">←</span> ${escapeHtml(back)}</button>
    </div>
    <section class="t3k-page-hero">
      ${picture ? `<img class="t3k-page-backdrop" src="${escapeHtml(picture)}" alt="" aria-hidden="true" />` : ""}
      <div class="t3k-page-hero-inner">
        ${pictureMarkup(tone, "t3k-page-cover")}
        <div class="t3k-page-head">
          <div class="t3k-eyebrow">${escapeHtml(describeTone3000Gear(tone.gear))} · ${format}</div>
          <h2 class="t3k-page-title">${escapeHtml(tone.title?.trim() || "Untitled tone")}</h2>
          <div class="t3k-hero-by">${avatarMarkup(tone.user, "sm")}<span>by</span>${creatorButtonMarkup(tone.user, "t3k-hero-creator")}</div>
          <div class="t3k-page-facts">${factsMarkup(tone)}</div>
          <div class="t3k-hero-stats">
            <span><span aria-hidden="true">↓</span> <strong>${(tone.downloads_count ?? 0).toLocaleString()}</strong> downloads</span>
            <span><span aria-hidden="true">♥</span> <strong>${(tone.favorites_count ?? 0).toLocaleString()}</strong> favourites</span>
          </div>
          <div class="t3k-page-actions">${actionsMarkup(entry)}</div>
        </div>
      </div>
    </section>
    <div class="t3k-page-body">
      ${aboutMarkup(entry)}
      ${modelsMarkup(entry)}
    </div>
    ${rowShellMarkup("creator", entry)}
    ${rowShellMarkup("similar", entry)}`;
}

// ── Drawing ─────────────────────────────────────────────────────────────────────

function render(): void {
  const entry = current();
  if (!root || !entry) {
    return;
  }
  root.innerHTML = `<div class="t3k-page">${pageMarkup(entry)}</div>`;
  syncDescriptionToggle();
  observeRows(entry);
}

/** Redraws the parts an import or a selection changes, leaving the rest (and the scroll) alone. */
function renderLive(): void {
  const entry = current();
  if (!root || !entry) {
    return;
  }
  const actions = root.querySelector(".t3k-page-actions");
  if (actions) actions.innerHTML = actionsMarkup(entry);
  const stats = root.querySelector(".t3k-hero-stats");
  if (stats) {
    stats.innerHTML = `
      <span><span aria-hidden="true">↓</span> <strong>${(entry.tone.downloads_count ?? 0).toLocaleString()}</strong> downloads</span>
      <span><span aria-hidden="true">♥</span> <strong>${(entry.tone.favorites_count ?? 0).toLocaleString()}</strong> favourites</span>`;
  }
  const facts = root.querySelector(".t3k-page-facts");
  if (facts) facts.innerHTML = factsMarkup(entry.tone);
  const models = root.querySelector(".t3k-page-models");
  if (models) models.outerHTML = modelsMarkup(entry);
}

/** "Show more" only when the clamped description is cut off. */
function syncDescriptionToggle(): void {
  const description = root?.querySelector<HTMLElement>(".t3k-page-description");
  const toggle = root?.querySelector<HTMLElement>(".t3k-page-more");
  if (!description || !toggle) {
    return;
  }
  const open = !description.classList.contains("is-clamped");
  toggle.hidden = !open && description.scrollHeight <= description.clientHeight + 2;
}

function renderRow(kind: RowKind, body: string): void {
  const target = root?.querySelector<HTMLElement>(`[data-row-body="${kind}"]`);
  if (target) {
    target.innerHTML = body;
  }
}

// ── Requests ────────────────────────────────────────────────────────────────────

function rowRequest(kind: RowKind, tone: Tone3000Tone): { key: string; params: URLSearchParams } | null {
  const params = new URLSearchParams({ page: "1", page_size: String(ROW_SIZE + 1), sort: "downloads-all-time" });
  if (kind === "creator") {
    const username = (tone.user?.username ?? "").replace(/^@+/, "");
    if (!username) return null;
    params.set("creators", username);
    return { key: `creator:${username.toLowerCase()}`, params };
  }
  const similar = pickTone3000SimilarSearch(tone);
  if (!similar) return null;
  params.set("query", similar.query);
  if (similar.gear) params.set("gear", similar.gear);
  return { key: `similar:${similar.query.toLowerCase()}|${similar.gear ?? ""}`, params };
}

async function loadRow(kind: RowKind, entry: PageEntry): Promise<void> {
  const request = rowRequest(kind, entry.tone);
  if (!request) {
    return;
  }
  const show = (tones: Tone3000Tone[]): void => {
    if (current() !== entry) return;
    const others = tones.filter((tone) => String(tone.id) !== String(entry.tone.id) && isLoadableTone3000Tone(tone)).slice(0, ROW_SIZE);
    renderRow(kind, others.length
      ? others.map(posterMarkup).join("")
      : `<p class="t3k-page-muted">${kind === "creator" ? "Nothing else from this creator yet." : "Nothing similar found."}</p>`);
  };

  const cached = getCachedTone3000Row(request.key);
  if (cached) {
    show(cached);
    return;
  }

  try {
    await ensureTone3000Session();
    if (!isTone3000AuthReady()) {
      if (current() === entry) renderRow(kind, `<p class="t3k-page-muted">Add a Tone3000 API key in Settings to see more.</p>`);
      return;
    }
    const response = await tone3000AuthenticatedFetch(buildTone3000SearchUrl(request.params));
    if (!response.ok) {
      throw new Error(`Tone3000 answered ${response.status}`);
    }
    const tones = extractTone3000Tones(await response.json());
    backfillTone3000ResourceImages(tones);
    storeTone3000Row(request.key, tones);
    show(tones);
  } catch (error) {
    if (current() !== entry) return;
    const message = error instanceof Error ? error.message : String(error);
    renderRow(kind, `<p class="t3k-page-muted">Could not load these (${escapeHtml(message)}).</p>`);
  }
}

/** Each row asks Tone3000 only once it scrolls into view. */
function observeRows(entry: PageEntry): void {
  rowObserver?.disconnect();
  rowObserver = null;
  const sections = Array.from(root?.querySelectorAll<HTMLElement>(".t3k-page-row") ?? []);
  if (!sections.length) {
    return;
  }
  if (typeof IntersectionObserver === "undefined") {
    sections.forEach((section) => void loadRow(section.dataset.row as RowKind, entry));
    return;
  }
  const observer = new IntersectionObserver((records) => {
    records.forEach((record) => {
      if (!record.isIntersecting) return;
      observer.unobserve(record.target);
      void loadRow((record.target as HTMLElement).dataset.row as RowKind, entry);
    });
  }, { rootMargin: "120px 0px" });
  sections.forEach((section) => observer.observe(section));
  rowObserver = observer;
}

async function loadModels(entry: PageEntry): Promise<void> {
  try {
    if (!hooks) return;
    const models = await hooks.fetchModels(entry.tone);
    // Each page keeps its own list: one that arrives after the user has moved on lands on its
    // own page, never on the one now shown.
    entry.models = models;
    entry.selected = initialTone3000ModelSelection(models, getImportedTone3000ModelIds(entry.tone));
  } catch (error) {
    entry.models = [];
    entry.modelsError = error instanceof Error ? error.message : String(error);
  }
  if (current() === entry) {
    renderLive();
  }
}

async function importSelected(createBlend: boolean): Promise<void> {
  const entry = current();
  if (!entry || !hooks || entry.importing || !entry.models) {
    return;
  }
  const models = entry.models.filter((model) => entry.selected.has(String(model.id)));
  if (!models.length) {
    showNotification("Nothing to import", "Select at least one model.");
    return;
  }
  entry.importing = true;
  entry.progress = "Preparing…";
  renderLive();
  try {
    await hooks.importModels(entry.tone, models, createBlend, (done, total) => {
      entry.progress = `Importing ${done} of ${total}…`;
      if (current() === entry) {
        const progress = root?.querySelector(".t3k-page-progress");
        if (progress) progress.textContent = entry.progress;
      }
    });
    entry.progress = models.length === 1 ? "Imported 1 model." : `Imported ${models.length} models.`;
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    showNotification("Import failed", message);
    entry.progress = "";
  } finally {
    entry.importing = false;
    if (current() === entry) renderLive();
  }
}

// ── Navigation ──────────────────────────────────────────────────────────────────

/** Opens a tone's page, on top of the one showing if there is one. */
export function openTone3000TonePage(tone: Tone3000Tone): void {
  if (!root || !hooks) {
    return;
  }
  const showing = current();
  if (showing && String(showing.tone.id) === String(tone.id)) {
    return;
  }
  if (showing) {
    showing.scrollTop = root.scrollTop;
  }
  const entry: PageEntry = {
    tone,
    models: null,
    modelsError: null,
    selected: new Set(),
    importing: false,
    progress: "",
    descriptionOpen: false,
    scrollTop: 0,
  };
  stack.push(entry);
  root.hidden = false;
  render();
  root.scrollTop = 0;
  root.querySelector<HTMLElement>(".t3k-back")?.focus({ preventScroll: true });
  if (isTone3000SignedIn()) {
    void ensureTone3000FavoritesLoaded();
  }
  void loadModels(entry);
}

/** Closes every tone page; `notify` tells the browser to show its list again. */
export function closeTone3000TonePage(notify = true): void {
  if (!root || !stack.length) {
    return;
  }
  stack.length = 0;
  rowObserver?.disconnect();
  rowObserver = null;
  root.hidden = true;
  root.innerHTML = "";
  if (notify) {
    hooks?.onClose();
  }
}

function back(): void {
  if (!root) return;
  if (stack.length > 1) {
    stack.pop();
    render();
    root.scrollTop = current()?.scrollTop ?? 0;
    root.querySelector<HTMLElement>(".t3k-back")?.focus({ preventScroll: true });
    return;
  }
  closeTone3000TonePage();
}

/** Redraws library marks, e.g. after an import made somewhere else. */
export function refreshTone3000TonePageStatus(): void {
  if (current()) {
    renderLive();
  }
}

function toneFromPoster(toneId: string | undefined): Tone3000Tone | undefined {
  if (!toneId) return undefined;
  const entry = current();
  const keys = entry ? [rowRequest("creator", entry.tone)?.key, rowRequest("similar", entry.tone)?.key] : [];
  for (const key of keys) {
    const found = key ? getCachedTone3000Row(key)?.find((tone) => String(tone.id) === toneId) : undefined;
    if (found) return found;
  }
  return undefined;
}

function handleClick(event: MouseEvent): void {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-t3k-action]");
  const entry = current();
  if (!target || !entry || !hooks) {
    return;
  }
  switch (target.dataset.t3kAction) {
    case "back":
      back();
      break;
    case "import":
      void importSelected(false);
      break;
    case "blend":
      void importSelected(true);
      break;
    case "favorite":
      void toggleTone3000ToneFavorite(entry.tone);
      break;
    case "select-all":
      entry.selected = new Set((entry.models ?? []).map((model) => String(model.id)));
      renderLive();
      break;
    case "select-none":
      entry.selected = new Set();
      renderLive();
      break;
    case "description": {
      entry.descriptionOpen = !entry.descriptionOpen;
      root?.querySelector(".t3k-page-description")?.classList.toggle("is-clamped", !entry.descriptionOpen);
      target.textContent = entry.descriptionOpen ? "Show less" : "Show more";
      break;
    }
    case "creator":
      if (target.dataset.username) {
        const { username, label } = target.dataset;
        closeTone3000TonePage(false);
        hooks.browseCreator(username, label || username);
      }
      break;
    case "search":
      if (target.dataset.query) {
        const { query, gear } = target.dataset;
        closeTone3000TonePage(false);
        hooks.searchFor(query, gear || undefined);
      }
      break;
    case "tone": {
      const tone = toneFromPoster(target.dataset.toneId);
      if (tone) openTone3000TonePage(tone);
      break;
    }
    case "similar-model": {
      const modelId = target.dataset.modelId ?? "";
      const model = entry.models?.find((m) => String(m.id) === modelId);
      if (model && hooks.findSimilarModel) {
        const tone = entry.tone;
        closeTone3000TonePage(false);
        hooks.findSimilarModel(tone, model);
      }
      break;
    }
    default:
      break;
  }
}

export function initTone3000TonePage(element: HTMLElement, pageHooks: Tone3000TonePageHooks): void {
  if (root) {
    return;
  }
  root = element;
  hooks = pageHooks;
  root.addEventListener("click", handleClick);
  root.addEventListener("pointerdown", (event: PointerEvent) => {
    if (event.button !== 0) {
      return;
    }
    const target = event.target as Element | null;
    if (!target || target.closest("input, button, a")) {
      return;
    }
    const row = target.closest<HTMLElement>(".t3k-model-row[data-model-id]");
    const entry = current();
    if (!row || !entry?.models) {
      return;
    }
    const modelId = row.dataset.modelId ?? "";
    const model = entry.models.find((m) => String(m.id) === modelId);
    if (!model) {
      return;
    }
    dispatchResourceItemDragStart({
      source: row,
      pointerEvent: event,
      payload: {
        kind: "tone3000-model",
        resourceType: inferTone3000ResourceType(entry.tone),
        tone: entry.tone,
        model,
        name: model.name || modelId,
      },
    });
  });
  root.addEventListener("change", (event) => {
    const input = event.target as HTMLInputElement | null;
    const entry = current();
    if (!input?.classList.contains("t3k-model-select") || !entry || !input.dataset.modelId) {
      return;
    }
    if (input.checked) {
      entry.selected.add(input.dataset.modelId);
    } else {
      entry.selected.delete(input.dataset.modelId);
    }
    const actions = root?.querySelector(".t3k-page-actions");
    if (actions) actions.innerHTML = actionsMarkup(entry);
    const count = root?.querySelector(".t3k-page-models-head h3 span");
    if (count) count.textContent = `${entry.selected.size} of ${entry.models?.length ?? 0} selected`;
  });
  root.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && current()) {
      event.preventDefault();
      back();
    }
  });
  root.addEventListener("error", (event) => {
    if (event.target instanceof HTMLImageElement) {
      event.target.classList.add("is-broken");
    }
  }, true);
}
