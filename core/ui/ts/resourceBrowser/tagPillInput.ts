/**
 * Interactive pill-based tag editor with autocomplete suggestions from existing
 * library/index tags. Used in the shared Edit Resource popover and Bulk Add/Remove
 * Tag dialogs so tagging feels fast and consistent across Resource Library,
 * Local Folders, and the Effect Resource Picker.
 */

import { escapeHtml } from "../utils.js";
import { normalizeTagKey } from "./tagBar.js";
import { tr, trHtml } from "../i18n.js";

export interface TagPillController {
  getTags(): string[];
  setTags(tags: string[]): void;
  setSuggestions(suggestions: string[]): void;
  focus(): void;
  destroy(): void;
}

export interface TagPillInputOptions {
  container: HTMLElement;
  initialTags?: string[];
  suggestions?: string[];
  placeholder?: string;
  /** When true, only tags present in `suggestions` can be added (e.g. Bulk Remove Tag). */
  restrictToSuggestions?: boolean;
  onChange?: (tags: string[]) => void;
}

export function createTagPillInput(options: TagPillInputOptions): TagPillController {
  const { container, placeholder = tr("common.addTag"), restrictToSuggestions = false, onChange } = options;
  let tags: string[] = [];
  let suggestions: string[] = options.suggestions ?? [];
  let highlightedIdx = -1;

  container.classList.add("tag-pill-editor");
  container.innerHTML = `
    <div class="tag-pill-box">
      <div class="tag-pill-list"></div>
      <input type="text" class="tag-pill-input" placeholder="${escapeHtml(placeholder)}" autocomplete="off" />
    </div>
    <div class="tag-pill-suggestions" hidden></div>
  `;

  const boxEl = container.querySelector<HTMLElement>(".tag-pill-box")!;
  const listEl = container.querySelector<HTMLElement>(".tag-pill-list")!;
  const inputEl = container.querySelector<HTMLInputElement>(".tag-pill-input")!;
  const suggestEl = container.querySelector<HTMLElement>(".tag-pill-suggestions")!;

  const dedupe = (rawList: string[]): string[] => {
    const out: string[] = [];
    const seen = new Set<string>();
    for (const raw of rawList) {
      const trimmed = raw.trim();
      const norm = normalizeTagKey(trimmed);
      if (norm && !seen.has(norm)) {
        seen.add(norm);
        out.push(trimmed);
      }
    }
    return out;
  };

  const renderPills = (): void => {
    listEl.innerHTML = tags
      .map(
        (tag) =>
          `<span class="tag-pill-item" title="${escapeHtml(tag)}">${escapeHtml(tag)}<button type="button" class="tag-pill-remove" data-remove-tag="${escapeHtml(tag)}" aria-label="${trHtml("common.remove2", { label: escapeHtml(tag) })}">×</button></span>`,
      )
      .join("");
  };

  const getFilteredSuggestions = (): string[] => {
    const q = normalizeTagKey(inputEl.value);
    const activeNorms = new Set(tags.map(normalizeTagKey));
    const matches = suggestions
      .filter((s) => {
        const norm = normalizeTagKey(s);
        if (!norm || activeNorms.has(norm)) return false;
        return !q || norm.includes(q);
      })
      .sort((a, b) => a.localeCompare(b, undefined, { sensitivity: "base" }));
    return matches.slice(0, 10);
  };

  const renderSuggestions = (): void => {
    const matches = getFilteredSuggestions();
    if (!matches.length || document.activeElement !== inputEl) {
      suggestEl.hidden = true;
      suggestEl.innerHTML = "";
      highlightedIdx = -1;
      return;
    }
    if (highlightedIdx >= matches.length) {
      highlightedIdx = matches.length - 1;
    }
    suggestEl.hidden = false;
    suggestEl.innerHTML = matches
      .map(
        (s, idx) =>
          `<button type="button" class="tag-pill-suggestion${idx === highlightedIdx ? " is-active" : ""}" data-suggest-tag="${escapeHtml(s)}">${escapeHtml(s)}</button>`,
      )
      .join("");
  };

  const addTag = (raw: string): boolean => {
    const parts = raw
      .split(/[,;/|]/g)
      .map((p) => p.trim())
      .filter(Boolean);
    if (!parts.length) return false;
    let changed = false;
    const activeNorms = new Set(tags.map(normalizeTagKey));
    const suggestionMap = new Map<string, string>();
    for (const s of suggestions) {
      const norm = normalizeTagKey(s);
      if (norm && !suggestionMap.has(norm)) {
        suggestionMap.set(norm, s);
      }
    }
    for (const part of parts) {
      const norm = normalizeTagKey(part);
      if (!norm || activeNorms.has(norm)) continue;
      if (restrictToSuggestions && !suggestionMap.has(norm)) continue;
      // Prefer canonical existing casing when available.
      tags.push(suggestionMap.get(norm) ?? part);
      activeNorms.add(norm);
      changed = true;
    }
    if (changed) {
      renderPills();
      onChange?.([...tags]);
    }
    return changed;
  };

  const removeTag = (target: string): void => {
    const norm = normalizeTagKey(target);
    const next = tags.filter((t) => normalizeTagKey(t) !== norm);
    if (next.length !== tags.length) {
      tags = next;
      renderPills();
      renderSuggestions();
      onChange?.([...tags]);
    }
  };

  const onBoxClick = (event: Event): void => {
    const target = event.target as HTMLElement | null;
    const rm = target?.closest<HTMLButtonElement>("[data-remove-tag]");
    if (rm) {
      removeTag(rm.dataset.removeTag ?? "");
      inputEl.focus();
      return;
    }
    inputEl.focus();
  };

  const onSuggestMouseDown = (event: MouseEvent): void => {
    const btn = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>("[data-suggest-tag]");
    if (!btn) return;
    event.preventDefault();
    addTag(btn.dataset.suggestTag ?? "");
    inputEl.value = "";
    highlightedIdx = -1;
    renderSuggestions();
    inputEl.focus();
  };

  const onKeyDown = (event: KeyboardEvent): void => {
    const matches = getFilteredSuggestions();
    if (event.key === "ArrowDown" && matches.length > 0) {
      event.preventDefault();
      highlightedIdx = (highlightedIdx + 1) % matches.length;
      renderSuggestions();
      return;
    }
    if (event.key === "ArrowUp" && matches.length > 0) {
      event.preventDefault();
      highlightedIdx = (highlightedIdx - 1 + matches.length) % matches.length;
      renderSuggestions();
      return;
    }
    if (event.key === "Enter" || event.key === ",") {
      if (inputEl.value.trim() || (highlightedIdx >= 0 && matches[highlightedIdx])) {
        event.preventDefault();
        event.stopPropagation();
        const chosen = highlightedIdx >= 0 && matches[highlightedIdx] ? matches[highlightedIdx] : inputEl.value;
        addTag(chosen);
        inputEl.value = "";
        highlightedIdx = -1;
        renderSuggestions();
      }
      return;
    }
    if (event.key === "Backspace" && !inputEl.value && tags.length > 0) {
      tags.pop();
      renderPills();
      renderSuggestions();
      onChange?.([...tags]);
    }
  };

  const onInput = (): void => {
    if (inputEl.value.includes(",")) {
      addTag(inputEl.value);
      inputEl.value = "";
    }
    highlightedIdx = -1;
    renderSuggestions();
  };

  const onFocus = (): void => {
    renderSuggestions();
  };

  const onBlur = (): void => {
    if (inputEl.value.trim()) {
      addTag(inputEl.value);
      inputEl.value = "";
    }
    window.setTimeout(() => {
      suggestEl.hidden = true;
    }, 120);
  };

  boxEl.addEventListener("click", onBoxClick);
  suggestEl.addEventListener("mousedown", onSuggestMouseDown);
  inputEl.addEventListener("keydown", onKeyDown);
  inputEl.addEventListener("input", onInput);
  inputEl.addEventListener("focus", onFocus);
  inputEl.addEventListener("blur", onBlur);

  tags = dedupe(options.initialTags ?? []);
  renderPills();

  return {
    getTags(): string[] {
      if (inputEl.value.trim()) {
        addTag(inputEl.value);
        inputEl.value = "";
      }
      return [...tags];
    },
    setTags(next: string[]): void {
      tags = dedupe(next);
      inputEl.value = "";
      renderPills();
      renderSuggestions();
    },
    setSuggestions(next: string[]): void {
      suggestions = next;
      renderSuggestions();
    },
    focus(): void {
      inputEl.focus();
    },
    destroy(): void {
      boxEl.removeEventListener("click", onBoxClick);
      suggestEl.removeEventListener("mousedown", onSuggestMouseDown);
      inputEl.removeEventListener("keydown", onKeyDown);
      inputEl.removeEventListener("input", onInput);
      inputEl.removeEventListener("focus", onFocus);
      inputEl.removeEventListener("blur", onBlur);
      container.innerHTML = "";
    },
  };
}
