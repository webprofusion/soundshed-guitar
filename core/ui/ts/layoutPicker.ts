/**
 * Effect Layout Picker
 *
 * Floating popover launched from the effect shell header. Lets the user switch the
 * selected effect between the standard auto-generated controls and any custom
 * layout available for that effect type, and decide how widely that choice sticks:
 * for the effect type, for models matching a make/model keyword, or for one preset.
 *
 * The popover is appended to <body> with fixed positioning because the effect
 * shell clips its own overflow.
 *
 * It opens from Choose… in the header's layout menu (signalPath/layoutSwitch.ts), whose other
 * two choices switch between the standard controls and the custom layout without it.
 */

import { escapeHtml } from "./utils.js";
import { showNotification } from "./notifications.js";
import { getUiZoom } from "./pointerDrag.js";
import {
  STANDARD_LAYOUT_ID,
  customLayoutEntryFor,
  getAvailableLayoutEntries,
  getLayoutPreferenceRulesForKeys,
  layoutLookupKeysFor,
  removeLayoutPreference,
  resolveLayoutSelection,
  setLayoutPreference,
  suggestLayoutKeywords,
  type LayoutPreferenceRule,
  type LayoutPreferenceScope,
} from "./layoutPreferences.js";
import type { LayoutLibraryEntry } from "./layoutTypes.js";
import { uiIcon } from "./uiIcon.js";
import { tr, trHtml } from "./i18n.js";

export interface LayoutPickerContext {
  effectType: string;
  blendId?: string;
  /** Human label for the effect, shown in the popover header. */
  nodeLabel: string;
  /** Lower-cased make/model text this node would be matched against. */
  matchText: string;
  presetId: string | null;
  presetName: string;
  /** Called after any change so the caller can re-render the params panel. */
  onApplied: () => void;
  /**
   * Opens the layout designer: `null` designs a brand-new layout for this effect
   * type, a layout id edits that layout, or with `asCopy` a new copy of it. Omit to hide
   * the design actions.
   */
  onDesignLayout?: (layoutId: string | null, asCopy?: boolean) => void;
}

/** Pencil glyph for the per-layout edit buttons. */
const EDIT_ICON_SVG = uiIcon("ui-pencil", { strokeWidth: 1.6 });

/** Two overlapping sheets for the per-layout duplicate buttons. */
const DUPLICATE_ICON_SVG = uiIcon("ui-copy");

/** The popover's two sections: choosing a layout, and managing saved rules. */
type LayoutPickerTab = "layout" | "rules";

let openPopover: HTMLElement | null = null;
let closeCurrentPopover: (() => void) | null = null;

/** Closes the layout picker, and answers whether it was open. Safe to call at any time. */
export function closeLayoutPicker(): boolean {
  const wasOpen = openPopover !== null;
  closeCurrentPopover?.();
  return wasOpen;
}

/** True when at least one custom layout exists for this effect (picker is useful). */
export function hasSelectableLayouts(effectType: string, blendId?: string): boolean {
  return getAvailableLayoutEntries(effectType, blendId).length > 0;
}

function scopeLabel(rule: LayoutPreferenceRule): string {
  switch (rule.scope) {
    case "preset":
      return tr("layouts.preset", { presetId: rule.presetName || rule.presetId || "(unknown)" });
    case "keyword":
      return tr("layouts.matching", { keyword: rule.keyword });
    default:
      return tr("layouts.thisEffectType");
  }
}

function layoutNameFor(layoutId: string, effectType: string, blendId?: string): string {
  if (layoutId === STANDARD_LAYOUT_ID) return tr("common.standardControls");
  const entry = getAvailableLayoutEntries(effectType, blendId).find((e) => e.layoutId === layoutId);
  if (!entry) return "(missing layout)";
  return entry.layout.name || tr("layouts.unnamedLayout");
}

function entryMetaText(entry: LayoutLibraryEntry): string {
  return tr("layouts.controls2", { count: entry.layout.controls.length, width: entry.layout.dimensions.width, height: entry.layout.dimensions.height, author: (entry.layout.author ? tr("common.by2", { author: entry.layout.author }) : "") });
}

/** Thumbnail + name/meta pair shared by the radio options, the dropdown trigger and its items. */
function renderChoiceBodyHtml(thumb: string, name: string, meta: string, badgesHtml: string): string {
  return `
    <span class="layout-picker-option-thumb">${thumb ? `<img src="${escapeHtml(thumb)}" alt="" />` : ""}</span>
    <span class="layout-picker-option-text">
      <span class="layout-picker-option-name">${escapeHtml(name)}${badgesHtml}</span>
      <span class="layout-picker-option-meta">${escapeHtml(meta)}</span>
    </span>
  `;
}

function renderEntryChoiceHtml(entry: LayoutLibraryEntry): string {
  return renderChoiceBodyHtml(
    entry.layout.thumbnailDataUrl ?? "",
    entry.layout.name || tr("layouts.unnamedLayout"),
    entryMetaText(entry),
    entry.isFactory ? `<span class="layout-picker-badge">${trHtml("common.factory")}</span>` : "",
  );
}

/** Factory layouts are read-only: opening one in the designer forks an editable copy. */
function editTitleFor(entry: LayoutLibraryEntry): string {
  const name = entry.layout.name || tr("layouts.unnamedLayout");
  return entry.isFactory
    ? tr("layouts.editACopyOfIn", { name })
    : tr("layouts.editInTheLayoutDesigner", { name });
}

function renderEditButtonHtml(entry: LayoutLibraryEntry, extraClass = ""): string {
  const title = escapeHtml(editTitleFor(entry));
  return `<button type="button" class="layout-picker-option-edit${escapeHtml(extraClass ? ` ${extraClass}` : "")}" data-layout-id="${escapeHtml(entry.layoutId)}" title="${title}" aria-label="${title}">${EDIT_ICON_SVG}</button>`;
}

/** Styled as the edit button; opens a new copy of the layout in the designer. */
function renderDuplicateButtonHtml(entry: LayoutLibraryEntry): string {
  const title = escapeHtml(tr("layouts.duplicateAsANewLayout", { name: entry.layout.name || tr("layouts.unnamedLayout") }));
  return `<button type="button" class="layout-picker-option-edit layout-picker-option-duplicate" data-layout-id="${escapeHtml(entry.layoutId)}" title="${title}" aria-label="${title}">${DUPLICATE_ICON_SVG}</button>`;
}

function renderDropdownItemHtml(entry: LayoutLibraryEntry, isSelected: boolean, canDesign: boolean): string {
  return `
    <div class="layout-picker-dropdown-row">
      <button
        type="button"
        class="layout-picker-dropdown-item${isSelected ? " is-selected" : ""}"
        role="option"
        aria-selected="${isSelected ? "true" : "false"}"
        data-layout-id="${escapeHtml(entry.layoutId)}"
      >${renderEntryChoiceHtml(entry)}</button>
      ${canDesign ? renderDuplicateButtonHtml(entry) + renderEditButtonHtml(entry) : ""}
    </div>
  `;
}

function renderHeaderHtml(context: LayoutPickerContext): string {
  return `
    <div class="layout-picker-header">
      <div class="layout-picker-title">${trHtml("common.effectLayout")}</div>
      <div class="layout-picker-subtitle">${escapeHtml(context.nodeLabel)}</div>
      <button type="button" class="layout-picker-close" aria-label="${trHtml("common.close")}">×</button>
    </div>
  `;
}

function renderPopoverInner(context: LayoutPickerContext, activeTab: LayoutPickerTab): string {
  const { effectType, blendId } = context;
  const entries = getAvailableLayoutEntries(effectType, blendId);
  const lookupKeys = layoutLookupKeysFor(effectType, blendId);
  const resolution = { effectType, blendId, matchText: context.matchText, presetId: context.presetId };
  const selection = resolveLayoutSelection(resolution);
  const activeLayoutId = selection.layoutId ?? STANDARD_LAYOUT_ID;
  const rules = getLayoutPreferenceRulesForKeys(lookupKeys);
  const suggestions = suggestLayoutKeywords(context.matchText);

  const sourceNote = (() => {
    switch (selection.source) {
      case "preset":
        return tr("layouts.currentlySetByAPreset");
      case "keyword":
        return tr("layouts.currentlySetByTheKeyword", { keyword: selection.rule?.keyword });
      case "effectType":
        return tr("layouts.currentlySetForThisEffect");
      case "libraryDefault":
        return tr("layouts.currentlyUsingTheLayoutLibrary");
      default:
        return tr("layouts.noLayoutPreferenceSetShowing");
    }
  })();

  const canDesign = typeof context.onDesignLayout === "function";

  // An effect type can accumulate many layouts, so they live behind one dropdown
  // rather than one radio each. The radio pair is "standard vs custom"; the dropdown
  // decides *which* custom layout, and carries its id as the custom radio's value.
  const customIsActive = activeLayoutId !== STANDARD_LAYOUT_ID
    && entries.some((entry) => entry.layoutId === activeLayoutId);
  const selectedEntry = customLayoutEntryFor(resolution);

  const standardOptionHtml = `
    <div class="layout-picker-option-row">
      <label class="layout-picker-option${customIsActive ? "" : " is-active"}">
        <input type="radio" name="layout-picker-layout" value="${escapeHtml(STANDARD_LAYOUT_ID)}"${customIsActive ? "" : " checked"} />
        ${renderChoiceBodyHtml("", tr("common.standardControls"), tr("layouts.autoGeneratedKnobsAndSwitches"), "")}
      </label>
    </div>
  `;

  const customOptionHtml = selectedEntry
    ? `
    <div class="layout-picker-option-row">
      <label class="layout-picker-option${customIsActive ? " is-active" : ""}">
        <input
          type="radio"
          name="layout-picker-layout"
          class="layout-picker-custom-radio"
          value="${escapeHtml(selectedEntry.layoutId)}"${customIsActive ? " checked" : ""}
        />
        ${renderChoiceBodyHtml("", tr("common.customLayout"), entries.length === 1 ? "1 layout available" : tr("layouts.layoutsAvailable", { count: entries.length }), "")}
      </label>
    </div>
    <div class="layout-picker-dropdown-row layout-picker-custom-row">
      <details class="layout-picker-dropdown">
        <summary class="layout-picker-dropdown-trigger" title="${trHtml("layouts.chooseACustomLayout")}">
          <span class="layout-picker-dropdown-selected">${renderEntryChoiceHtml(selectedEntry)}</span>
          <span class="layout-picker-dropdown-caret" aria-hidden="true">▾</span>
        </summary>
        <div class="layout-picker-dropdown-list" role="listbox" aria-label="${trHtml("layouts.customLayouts")}">
          ${entries.map((entry) => renderDropdownItemHtml(entry, entry.layoutId === selectedEntry.layoutId, canDesign)).join("")}
        </div>
      </details>
      ${canDesign ? renderDuplicateButtonHtml(selectedEntry) + renderEditButtonHtml(selectedEntry, "layout-picker-dropdown-edit") : ""}
    </div>
  `
    : `<div class="layout-picker-empty">${trHtml("layouts.noCustomLayoutsForThis")}</div>`;

  const optionsHtml = standardOptionHtml + customOptionHtml;

  const presetScopeHtml = context.presetId
    ? `
      <label class="layout-picker-scope">
        <input type="radio" name="layout-picker-scope" value="preset" />
        <span>${trHtml("layouts.onlyThePreset", { presetId: escapeHtml(context.presetName || context.presetId) })}</span>
      </label>
    `
    : `
      <label class="layout-picker-scope is-disabled">
        <input type="radio" name="layout-picker-scope" value="preset" disabled />
        <span>${trHtml("layouts.onlyThisPresetSaveThe")}</span>
      </label>
    `;

  const suggestionsHtml = suggestions.length
    ? `<div class="layout-picker-suggestions">${suggestions
      .map((keyword) => `<button type="button" class="layout-picker-suggestion" data-keyword="${escapeHtml(keyword)}">${escapeHtml(keyword)}</button>`)
      .join("")}</div>`
    : "";

  const rulesHtml = rules.length
    ? `
      <div class="layout-picker-note">${trHtml("layouts.mostSpecificRuleWinsPreset")}</div>
      <ul class="layout-picker-rules">
        ${rules.map((rule) => `
          <li class="layout-picker-rule">
            <span class="layout-picker-rule-text">
              <strong>${escapeHtml(scopeLabel(rule))}</strong>
              <span>→ ${escapeHtml(layoutNameFor(rule.layoutId, effectType, blendId))}</span>
            </span>
            <button type="button" class="layout-picker-rule-remove" data-rule-id="${escapeHtml(rule.id)}" title="${trHtml("layouts.deleteRule")}" aria-label="${trHtml("layouts.deleteRule")}">×</button>
          </li>
        `).join("")}
      </ul>
    `
    : `<div class="layout-picker-empty">${trHtml("layouts.noSavedRulesForThis")}</div>`;

  const onLayoutTab = activeTab === "layout";

  return `
    ${renderHeaderHtml(context)}
    <div class="layout-picker-tabs" role="tablist" aria-label="${trHtml("layouts.effectLayoutSections")}">
      <button
        type="button"
        class="layout-picker-tab${onLayoutTab ? " is-active" : ""}"
        role="tab"
        data-tab="layout"
        aria-selected="${onLayoutTab ? "true" : "false"}"
      >${trHtml("common.layout")}</button>
      <button
        type="button"
        class="layout-picker-tab${onLayoutTab ? "" : " is-active"}"
        role="tab"
        data-tab="rules"
        aria-selected="${onLayoutTab ? "false" : "true"}"
      >${trHtml("layouts.rules", { count: rules.length ? ` (${rules.length})` : "" })}</button>
    </div>
    <div class="layout-picker-body">
      <div class="layout-picker-tabpanel" data-tab="layout" role="tabpanel"${onLayoutTab ? "" : " hidden"}>
        <div class="layout-picker-note">${escapeHtml(sourceNote)}</div>
        <div class="layout-picker-section">
          <div class="layout-picker-section-title">${trHtml("common.layout")}</div>
          <div class="layout-picker-options">${optionsHtml}</div>
        </div>
        <div class="layout-picker-section">
          <div class="layout-picker-section-title">${trHtml("layouts.rememberThisFor")}</div>
          <label class="layout-picker-scope">
            <input type="radio" name="layout-picker-scope" value="effectType" checked />
            <span>${trHtml("layouts.everyUseOfThisEffect")}</span>
          </label>
          ${presetScopeHtml}
          <label class="layout-picker-scope">
            <input type="radio" name="layout-picker-scope" value="keyword" />
            <span>${trHtml("layouts.ampsFxMatchingAKeyword")}</span>
          </label>
          <input
            class="layout-picker-keyword"
            type="text"
            placeholder="${trHtml("layouts.eGTwinAc30Rectifier")}"
            value="${escapeHtml(suggestions[0] ?? "")}"
            aria-label="${trHtml("layouts.makeOrModelKeyword")}"
          />
          ${suggestionsHtml}
        </div>
      </div>
      <div class="layout-picker-tabpanel" data-tab="rules" role="tabpanel"${onLayoutTab ? " hidden" : ""}>
        ${rulesHtml}
      </div>
    </div>
    <div class="layout-picker-footer">
      <div class="layout-picker-footer-left">
        ${canDesign
      ? `<button type="button" class="layout-picker-btn layout-picker-new" title="${trHtml("layouts.designANewLayoutFor")}">${trHtml("layouts.newLayout")}</button>`
      : ""}
      </div>
      <button type="button" class="layout-picker-btn layout-picker-apply is-primary"${onLayoutTab ? "" : " hidden"}>${trHtml("common.apply")}</button>
    </div>
  `;
}

/** Keeps the standard/custom rows highlighted in step with the checked radio. */
function updateActiveOptionHighlight(popover: HTMLElement): void {
  popover.querySelectorAll<HTMLLabelElement>(".layout-picker-option").forEach((label) => {
    const radio = label.querySelector<HTMLInputElement>('input[name="layout-picker-layout"]');
    label.classList.toggle("is-active", Boolean(radio?.checked));
  });
}

/**
 * Wires the custom-layout dropdown. Picking an item points the "Custom layout" radio
 * at that layout — the radio's value is the id Apply reads — then updates the trigger
 * and collapses the list.
 */
function bindCustomLayoutDropdown(popover: HTMLElement, context: LayoutPickerContext): void {
  popover.querySelectorAll<HTMLInputElement>('input[name="layout-picker-layout"]').forEach((radio) => {
    radio.addEventListener("change", () => updateActiveOptionHighlight(popover));
  });

  const details = popover.querySelector<HTMLDetailsElement>(".layout-picker-dropdown");
  const customRadio = popover.querySelector<HTMLInputElement>(".layout-picker-custom-radio");
  if (!details || !customRadio) return;

  const selectedDisplay = details.querySelector<HTMLElement>(".layout-picker-dropdown-selected");
  const triggerEdit = popover.querySelector<HTMLButtonElement>(".layout-picker-dropdown-edit");
  const triggerDup = popover.querySelector<HTMLButtonElement>(".layout-picker-option-duplicate");
  const items = Array.from(details.querySelectorAll<HTMLButtonElement>(".layout-picker-dropdown-item"));

  items.forEach((item) => {
    item.addEventListener("click", () => {
      const layoutId = item.dataset.layoutId;
      if (!layoutId) return;
      const entry = getAvailableLayoutEntries(context.effectType, context.blendId)
        .find((candidate) => candidate.layoutId === layoutId);
      if (!entry) return;

      customRadio.value = layoutId;
      customRadio.checked = true;

      if (selectedDisplay) {
        selectedDisplay.innerHTML = renderEntryChoiceHtml(entry);
      }
      if (triggerEdit) {
        triggerEdit.dataset.layoutId = layoutId;
        const title = editTitleFor(entry);
        triggerEdit.title = title;
        triggerEdit.setAttribute("aria-label", title);
      }
      if (triggerDup) {
        triggerDup.dataset.layoutId = layoutId;
        const dupTitle = tr("layouts.duplicateAsANewLayout", { name: entry.layout.name || tr("layouts.unnamedLayout") });
        triggerDup.title = dupTitle;
        triggerDup.setAttribute("aria-label", dupTitle);
      }
      items.forEach((other) => {
        const isSelected = other === item;
        other.classList.toggle("is-selected", isSelected);
        other.setAttribute("aria-selected", isSelected ? "true" : "false");
      });

      details.open = false;
      updateActiveOptionHighlight(popover);
    });
  });
}

/**
 * Anchor rects are cached because applying a change re-renders the params panel,
 * which detaches the button we are anchored to — a detached element measures as
 * 0×0 at the origin and would fling the popover into the top-left corner.
 */
const lastAnchorRects = new WeakMap<HTMLElement, DOMRect>();

function positionPopover(popover: HTMLElement, anchor: HTMLElement): void {
  let rect = anchor.getBoundingClientRect();
  if (anchor.isConnected && (rect.width || rect.height)) {
    lastAnchorRects.set(anchor, rect);
  } else {
    rect = lastAnchorRects.get(anchor) ?? rect;
  }
  const zoom = getUiZoom();
  const width = popover.offsetWidth;
  const height = popover.offsetHeight;
  const margin = 8;
  const vw = window.innerWidth / zoom;
  const vh = window.innerHeight / zoom;

  let left = rect.right / zoom - width;
  left = Math.max(margin, Math.min(left, vw - width - margin));

  let top = rect.bottom / zoom + 6;
  if (top + height > vh - margin) {
    // Not enough room below — flip above the button, then clamp.
    top = Math.max(margin, rect.top / zoom - height - 6);
  }

  popover.style.left = `${Math.round(left)}px`;
  popover.style.top = `${Math.round(top)}px`;
}

/**
 * Opens the layout picker anchored to `anchor`. Re-opening while already open
 * toggles it closed, matching the other header popovers.
 */
export function openLayoutPicker(anchor: HTMLElement, context: LayoutPickerContext): void {
  if (openPopover) {
    const sameAnchor = openPopover.dataset.anchorId === anchor.dataset.nodeId;
    closeLayoutPicker();
    if (sameAnchor) return;
  }

  // Survives re-renders (e.g. after deleting a rule) so the user stays on their tab.
  let activeTab: LayoutPickerTab = "layout";

  const popover = document.createElement("div");
  popover.className = "layout-picker-popover";
  popover.dataset.anchorId = anchor.dataset.nodeId ?? "";
  popover.setAttribute("role", "dialog");
  popover.setAttribute("aria-label", tr("common.effectLayout"));
  popover.innerHTML = renderPopoverInner(context, activeTab);
  document.body.appendChild(popover);
  openPopover = popover;

  positionPopover(popover, anchor);

  const onDocumentPointerDown = (event: PointerEvent) => {
    const target = event.target as Node | null;
    if (!target) return;
    if (popover.contains(target) || anchor.contains(target)) return;
    close();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.stopPropagation();
      close();
    }
  };
  const onReposition = () => positionPopover(popover, anchor);

  function close(): void {
    document.removeEventListener("pointerdown", onDocumentPointerDown, true);
    document.removeEventListener("keydown", onKeyDown, true);
    window.removeEventListener("resize", onReposition);
    window.removeEventListener("scroll", onReposition, true);
    popover.remove();
    if (openPopover === popover) {
      openPopover = null;
      closeCurrentPopover = null;
    }
    anchor.setAttribute("aria-expanded", "false");
  }

  closeCurrentPopover = close;
  anchor.setAttribute("aria-expanded", "true");
  document.addEventListener("pointerdown", onDocumentPointerDown, true);
  document.addEventListener("keydown", onKeyDown, true);
  window.addEventListener("resize", onReposition);
  window.addEventListener("scroll", onReposition, true);

  const rerender = () => {
    popover.innerHTML = renderPopoverInner(context, activeTab);
    bind();
    positionPopover(popover, anchor);
  };

  /** Tab switching is a pure show/hide so the pending layout selection survives it. */
  const showTab = (tab: LayoutPickerTab) => {
    activeTab = tab;
    popover.querySelectorAll<HTMLButtonElement>(".layout-picker-tab").forEach((btn) => {
      const isActive = btn.dataset.tab === tab;
      btn.classList.toggle("is-active", isActive);
      btn.setAttribute("aria-selected", isActive ? "true" : "false");
    });
    popover.querySelectorAll<HTMLElement>(".layout-picker-tabpanel").forEach((panel) => {
      panel.hidden = panel.dataset.tab !== tab;
    });
    // Apply commits the Layout tab's selection; it has nothing to do on Rules.
    const applyBtn = popover.querySelector<HTMLButtonElement>(".layout-picker-apply");
    if (applyBtn) applyBtn.hidden = tab !== "layout";
    positionPopover(popover, anchor);
  };

  function bind(): void {
    popover.querySelector<HTMLButtonElement>(".layout-picker-close")?.addEventListener("click", () => close());

    popover.querySelectorAll<HTMLButtonElement>(".layout-picker-tab").forEach((btn) => {
      btn.addEventListener("click", () => {
        const tab = btn.dataset.tab;
        if (tab === "layout" || tab === "rules") showTab(tab);
      });
    });

    bindCustomLayoutDropdown(popover, context);

    const keywordInput = popover.querySelector<HTMLInputElement>(".layout-picker-keyword");
    const scopeInputs = Array.from(popover.querySelectorAll<HTMLInputElement>('input[name="layout-picker-scope"]'));

    popover.querySelectorAll<HTMLButtonElement>(".layout-picker-suggestion").forEach((btn) => {
      btn.addEventListener("click", () => {
        if (keywordInput) {
          keywordInput.value = btn.dataset.keyword ?? "";
        }
        const keywordScope = scopeInputs.find((input) => input.value === "keyword");
        if (keywordScope) keywordScope.checked = true;
      });
    });

    keywordInput?.addEventListener("focus", () => {
      const keywordScope = scopeInputs.find((input) => input.value === "keyword");
      if (keywordScope) keywordScope.checked = true;
    });

    popover.querySelectorAll<HTMLButtonElement>(".layout-picker-rule-remove").forEach((btn) => {
      btn.addEventListener("click", () => {
        const ruleId = btn.dataset.ruleId;
        if (!ruleId) return;
        removeLayoutPreference(ruleId);
        context.onApplied();
        rerender();
      });
    });

    // Design actions close the popover first: the designer is a modal the popover
    // would otherwise sit over.
    popover.querySelector<HTMLButtonElement>(".layout-picker-new")?.addEventListener("click", () => {
      close();
      context.onDesignLayout?.(null);
    });

    popover.querySelectorAll<HTMLButtonElement>(".layout-picker-option-edit").forEach((btn) => {
      btn.addEventListener("click", (event) => {
        // Keep the click off the sibling label so editing does not change the selection.
        event.preventDefault();
        event.stopPropagation();
        const layoutId = btn.dataset.layoutId;
        if (!layoutId) return;
        close();
        context.onDesignLayout?.(layoutId, btn.classList.contains("layout-picker-option-duplicate"));
      });
    });

    popover.querySelector<HTMLButtonElement>(".layout-picker-apply")?.addEventListener("click", () => {
      const layoutInput = popover.querySelector<HTMLInputElement>('input[name="layout-picker-layout"]:checked');
      if (!layoutInput) return;
      const layoutId = layoutInput.value;
      const scope = (scopeInputs.find((input) => input.checked)?.value ?? "effectType") as LayoutPreferenceScope;
      const keyword = (keywordInput?.value ?? "").trim().toLowerCase();

      if (scope === "keyword" && !keyword) {
        showNotification(tr("layouts.enterAMakeOrModel"));
        keywordInput?.focus();
        return;
      }
      if (scope === "preset" && !context.presetId) {
        showNotification(tr("layouts.saveThePresetBeforePinning"));
        return;
      }

      // Blend-specific layouts are keyed on the blend; everything else on the type.
      const lookupKey = layoutLookupKeysFor(context.effectType, context.blendId)[0];
      setLayoutPreference({
        lookupKey,
        scope,
        layoutId,
        keyword: scope === "keyword" ? keyword : undefined,
        presetId: scope === "preset" ? (context.presetId ?? undefined) : undefined,
        presetName: scope === "preset" ? context.presetName : undefined,
      });

      showNotification(tr("layouts.layoutSetTo", { blendId: layoutNameFor(layoutId, context.effectType, context.blendId) }));
      context.onApplied();
      close();
    });
  }

  bind();
}
