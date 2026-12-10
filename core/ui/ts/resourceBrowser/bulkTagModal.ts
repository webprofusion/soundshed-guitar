/**
 * Shared modals for bulk tag add/remove and bulk category editing (with pill input
 * + autocomplete and strict IR category choices).
 */

import { escapeHtml } from "../utils.js";
import { createTagPillInput, type TagPillController } from "./tagPillInput.js";
import { showTagSuggestions } from "./tagSuggestions.js";

export interface BulkTagDialogOptions {
  title: string;
  description: string;
  confirmLabel: string;
  placeholder?: string;
  suggestions: string[];
  restrictToSuggestions?: boolean;
  /** Tags worked out from the selection itself, offered as one-click chips. */
  suggested?: string[];
}

export function showBulkTagModal(options: BulkTagDialogOptions): Promise<string[] | null> {
  return new Promise((resolve) => {
    const backdrop = document.createElement("div");
    backdrop.className = "modal tag-manager-modal";
    backdrop.style.display = "flex";
    backdrop.innerHTML = `
      <div class="modal-content tag-bulk-modal-content" role="dialog" aria-modal="true">
        <div class="modal-header">
          <h3>${escapeHtml(options.title)}</h3>
          <button class="modal-close" type="button" aria-label="Close">×</button>
        </div>
        <div class="modal-body tag-bulk-modal-body">
          <p class="tag-manager-subtitle">${escapeHtml(options.description)}</p>
          <div class="tag-bulk-pill-mount"></div>
        </div>
        <div class="modal-footer">
          <button class="secondary" data-action="cancel" type="button">Cancel</button>
          <button data-action="confirm" type="button">${escapeHtml(options.confirmLabel)}</button>
        </div>
      </div>
    `;
    document.body.appendChild(backdrop);

    const mount = backdrop.querySelector<HTMLElement>(".tag-bulk-pill-mount")!;
    const pill: TagPillController = createTagPillInput({
      container: mount,
      suggestions: options.suggestions,
      placeholder: options.placeholder ?? "Type or pick tags…",
      restrictToSuggestions: options.restrictToSuggestions,
    });
    showTagSuggestions(pill, mount, options.suggested ?? []);

    const close = (result: string[] | null): void => {
      pill.destroy();
      backdrop.remove();
      resolve(result);
    };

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
      close(pill.getTags());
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
           <option value="cab">cab (Cabinet IR)</option>
           <option value="reverb">reverb (Reverb IR)</option>
         </select>`
      : `<input type="text" class="tag-bulk-category-input" list="bulk-cat-datalist" placeholder="Choose or type a category…" autocomplete="off" />
         <datalist id="bulk-cat-datalist">${options.categories.map((c) => `<option value="${escapeHtml(c)}"></option>`).join("")}</datalist>`;
    const warnHtml = options.hasMixedIrAndNam
      ? `<p class="tag-bulk-category-note">Note: IR categories only accept "cab" or "reverb"; other names apply to NAM models only.</p>`
      : "";
    backdrop.innerHTML = `
      <div class="modal-content tag-bulk-modal-content" role="dialog" aria-modal="true">
        <div class="modal-header">
          <h3>${escapeHtml(options.title)}</h3>
          <button class="modal-close" type="button" aria-label="Close">×</button>
        </div>
        <div class="modal-body tag-bulk-modal-body">
          <p class="tag-manager-subtitle">${escapeHtml(options.description)}</p>
          ${fieldHtml}
          ${warnHtml}
        </div>
        <div class="modal-footer">
          <button class="secondary" data-action="cancel" type="button">Cancel</button>
          <button data-action="confirm" type="button">Apply</button>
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
