/**
 * Dedicated "Manage Tags" modal shared between:
 *   - Tones → Resource Library
 *   - Tones → Local Folders
 *   - Effect Resource Picker (Library & Folder tabs)
 *
 * Supports searching tags, viewing usage counts, toggling tag filters, renaming or
 * merging tags into existing ones, detecting near-duplicate spellings (e.g. "high-gain"
 * vs "High Gain"), and deleting any tag (even while in use) with confirmation.
 */

import { isDialogOpen, showConfirm, showPrompt } from "../dialogs.js";
import { showNotification } from "../notifications.js";
import { escapeHtml } from "../utils.js";
import { normalizeTagKey, type TagCountEntry } from "./tagBar.js";
import { tr, trHtml } from "../i18n.js";

export interface TagManagerAdapter {
  title: string;
  subtitle?: string;
  getTagCounts: () => TagCountEntry[];
  getActiveTags: () => Set<string>;
  isBuiltInTag?: (tag: string) => boolean;
  onToggleFilter: (tag: string) => void;
  onClearFilters: () => void;
  onRenameTag: (oldTag: string, newTag: string) => void | Promise<void>;
  onDeleteTag: (tag: string) => void | Promise<void>;
}

let modalEl: HTMLElement | null = null;
let currentAdapter: TagManagerAdapter | null = null;
let searchQuery = "";
let sortMode: "count" | "alpha" = "alpha";
let localIndexListenerBound = false;

/** Collapses punctuation and whitespace so near-duplicates like "high-gain" and "High Gain" group together. */
function looseSlug(tag: string): string {
  return tag.toLowerCase().replace(/[^a-z0-9]+/g, "");
}

function findSimilarTagGroups(entries: TagCountEntry[], isBuiltIn?: (tag: string) => boolean): TagCountEntry[][] {
  const bySlug = new Map<string, TagCountEntry[]>();
  for (const entry of entries) {
    const slug = looseSlug(entry.tag);
    if (slug.length < 2) continue;
    const list = bySlug.get(slug) ?? [];
    list.push(entry);
    bySlug.set(slug, list);
  }
  const groups: TagCountEntry[][] = [];
  for (const list of bySlug.values()) {
    if (list.length < 2) continue;
    const editableCount = list.filter((e) => !isBuiltIn?.(e.tag)).length;
    if (editableCount > 0) {
      groups.push(list.sort((a, b) => b.count - a.count));
    }
  }
  return groups;
}

function ensureModal(): HTMLElement {
  if (modalEl && document.body.contains(modalEl)) {
    return modalEl;
  }
  modalEl = document.createElement("div");
  modalEl.id = "resource-tag-manager-modal";
  modalEl.className = "modal tag-manager-modal";
  modalEl.hidden = true;
  modalEl.innerHTML = `
    <div class="modal-content tag-manager-modal-content" role="dialog" aria-modal="true" aria-labelledby="tag-manager-title">
      <div class="modal-header">
        <div>
          <h3 id="tag-manager-title">${trHtml("common.manageTags2")}</h3>
          <p class="tag-manager-subtitle" id="tag-manager-subtitle"></p>
        </div>
        <button class="modal-close" id="tag-manager-close" type="button" aria-label="${trHtml("common.close")}">×</button>
      </div>
      <div class="modal-body tag-manager-body">
        <div class="tag-manager-toolbar">
          <input type="text" id="tag-manager-search" placeholder="${trHtml("library.searchTags")}" autocomplete="off" />
          <select id="tag-manager-sort" aria-label="${trHtml("library.sortTags")}">
            <option value="alpha">${trHtml("common.nameAZ")}</option>
            <option value="count">${trHtml("library.mostUsed")}</option>
          </select>
          <button class="btn btn-secondary" id="tag-manager-clear-filters" type="button">${trHtml("library.clearFilters")}</button>
        </div>
        <div class="tag-manager-similar" id="tag-manager-similar" hidden></div>
        <div class="tag-manager-list scrollbar-thin" id="tag-manager-list"></div>
      </div>
      <div class="modal-footer tag-manager-footer">
        <span class="tag-manager-stats" id="tag-manager-stats"></span>
        <button class="btn btn-primary" id="tag-manager-done" type="button">${trHtml("common.done")}</button>
      </div>
    </div>
  `;
  document.body.appendChild(modalEl);

  modalEl.addEventListener("mousedown", (event) => {
    if (event.target === modalEl) closeTagManagerModal();
  });
  modalEl.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !isDialogOpen()) {
      event.stopPropagation();
      closeTagManagerModal();
    }
  });
  modalEl.querySelector("#tag-manager-close")?.addEventListener("click", closeTagManagerModal);
  modalEl.querySelector("#tag-manager-done")?.addEventListener("click", closeTagManagerModal);

  const searchInput = modalEl.querySelector<HTMLInputElement>("#tag-manager-search");
  searchInput?.addEventListener("input", () => {
    searchQuery = searchInput.value;
    renderTagManager();
  });

  const sortSelect = modalEl.querySelector<HTMLSelectElement>("#tag-manager-sort");
  sortSelect?.addEventListener("change", () => {
    sortMode = sortSelect.value === "alpha" ? "alpha" : "count";
    renderTagManager();
  });

  modalEl.querySelector("#tag-manager-clear-filters")?.addEventListener("click", () => {
    currentAdapter?.onClearFilters();
    renderTagManager();
  });

  modalEl.querySelector("#tag-manager-similar")?.addEventListener("click", (event) => {
    const mergeBtn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-merge-target]");
    if (!mergeBtn || !currentAdapter) return;
    const targetTag = mergeBtn.dataset.mergeTarget ?? "";
    const sources = (mergeBtn.dataset.mergeSources ?? "").split("\u001f").filter(Boolean);
    if (!targetTag || !sources.length) return;
    void (async () => {
      const ok = await showConfirm(
        tr("library.mergeInto", { sources: sources.map((s) => `"${s}"`).join(", "), targetTag }),
        tr("library.mergeSimilarTags"),
        { ok: tr("common.merge") },
      );
      if (!ok || !currentAdapter) return;
      for (const src of sources) {
        await currentAdapter.onRenameTag(src, targetTag);
      }
      showNotification(tr("library.tagsMerged"), tr("library.mergedTagsInto", { count: sources.length, targetTag }));
      renderTagManager();
    })();
  });

  modalEl.querySelector("#tag-manager-list")?.addEventListener("click", (event) => {
    const target = event.target as HTMLElement | null;
    if (!target || !currentAdapter) return;

    const filterBtn = target.closest<HTMLButtonElement>("[data-action='filter']");
    if (filterBtn) {
      const tag = filterBtn.dataset.tag ?? "";
      if (tag) {
        currentAdapter.onToggleFilter(tag);
        renderTagManager();
      }
      return;
    }

    const renameBtn = target.closest<HTMLButtonElement>("[data-action='rename']");
    if (renameBtn && !renameBtn.disabled) {
      const oldTag = renameBtn.dataset.tag ?? "";
      if (!oldTag) return;
      void (async () => {
        const entered = await showPrompt(
          tr("library.renameEnteringAnExistingTag", { oldTag }),
          oldTag,
          { title: tr("library.renameOrMergeTag"), okLabel: tr("common.rename"), required: true },
        );
        if (entered === null || !currentAdapter) return;
        const next = entered.trim();
        if (!next || next === oldTag) return;
        await currentAdapter.onRenameTag(oldTag, next);
        renderTagManager();
      })();
      return;
    }

    const deleteBtn = target.closest<HTMLButtonElement>("[data-action='delete']");
    if (deleteBtn && !deleteBtn.disabled) {
      const tag = deleteBtn.dataset.tag ?? "";
      const count = Number(deleteBtn.dataset.count ?? "0");
      if (!tag) return;
      void (async () => {
        const ok = await showConfirm(
          tr("library.removeTagFromResources", { tag, count }),
          tr("library.deleteTag"),
          { ok: tr("common.delete"), danger: true },
        );
        if (!ok || !currentAdapter) return;
        await currentAdapter.onDeleteTag(tag);
        renderTagManager();
      })();
    }
  });

  if (!localIndexListenerBound) {
    localIndexListenerBound = true;
    document.addEventListener("resource-browser:local-index-status", () => {
      refreshTagManagerModal();
    });
  }

  return modalEl;
}

function renderTagManager(): void {
  if (!modalEl || !currentAdapter) return;

  const titleEl = modalEl.querySelector("#tag-manager-title");
  const subtitleEl = modalEl.querySelector("#tag-manager-subtitle");
  const similarEl = modalEl.querySelector<HTMLElement>("#tag-manager-similar");
  const listEl = modalEl.querySelector<HTMLElement>("#tag-manager-list");
  const statsEl = modalEl.querySelector<HTMLElement>("#tag-manager-stats");
  const clearBtn = modalEl.querySelector<HTMLButtonElement>("#tag-manager-clear-filters");
  if (!listEl) return;

  if (titleEl) titleEl.textContent = currentAdapter.title;
  if (subtitleEl) subtitleEl.textContent = currentAdapter.subtitle ?? "";

  const allEntries = currentAdapter.getTagCounts();
  const activeTags = currentAdapter.getActiveTags();
  const activeNorms = new Set(Array.from(activeTags).map(normalizeTagKey));
  if (clearBtn) {
    clearBtn.hidden = !allEntries.length;
    clearBtn.disabled = activeNorms.size === 0;
  }

  if (similarEl) {
    const isBuiltIn = currentAdapter.isBuiltInTag;
    const similarGroups = findSimilarTagGroups(allEntries, isBuiltIn ? (t) => isBuiltIn(t) : undefined);
    if (similarGroups.length > 0) {
      similarEl.hidden = false;
      similarEl.innerHTML = [
        `<div class="tag-manager-similar-title">${trHtml("library.similarTagsDetected", { count: similarGroups.length })}</div>`,
        ...similarGroups.slice(0, 4).map((group) => {
          const canonical = group[0];
          const others = group.slice(1).filter((e) => !currentAdapter?.isBuiltInTag?.(e.tag));
          if (!others.length) return "";
          const labels = group.map((g) => `"${escapeHtml(g.tag)}" (${g.count})`).join(" · ");
          const sourcesAttr = escapeHtml(others.map((o) => o.tag).join("\u001f"));
          return `<div class="tag-manager-similar-row"><span>${labels}</span><button type="button" class="btn btn-secondary" data-merge-target="${escapeHtml(canonical.tag)}" data-merge-sources="${sourcesAttr}">${trHtml("library.mergeInto2", { tag: escapeHtml(canonical.tag) })}</button></div>`;
        }),
      ].join("");
    } else {
      similarEl.hidden = true;
      similarEl.innerHTML = "";
    }
  }

  const q = normalizeTagKey(searchQuery);
  const filtered = allEntries
    .filter((entry) => !q || normalizeTagKey(entry.tag).includes(q))
    .sort((a, b) => {
      if (sortMode === "alpha") {
        return a.tag.localeCompare(b.tag, undefined, { sensitivity: "base" });
      }
      if (b.count !== a.count) return b.count - a.count;
      return a.tag.localeCompare(b.tag, undefined, { sensitivity: "base" });
    });

  if (statsEl) {
    statsEl.textContent = `${tr("library.tagsShown", { shown: filtered.length, count: allEntries.length })} · ${tr("library.activeFilters", { count: activeNorms.size })}`;
  }

  if (!filtered.length) {
    listEl.innerHTML = `<div class="results-empty">${allEntries.length ? trHtml("library.noTagsMatch", { searchQuery: escapeHtml(searchQuery) }) : trHtml("library.noTagsYetAddOne")}</div>`;
    return;
  }

  listEl.innerHTML = filtered
    .map((entry) => {
      const active = activeNorms.has(normalizeTagKey(entry.tag));
      const builtIn = Boolean(currentAdapter?.isBuiltInTag?.(entry.tag));
      const safeTag = escapeHtml(entry.tag);
      return `
        <div class="tag-manager-row${active ? " is-active" : ""}">
          <button type="button" class="tag-manager-filter-btn" data-action="filter" data-tag="${safeTag}" title="${active ? trHtml("library.removeTagFilter") : trHtml("library.filterByThisTag")}">
            <span class="tag-manager-check" aria-hidden="true">${active ? "✓" : ""}</span>
            <span class="tag-manager-name">${safeTag}</span>
            <span class="tag-manager-count">${entry.count}</span>
            ${builtIn ? `<span class="resource-browser-badge">${trHtml("library.builtIn")}</span>` : ""}
          </button>
          <div class="tag-manager-row-actions">
            <button type="button" class="btn btn-secondary" data-action="rename" data-tag="${safeTag}" ${builtIn ? `disabled title="${trHtml("library.builtInTagsCannotBeRenamed")}"` : `title="${trHtml("library.renameOrMergeInto")}"`}>${trHtml("library.renameMerge")}</button>
            <button type="button" class="btn btn-secondary danger" data-action="delete" data-tag="${safeTag}" data-count="${entry.count}" ${builtIn ? `disabled title="${trHtml("library.builtInTagsCannotBeDeleted")}"` : `title="${trHtml("library.removeThisTagFromAll")}"`}>${trHtml("common.delete")}</button>
          </div>
        </div>
      `;
    })
    .join("");
}

export function openTagManagerModal(adapter: TagManagerAdapter): void {
  const el = ensureModal();
  currentAdapter = adapter;
  searchQuery = "";
  const searchInput = el.querySelector<HTMLInputElement>("#tag-manager-search");
  if (searchInput) searchInput.value = "";
  const sortSelect = el.querySelector<HTMLSelectElement>("#tag-manager-sort");
  if (sortSelect) sortSelect.value = sortMode;
  renderTagManager();
  el.hidden = false;
  el.style.display = "flex";
  searchInput?.focus();
}

export function refreshTagManagerModal(): void {
  if (modalEl && !modalEl.hidden && currentAdapter) {
    renderTagManager();
  }
}

export function closeTagManagerModal(): void {
  if (!modalEl) return;
  modalEl.hidden = true;
  modalEl.style.display = "none";
  currentAdapter = null;
}
