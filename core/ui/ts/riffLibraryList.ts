import { getPlaySvg, getStopSvg } from "./iconAssets.js";
import { isUseRiffPresetOnPlaybackEnabled, setUseRiffPresetOnPlayback } from "./riffEditorSupport.js";
import { toggleTag } from "./tonesPanel/models/model.js";
import { openTagsPopover } from "./tonesPanel/models/popovers.js";
import { renderChips } from "./tonesPanel/models/view.js";
import type { RiffEntry } from "./types.js";
import { escapeHtml } from "./utils.js";

export type RiffFilterMode = "all" | "favorites" | "unused";

const ICON_STAR_OUTLINE =
  "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><polygon points=\"12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2\"/></svg>";
const ICON_STAR_FILLED =
  "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"currentColor\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><polygon points=\"12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2\"/></svg>";
const ICON_CHECK_CIRCLE =
  "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"12\" cy=\"12\" r=\"9\"/><polyline points=\"9 12 11 14 15 10\"/></svg>";
const ICON_LOOP =
  "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M18.5 12a6.5 6.5 0 1 1-2-4.7\"/><path d=\"M17 3.5v4h-4\"/></svg>";
const ICON_EDIT =
  "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7\"/><path d=\"M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z\"/></svg>";
const ICON_TRASH =
  "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><polyline points=\"3 6 5 6 21 6\"/><path d=\"M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6\"/><path d=\"M10 11v6\"/><path d=\"M14 11v6\"/><path d=\"M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2\"/></svg>";

export function formatRiffDuration(seconds: number): string {
  if (!isFinite(seconds) || seconds <= 0) {
    return "0.0s";
  }
  if (seconds < 60) {
    return `${seconds.toFixed(1)}s`;
  }
  const mins = Math.floor(seconds / 60);
  const secs = Math.floor(seconds % 60);
  return `${mins}:${secs.toString().padStart(2, "0")}`;
}

export function getPreferredTakeId(riff: RiffEntry): string | null {
  if (!riff.takes.length) {
    return null;
  }
  if (riff.preferredTakeId && riff.takes.some((take) => take.id === riff.preferredTakeId)) {
    return riff.preferredTakeId;
  }
  return riff.takes[0].id;
}

export interface RiffTagCount {
  tag: string;
  count: number;
}

function getRiffTagKeys(riff: RiffEntry): Set<string> {
  const keys = new Set<string>();
  for (const raw of [...(riff.categories ?? []), ...(riff.tags ?? [])]) {
    const key = raw.trim().toLowerCase();
    if (key) keys.add(key);
  }
  return keys;
}

/** Counts every category and tag across riffs (at most once per riff, case-insensitive). */
export function collectRiffTagCounts(riffs: readonly RiffEntry[]): RiffTagCount[] {
  const byKey = new Map<string, RiffTagCount>();
  for (const riff of riffs) {
    const seen = new Set<string>();
    for (const raw of [...(riff.categories ?? []), ...(riff.tags ?? [])]) {
      const label = raw.trim();
      const key = label.toLowerCase();
      if (!key || seen.has(key)) continue;
      seen.add(key);
      const existing = byKey.get(key);
      if (existing) existing.count += 1;
      else byKey.set(key, { tag: label, count: 1 });
    }
  }
  return Array.from(byKey.values()).sort((a, b) => a.tag.localeCompare(b.tag, undefined, { sensitivity: "base" }));
}

export function toggleRiffTag(tags: string[], tag: string): string[] {
  return toggleTag(tags, tag);
}

export function matchesRiffFilter(
  riff: RiffEntry,
  filterMode: RiffFilterMode,
  searchQuery: string,
  selectedTags: readonly string[] = [],
): boolean {
  if (filterMode === "favorites" && !riff.favorite) {
    return false;
  }
  if (filterMode === "unused" && riff.used) {
    return false;
  }
  if (selectedTags.length > 0) {
    const riffTags = getRiffTagKeys(riff);
    for (const selected of selectedTags) {
      const key = selected.trim().toLowerCase();
      if (key && !riffTags.has(key)) {
        return false;
      }
    }
  }
  const q = searchQuery.trim().toLowerCase();
  if (!q) {
    return true;
  }
  if (riff.title.toLowerCase().includes(q)) {
    return true;
  }
  if (riff.notes?.toLowerCase().includes(q)) {
    return true;
  }
  if (riff.tags?.some((tag) => tag.toLowerCase().includes(q))) {
    return true;
  }
  if (riff.categories?.some((cat) => cat.toLowerCase().includes(q))) {
    return true;
  }
  const takeId = getPreferredTakeId(riff);
  const take = riff.takes.find((entry) => entry.id === takeId) ?? riff.takes[0];
  return Boolean(take?.presetName?.toLowerCase().includes(q));
}

export function renderRiffCard(
  riff: RiffEntry,
  activePreviewTakeId: string,
  looperOn: boolean,
  activeTagKeys: ReadonlySet<string> = new Set(),
): string {
  const takeId = getPreferredTakeId(riff);
  const take = riff.takes.find((entry) => entry.id === takeId) ?? riff.takes[0];
  const playing = Boolean(take?.id) && take.id === activePreviewTakeId;
  const safeRiffId = escapeHtml(riff.id);
  const safeTakeId = escapeHtml(take?.id ?? "");
  const barsLabel = take ? `${take.bars} ${take.bars === 1 ? "bar" : "bars"}` : "";
  const bpmLabel = take ? `${Math.round(take.tempoBpm)} BPM` : "";
  const meterLabel = take ? `${take.timeSigNum}/${take.timeSigDen}` : "";
  const durLabel = take ? formatRiffDuration(take.durationSec) : "";
  const metrics = take
    ? `<span class="riff-metric">${barsLabel}</span><span class="riff-metric-sep">·</span><span class="riff-metric">${bpmLabel}</span><span class="riff-metric-sep">·</span><span class="riff-metric">${meterLabel}</span><span class="riff-metric-sep">·</span><span class="riff-metric">${durLabel}</span>`
    : "<span class=\"riff-metric\">No takes</span>";

  const badges: string[] = [];
  if (riff.takes.length > 1) {
    badges.push(`<span class="riff-badge">${riff.takes.length} takes</span>`);
  }
  if (riff.used) {
    const usedLabel = riff.usedSongTitle ? `Used · ${escapeHtml(riff.usedSongTitle)}` : "Used";
    badges.push(`<span class="riff-badge riff-badge-used">${usedLabel}</span>`);
  }
  if (take?.presetName) {
    badges.push(`<span class="riff-badge riff-badge-preset">${escapeHtml(take.presetName)}</span>`);
  }

  const renderTagChip = (raw: string, isCategory = false): string => {
    const label = raw.trim();
    const active = activeTagKeys.has(label.toLowerCase());
    const safe = escapeHtml(label);
    const tip = active ? `Remove "${label}" tag filter` : `Filter by "${label}"`;
    return (
      `<button type="button" class="riff-tag-chip${isCategory ? " riff-cat-chip" : ""}${active ? " is-active" : ""}"` +
      ` data-riff-tag="${safe}" title="${escapeHtml(tip)}" aria-pressed="${active ? "true" : "false"}">${safe}</button>`
    );
  };
  const chips = [
    ...(riff.categories ?? []).filter((c) => c.trim()).map((cat) => renderTagChip(cat, true)),
    ...(riff.tags ?? []).filter((t) => t.trim()).map((tag) => renderTagChip(tag)),
  ];
  const noteHtml = riff.notes?.trim()
    ? `<span class="riff-card-note" title="${escapeHtml(riff.notes)}">${escapeHtml(riff.notes)}</span>`
    : "";
  const secondaryRow = chips.length || noteHtml
    ? `<div class="riff-card-tags">${chips.join("")}${noteHtml}</div>`
    : "";

  const favLabel = riff.favorite
    ? "Remove from favourites (also removes from Demo Audio selector)"
    : "Add to favourites (also makes it available in the Demo Audio selector)";
  const usedTip = riff.used ? "Mark as unused" : "Mark as used";
  const playTip = playing ? "Stop preview" : "Preview";
  const playBtn =
    `<button type="button" class="riff-play-btn riff-preview-btn${playing ? " is-playing" : ""}"` +
    ` data-take-id="${safeTakeId}"${take ? "" : " disabled"}` +
    ` title="${playTip}" aria-label="${playTip}">${playing ? getStopSvg() : getPlaySvg()}</button>`;
  const favBtn =
    `<button type="button" class="riff-action-btn riff-favorite-btn${riff.favorite ? " riff-fav-active" : ""}"` +
    ` data-riff-id="${safeRiffId}" data-favorite="${riff.favorite ? "true" : "false"}"` +
    ` title="${favLabel}" aria-label="${favLabel}">${riff.favorite ? ICON_STAR_FILLED : ICON_STAR_OUTLINE}</button>`;
  const usedBtn =
    `<button type="button" class="riff-action-btn riff-used-btn${riff.used ? " riff-used-active" : ""}"` +
    ` data-riff-id="${safeRiffId}" data-used="${riff.used ? "true" : "false"}"` +
    ` title="${usedTip}" aria-label="${usedTip}">${ICON_CHECK_CIRCLE}</button>`;
  const loopBtn = looperOn
    ? `<button type="button" class="riff-action-btn riff-looper-btn" data-take-id="${safeTakeId}"${take ? "" : " disabled"} title="Add to Looper" aria-label="Add to Looper">${ICON_LOOP}</button>`
    : "";
  const editBtn =
    `<button type="button" class="riff-action-btn riff-edit-btn"` +
    ` data-riff-id="${safeRiffId}" data-take-id="${safeTakeId}"` +
    ` title="Edit riff" aria-label="Edit riff">${ICON_EDIT}</button>`;
  const deleteBtn =
    `<button type="button" class="riff-action-btn riff-delete-btn"` +
    ` data-riff-id="${safeRiffId}" title="Delete riff" aria-label="Delete riff">${ICON_TRASH}</button>`;

  return (
    `<div class="riff-card${playing ? " is-playing" : ""}">` +
    playBtn +
    `<div class="riff-card-body">` +
    `<div class="riff-card-top"><span class="riff-card-title">${escapeHtml(riff.title)}</span>${badges.join("")}</div>` +
    `<div class="riff-card-meta" title="${escapeHtml(take?.filePath ?? "")}">${metrics}</div>` +
    secondaryRow +
    `</div>` +
    `<div class="riff-card-actions">${favBtn}${usedBtn}${loopBtn}${editBtn}${deleteBtn}</div>` +
    `</div>`
  );
}

export function renderRiffLibraryListDom(options: {
  riffs: RiffEntry[];
  filterMode: RiffFilterMode;
  searchQuery: string;
  selectedTags?: readonly string[];
  activePreviewTakeId: string;
  looperOn: boolean;
}): void {
  const usePresetToggle = document.getElementById("riff-library-use-preset") as HTMLInputElement | null;
  if (usePresetToggle) {
    usePresetToggle.checked = isUseRiffPresetOnPlaybackEnabled();
  }

  const selectedTags = options.selectedTags ?? [];
  const activeTagKeys = new Set(selectedTags.map((t) => t.trim().toLowerCase()).filter(Boolean));
  const tagsBtn = document.getElementById("riff-library-tags-btn") as HTMLButtonElement | null;
  const tagsCountEl = document.getElementById("riff-library-tags-count");
  if (tagsBtn) {
    tagsBtn.classList.toggle("is-active", selectedTags.length > 0);
  }
  if (tagsCountEl) {
    tagsCountEl.hidden = selectedTags.length === 0;
    tagsCountEl.textContent = selectedTags.length > 0 ? String(selectedTags.length) : "";
  }

  const chipsEl = document.getElementById("riff-library-chips");
  if (chipsEl) {
    const chips = selectedTags.map((tag) => ({ id: `tag:${tag}`, label: `#${tag}` }));
    chipsEl.hidden = chips.length === 0;
    chipsEl.innerHTML = renderChips(chips);
  }

  const list = document.getElementById("riff-library-list");
  const countEl = document.getElementById("riff-library-count");
  if (!list) {
    return;
  }

  const allRiffs = options.riffs;
  const filtered = allRiffs.filter((riff) => matchesRiffFilter(riff, options.filterMode, options.searchQuery, selectedTags));
  const isFiltered = options.filterMode !== "all" || options.searchQuery.trim().length > 0 || selectedTags.length > 0;

  if (countEl) {
    if (allRiffs.length === 0) {
      countEl.textContent = "";
    } else if (isFiltered) {
      countEl.textContent = `${filtered.length} of ${allRiffs.length}`;
    } else {
      countEl.textContent = `${allRiffs.length} ${allRiffs.length === 1 ? "riff" : "riffs"}`;
    }
  }

  if (!allRiffs.length) {
    list.innerHTML =
      "<div class=\"riff-empty-state\">" +
      "<div class=\"riff-empty-title\">No riffs yet</div>" +
      "<div class=\"riff-empty-hint\">Click New Riff to record, or import / drop a WAV, AIFF, or MP3 file.</div>" +
      "</div>";
    return;
  }

  if (!filtered.length) {
    list.innerHTML =
      "<div class=\"riff-empty-state\">" +
      "<div class=\"riff-empty-title\">No matching riffs</div>" +
      "<div class=\"riff-empty-hint\">Try clearing your search, tags, or switching the filter.</div>" +
      "</div>";
    return;
  }

  list.innerHTML = filtered
    .map((riff) => renderRiffCard(riff, options.activePreviewTakeId, options.looperOn, activeTagKeys))
    .join("");
}

export function bindRiffLibraryToolbar(callbacks: {
  onRefresh: () => void;
  onImportFile: (file: File) => void;
  onSearch: (query: string) => void;
  onFilter: (mode: RiffFilterMode) => void;
  onToggleTag: (tag: string) => void;
  onClearTags: () => void;
  getRiffs: () => RiffEntry[];
  getSelectedTags: () => string[];
}): void {
  const headerRefreshBtn = document.getElementById("riff-library-refresh-btn") as HTMLButtonElement | null;
  if (headerRefreshBtn && headerRefreshBtn.dataset.bound !== "true") {
    headerRefreshBtn.dataset.bound = "true";
    headerRefreshBtn.addEventListener("click", callbacks.onRefresh);
  }

  const importFileBtn = document.getElementById("riff-import-file-btn") as HTMLButtonElement | null;
  const importFileInput = document.getElementById("riff-import-file-input") as HTMLInputElement | null;
  if (importFileBtn && importFileBtn.dataset.bound !== "true") {
    importFileBtn.dataset.bound = "true";
    importFileBtn.addEventListener("click", () => importFileInput?.click());
  }
  if (importFileInput && importFileInput.dataset.bound !== "true") {
    importFileInput.dataset.bound = "true";
    importFileInput.addEventListener("change", () => {
      const file = importFileInput.files?.[0];
      importFileInput.value = "";
      if (file) {
        callbacks.onImportFile(file);
      }
    });
  }

  const searchInput = document.getElementById("riff-library-search") as HTMLInputElement | null;
  if (searchInput && searchInput.dataset.bound !== "true") {
    searchInput.dataset.bound = "true";
    searchInput.addEventListener("input", () => callbacks.onSearch(searchInput.value));
  }

  const filterGroup = document.getElementById("riff-filter-group");
  if (filterGroup && filterGroup.dataset.bound !== "true") {
    filterGroup.dataset.bound = "true";
    filterGroup.addEventListener("click", (event) => {
      const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>(".riff-filter-pill");
      const mode = btn?.dataset.riffFilter;
      if (mode === "all" || mode === "favorites" || mode === "unused") {
        const pills = Array.from(filterGroup.querySelectorAll<HTMLButtonElement>(".riff-filter-pill"));
        pills.forEach((pill) => {
          const active = pill.dataset.riffFilter === mode;
          pill.classList.toggle("active", active);
          pill.setAttribute("aria-pressed", active ? "true" : "false");
        });
        callbacks.onFilter(mode);
      }
    });
  }

  const usePresetToggle = document.getElementById("riff-library-use-preset") as HTMLInputElement | null;
  if (usePresetToggle && usePresetToggle.dataset.bound !== "true") {
    usePresetToggle.dataset.bound = "true";
    usePresetToggle.checked = isUseRiffPresetOnPlaybackEnabled();
    usePresetToggle.addEventListener("change", () => {
      setUseRiffPresetOnPlayback(usePresetToggle.checked);
    });
  }

  const tagsBtn = document.getElementById("riff-library-tags-btn") as HTMLButtonElement | null;
  if (tagsBtn && tagsBtn.dataset.bound !== "true") {
    tagsBtn.dataset.bound = "true";
    tagsBtn.addEventListener("click", () => {
      openTagsPopover(tagsBtn, {
        tags: () => {
          const selected = callbacks.getSelectedTags();
          const active = new Set(selected.map((t) => t.toLowerCase()));
          const known = collectRiffTagCounts(callbacks.getRiffs()).map((entry) => ({
            ...entry,
            active: active.has(entry.tag.toLowerCase()),
          }));
          const listed = new Set(known.map((entry) => entry.tag.toLowerCase()));
          const stray = selected
            .filter((tag) => !listed.has(tag.toLowerCase()))
            .map((tag) => ({ tag, count: 0, active: true }));
          return [...stray, ...known];
        },
        toggle: (tag) => callbacks.onToggleTag(tag),
      });
    });
  }

  const chipsEl = document.getElementById("riff-library-chips");
  if (chipsEl && chipsEl.dataset.bound !== "true") {
    chipsEl.dataset.bound = "true";
    chipsEl.addEventListener("click", (event) => {
      const chip = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-chip]")?.dataset.chip;
      if (!chip) return;
      if (chip === "all") callbacks.onClearTags();
      else if (chip.startsWith("tag:")) callbacks.onToggleTag(chip.slice(4));
    });
  }
}
