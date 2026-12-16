/**
 * The bulk dialogs of the Models & IRs page: "Tags…" for a selection (what it carries, as pills
 * to take off, and a box with suggestions to add) and "Set category…" (with the strict IR
 * choices).
 */

import { classNames, htmlAttrs, htmlText } from "../htmlBuild.js";
import { escapeHtml } from "../utils.js";
import { createTagPillInput, type TagPillController } from "./tagPillInput.js";
import { showTagSuggestions } from "./tagSuggestions.js";
import { tr, trHtml } from "../i18n.js";

export interface SelectionTagsDialogOptions {
  /** "3 models and IRs", "12 files": what the tags are being changed on. */
  subject: string;
  /** How many items are selected, so a tag on only some of them can be told from one on all. */
  total: number;
  /** The tags the selection carries now, each with how many of the items have it. */
  current: Array<{ tag: string; count: number }>;
  /** Every tag in use, for the box's autocomplete. */
  suggestions: string[];
  /** Tags worked out from the selection itself, offered as one-click chips. */
  suggested?: string[];
}

export interface SelectionTagsResult {
  add: string[];
  remove: string[];
}

/**
 * One dialog for a selection's tags. A pill is a tag some or all of the selection has; clicking
 * it marks it to be taken off (again to keep it). The box adds tags to every item. Answers null
 * when cancelled or when nothing was changed.
 */
export function showSelectionTagsModal(options: SelectionTagsDialogOptions): Promise<SelectionTagsResult | null> {
  return new Promise((resolve) => {
    const backdrop = document.createElement("div");
    backdrop.className = "modal tag-manager-modal";
    backdrop.style.display = "flex";
    const pills = [...options.current]
      .sort((a, b) => a.tag.localeCompare(b.tag, undefined, { sensitivity: "base" }))
      .map(({ tag, count }) => {
      const partial = count < options.total;
      return `<button${htmlAttrs({
        type: "button",
        class: classNames("resource-browser-tag-pill", "models-tag-toggle", partial && "is-partial"),
        "data-tag": tag,
        "aria-pressed": "true",
        title: partial ? tr("library.onOfClickToTake", { count, total: options.total }) : tr("library.onAllOfThemClick"),
      })}>${htmlText(tag)}<span class="models-tag-toggle-mark" aria-hidden="true">✕</span></button>`;
    }).join("");
    backdrop.innerHTML = `
      <div class="modal-content tag-bulk-modal-content" role="dialog" aria-modal="true" aria-label="${trHtml("common.tags")}">
        <div class="modal-header">
          <h3>${trHtml("common.tags")}</h3>
          <button class="modal-close" type="button" aria-label="${trHtml("common.close")}">×</button>
        </div>
        <div class="modal-body tag-bulk-modal-body">
          <p class="tag-manager-subtitle">${escapeHtml(tr("library.on", { subject: options.subject }))}</p>
          <div class="models-tags-current">${pills || `<span class="tag-manager-subtitle">${trHtml("library.noTagsYet")}</span>`}</div>
          <p class="tag-manager-subtitle">${trHtml("library.addToAllOfThem")}</p>
          <div class="tag-bulk-pill-mount"></div>
        </div>
        <div class="modal-footer">
          <button class="secondary" data-action="cancel" type="button">${trHtml("common.cancel")}</button>
          <button data-action="confirm" type="button">${trHtml("common.apply")}</button>
        </div>
      </div>
    `;
    document.body.appendChild(backdrop);
    const returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;

    const mount = backdrop.querySelector<HTMLElement>(".tag-bulk-pill-mount")!;
    const pill: TagPillController = createTagPillInput({
      container: mount,
      suggestions: options.suggestions,
      placeholder: tr("library.typeOrPickTags"),
    });
    showTagSuggestions(pill, mount, options.suggested ?? []);

    const close = (result: SelectionTagsResult | null): void => {
      pill.destroy();
      backdrop.remove();
      if (returnFocus?.isConnected) returnFocus.focus({ preventScroll: true });
      resolve(result && (result.add.length || result.remove.length) ? result : null);
    };

    backdrop.addEventListener("click", (event) => {
      const toggle = (event.target as HTMLElement | null)?.closest<HTMLButtonElement>(".models-tag-toggle");
      if (!toggle) return;
      const kept = toggle.getAttribute("aria-pressed") !== "true";
      toggle.setAttribute("aria-pressed", String(kept));
      toggle.classList.toggle("is-removed", !kept);
    });
    backdrop.addEventListener("mousedown", (e) => {
      if (e.target === backdrop) close(null);
    });
    backdrop.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        close(null);
      }
    });
    backdrop.querySelector(".modal-close")?.addEventListener("click", () => close(null));
    backdrop.querySelector("[data-action='cancel']")?.addEventListener("click", () => close(null));
    backdrop.querySelector("[data-action='confirm']")?.addEventListener("click", () => {
      const remove = Array.from(backdrop.querySelectorAll<HTMLElement>(".models-tag-toggle.is-removed")).map((el) => el.dataset.tag ?? "").filter(Boolean);
      const gone = new Set(remove.map((tag) => tag.toLowerCase()));
      close({ add: pill.getTags().filter((tag) => !gone.has(tag.toLowerCase())), remove });
    });
    pill.focus();
  });
}

export interface BulkCategoryDialogOptions {
  title: string;
  description: string;
  categories: string[];
  irOnly: boolean;
  hasMixedIrAndNam: boolean;
}

export function showBulkCategoryModal(options: BulkCategoryDialogOptions): Promise<string | null> {
  return new Promise((resolve) => {
    const backdrop = document.createElement("div");
    backdrop.className = "modal tag-manager-modal";
    backdrop.style.display = "flex";
    const fieldHtml = options.irOnly
      ? `<select class="tag-bulk-category-select">
           <option value="cab">${trHtml("library.cabs")}</option>
           <option value="reverb">${trHtml("library.reverbs")}</option>
         </select>`
      : `<input type="text" class="tag-bulk-category-input" list="bulk-cat-datalist" placeholder="${trHtml("library.chooseOrTypeACategory")}" autocomplete="off" />
         <datalist id="bulk-cat-datalist">${options.categories.map((c) => `<option value="${escapeHtml(c)}"></option>`).join("")}</datalist>`;
    const warnHtml = options.hasMixedIrAndNam
      ? `<p class="tag-bulk-category-note">${trHtml("library.anIrIsACab")}</p>`
      : "";
    backdrop.innerHTML = `
      <div class="modal-content tag-bulk-modal-content" role="dialog" aria-modal="true" aria-label="${trHtml("common.setCategory")}">
        <div class="modal-header">
          <h3>${escapeHtml(options.title)}</h3>
          <button class="modal-close" type="button" aria-label="${trHtml("common.close")}">×</button>
        </div>
        <div class="modal-body tag-bulk-modal-body">
          <p class="tag-manager-subtitle">${escapeHtml(options.description)}</p>
          ${fieldHtml}
          ${warnHtml}
        </div>
        <div class="modal-footer">
          <button class="secondary" data-action="cancel" type="button">${trHtml("common.cancel")}</button>
          <button data-action="confirm" type="button">${trHtml("common.apply")}</button>
        </div>
      </div>
    `;
    document.body.appendChild(backdrop);

    const selectEl = backdrop.querySelector<HTMLSelectElement>(".tag-bulk-category-select");
    const inputEl = backdrop.querySelector<HTMLInputElement>(".tag-bulk-category-input");

    const close = (result: string | null): void => {
      backdrop.remove();
      resolve(result);
    };

    const submit = (): void => {
      const value = (selectEl ? selectEl.value : inputEl?.value ?? "").trim();
      close(value || null);
    };

    backdrop.addEventListener("mousedown", (e) => {
      if (e.target === backdrop) close(null);
    });
    backdrop.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        close(null);
      } else if (e.key === "Enter" && document.activeElement === inputEl) {
        e.preventDefault();
        submit();
      }
    });
    backdrop.querySelector(".modal-close")?.addEventListener("click", () => close(null));
    backdrop.querySelector("[data-action='cancel']")?.addEventListener("click", () => close(null));
    backdrop.querySelector("[data-action='confirm']")?.addEventListener("click", submit);
    (selectEl ?? inputEl)?.focus();
  });
}
