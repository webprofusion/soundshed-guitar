import { getPlaySvg, getStopSvg } from "./iconAssets.js";
import { isUseRiffPresetOnPlaybackEnabled, setUseRiffPresetOnPlayback } from "./riffEditorSupport.js";
import { toggleTag } from "./tonesPanel/models/model.js";
import { openTagsPopover } from "./tonesPanel/models/popovers.js";
import { renderChips } from "./tonesPanel/models/view.js";
import type { RiffEntry } from "./types.js";
import { escapeHtml } from "./utils.js";
import { uiIcon } from "./uiIcon.js";
import { tr, trHtml } from "./i18n.js";

export type RiffFilterMode = "all" | "favorites" | "unused";

const ICON_STAR_OUTLINE =
  uiIcon("ui-star", { size: 14 });
const ICON_STAR_FILLED =
  uiIcon("ui-star-filled", { size: 14, strokeWidth: 2 });
const ICON_CHECK_CIRCLE =
  uiIcon("ui-check-circle", { size: 14 });
const ICON_LOOP =
  uiIcon("ui-loop", { size: 14 });
const ICON_EDIT =
  uiIcon("ui-edit", { size: 14 });
const ICON_TRASH =
  uiIcon("ui-trash", { size: 14 });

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
  const bpmLabel = take ? tr("common.bpm", { tempo: Math.round(take.tempoBpm) }) : "";
  const meterLabel = take ? `${take.timeSigNum}/${take.timeSigDen}` : "";
  const durLabel = take ? formatRiffDuration(take.durationSec) : "";
  const metrics = take
    ? `<span class="riff-metric">${barsLabel}</span><span class="riff-metric-sep">·</span><span class="riff-metric">${bpmLabel}</span><span class="riff-metric-sep">·</span><span class="riff-metric">${meterLabel}</span><span class="riff-metric-sep">·</span><span class="riff-metric">${durLabel}</span>`
    : "<span class=\"riff-metric\">" + trHtml("riffs.noTakes") + "</span>";

  const badges: string[] = [];
  if (riff.takes.length > 1) {
    badges.push(`<span class="riff-badge">${trHtml("riffs.takes", { count: riff.takes.length })}</span>`);
  }
  if (riff.used) {
    const usedLabel = riff.usedSongTitle ? tr("riffs.used", { usedSongTitle: escapeHtml(riff.usedSongTitle) }) : tr("common.used");
    badges.push(`<span class="riff-badge riff-badge-used">${usedLabel}</span>`);
  }
  if (take?.presetName) {
    badges.push(`<span class="riff-badge riff-badge-preset">${escapeHtml(take.presetName)}</span>`);
  }

  const renderTagChip = (raw: string, isCategory = false): string => {
    const label = raw.trim();
    const active = activeTagKeys.has(label.toLowerCase());
    const safe = escapeHtml(label);
    const tip = active ? tr("riffs.removeTagFilter", { label }) : tr("common.filterBy", { tag: label });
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
    ? trHtml("riffs.removeFromFavouritesAlsoRemoves")
    : trHtml("riffs.addToFavouritesAlsoMakes");
  const usedTip = riff.used ? trHtml("riffs.markAsUnused") : trHtml("common.markAsUsed");
  const playTip = playing ? trHtml("common.stopPreview") : trHtml("common.preview");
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
    ? `<button type="button" class="riff-action-btn riff-looper-btn" data-take-id="${safeTakeId}"${take ? "" : " disabled"} title="${trHtml("riffs.addToLooper")}" aria-label="${trHtml("riffs.addToLooper")}">${ICON_LOOP}</button>`
    : "";
  const editBtn =
    `<button type="button" class="riff-action-btn riff-edit-btn"` +
    ` data-riff-id="${safeRiffId}" data-take-id="${safeTakeId}"` +
    ` title="${trHtml("riffs.editRiff")}" aria-label="${trHtml("riffs.editRiff")}">${ICON_EDIT}</button>`;
  const deleteBtn =
    `<button type="button" class="riff-action-btn riff-delete-btn"` +
    ` data-riff-id="${safeRiffId}" title="${trHtml("common.deleteRiff")}" aria-label="${trHtml("common.deleteRiff")}">${ICON_TRASH}</button>`;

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
      countEl.textContent = tr("common.of", { count: filtered.length, total: allRiffs.length });
    } else {
      countEl.textContent = `${allRiffs.length} ${allRiffs.length === 1 ? "riff" : "riffs"}`;
    }
  }

  if (!allRiffs.length) {
    list.innerHTML =
      "<div class=\"riff-empty-state\">" +
      "<div class=\"riff-empty-title\">" + trHtml("riffs.noRiffsYet") + "</div>" +
      "<div class=\"riff-empty-hint\">" + trHtml("riffs.clickNewRiffToRecord") + "</div>" +
      "</div>";
    return;
  }

  if (!filtered.length) {
    list.innerHTML =
      "<div class=\"riff-empty-state\">" +
      "<div class=\"riff-empty-title\">" + trHtml("riffs.noMatchingRiffs") + "</div>" +
      "<div class=\"riff-empty-hint\">" + trHtml("riffs.tryClearingYourSearchTags") + "</div>" +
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
