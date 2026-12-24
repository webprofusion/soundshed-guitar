import { SHARED_STANDARD_PRESET_TAGS } from "./generated/uiShared.js";
import { escapeHtml } from "./utils.js";
/**
 * Canonical tag vocabulary offered wherever the user can tag a preset or a
 * Multi-Rig mix: the Save Preset modal, the Save Multi-Rig modal, the Tone
 * Sharing publish modal, and the preset library's tag filter bar. Generated
 * from `core/ui/data/ui-shared.json` so WebView, Nano Q, and Rust Rune share
 * one single source of truth.
 */
export const STANDARD_TAGS: readonly string[] = SHARED_STANDARD_PRESET_TAGS;

/**
 * Fills a tag-picker container with one button per tag, using the given
 * chip class. Safe to call on an already-populated container — existing
 * children are replaced. Tags are escaped: a preset's own tags come from
 * whoever shared it.
 */
export function renderTagChips(container: HTMLElement, tags: readonly string[], chipClass: string): void {
  container.innerHTML = tags
    .map((tag) => `<button type="button" class="${escapeHtml(chipClass)}" data-tag="${escapeHtml(tag)}">${escapeHtml(tag)}</button>`)
    .join("");
}

/** Fills a picker with the standard tags and makes its chips toggle, the ones added later too. */
export function initializeTagPicker(picker: HTMLElement, chipClass: string): void {
  renderTagChips(picker, STANDARD_TAGS, chipClass);
  picker.addEventListener("click", (event) => {
    (event.target as HTMLElement | null)?.closest(`.${chipClass}`)?.classList.toggle("active");
  });
}

/** The tags ticked in a picker. */
export function getTagPickerValue(picker: HTMLElement | null, chipClass: string): string[] {
  return Array.from(picker?.querySelectorAll<HTMLButtonElement>(`.${chipClass}.active`) ?? [])
    .map((chip) => chip.dataset.tag ?? "")
    .filter(Boolean);
}

/**
 * Ticks an item's tags in a picker. Tags the standard list lacks get chips of their own, so that
 * saving keeps them; those of the item shown before go.
 */
export function setTagPickerValue(picker: HTMLElement | null, tags: readonly string[], chipClass: string): void {
  if (!picker) return;
  const own = new Set(tags.filter((tag) => tag && !STANDARD_TAGS.includes(tag)));
  renderTagChips(picker, [...STANDARD_TAGS, ...own], chipClass);
  picker.querySelectorAll<HTMLButtonElement>(`.${chipClass}`).forEach((chip) => {
    chip.classList.toggle("active", tags.includes(chip.dataset.tag ?? ""));
  });
}
