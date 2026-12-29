/**
 * The "Filters" panel of the Models & IRs toolbar: what is rarely needed (architecture, source,
 * status, pack grouping, saving and resetting). It stays open while its switches are worked and is
 * redrawn from the page's state after each change. "Tags", beside it, is ../../tagFilterMenu.ts.
 */

import { htmlAttrs, htmlTag, htmlText } from "../../htmlBuild.js";
import { closePopupMenu, openPopupPanel } from "../../popupMenu.js";
import { SOURCE_LABELS, STATUS_LABELS, statusesFor, type ModelsFilter, type ModelsSourceGroup } from "./model.js";
import { tr, trHtml } from "../../i18n.js";

export interface FiltersPopoverHost {
  filter(): ModelsFilter;
  group(): ModelsSourceGroup;
  groupPacks(): boolean;
  /** Whether "Save these filters…" is shown at all (false in the effect slot picker). */
  showSave?: boolean;
  /** Whether anything is set that "Save these filters…" would keep. */
  canSave(): boolean;
  change(patch: Partial<ModelsFilter>): void;
  setGroupPacks(on: boolean): void;
  save(): void;
  reset(): void;
  /** On a phone the toolbar has no room for these, so they are in here. */
  phone?: {
    sorts(): Array<[value: string, label: string]>;
    openTags(): void;
  };
}

function choiceGroup(legend: string, name: string, choices: Array<[value: string, label: string]>, current: string): string {
  const buttons = choices.map(([value, label]) => htmlTag("button", {
    class: "models-choice",
    type: "button",
    "data-choice": name,
    "data-value": value,
    "aria-pressed": String(value === current),
  }, htmlText(label))).join("");
  return `<fieldset class="models-popover-group"><legend>${htmlText(legend)}</legend><div class="models-popover-choices">${buttons}</div></fieldset>`;
}

export function openFiltersPopover(anchor: HTMLElement, host: FiltersPopoverHost): void {
  void openPopupPanel({
    anchor,
    label: tr("library.moreFilters"),
    className: "models-popover",
    alignEnd: true,
    build(panel) {
      const draw = (focus?: { name: string; value: string }): void => {
        const filter = host.filter();
        const library = host.group() === "library";
        const parts: string[] = [];
        if (host.phone) {
          parts.push(
            `<div><button class="btn btn-secondary models-menu-btn${filter.tags.length ? " is-set" : ""}" type="button" data-popover="tags">${trHtml("common.tags")}`
              + `${filter.tags.length ? `<span class="models-count-badge">${filter.tags.length}</span>` : ""}</button></div>`,
            `<label class="models-popover-check"><input${htmlAttrs({ type: "checkbox", "data-popover": "favourites", checked: filter.favouritesOnly })} />${trHtml("common.favouritesOnly")}</label>`,
            choiceGroup(tr("common.sort"), "sort", host.phone.sorts(), filter.sort),
          );
        }
        if (library) {
          if (filter.type !== "ir") {
            parts.push(choiceGroup(tr("common.architecture"), "architecture", [["all", tr("common.any")], ["A1", "A1"], ["A2", "A2"]], filter.architecture));
          }
          parts.push(choiceGroup(tr("common.source"), "source", [["all", tr("common.any")], ...Object.entries(SOURCE_LABELS)], filter.source));
        }
        parts.push(choiceGroup(tr("common.status"), "status", statusesFor(host.group()).map((status) => [status, STATUS_LABELS[status]]), filter.status));
        if (library) {
          parts.push(`<label class="models-popover-check"><input${htmlAttrs({ type: "checkbox", "data-popover": "group-packs", checked: host.groupPacks() })} />${trHtml("common.groupPacks")}</label>`);
        }
        const save = library && host.showSave !== false
          ? `<button${htmlAttrs({ class: "models-link-btn", type: "button", "data-popover": "save", disabled: !host.canSave() })}>${trHtml("library.saveTheseFilters2")}</button>`
          : "<span></span>";
        parts.push(`<div class="models-popover-actions">${save}<button class="models-link-btn" type="button" data-popover="reset">${trHtml("common.reset")}</button></div>`);
        panel.innerHTML = parts.join("");
        if (focus) {
          panel.querySelector<HTMLElement>(`[data-choice="${focus.name}"][data-value="${CSS.escape(focus.value)}"]`)?.focus({ preventScroll: true });
        }
      };
      panel.addEventListener("click", (event) => {
        const target = event.target instanceof Element ? event.target : null;
        const choice = target?.closest<HTMLElement>("[data-choice]");
        if (choice) {
          const name = choice.dataset.choice ?? "";
          const value = choice.dataset.value ?? "all";
          host.change({ [name]: value } as Partial<ModelsFilter>);
          draw({ name, value });
          return;
        }
        const action = target?.closest<HTMLElement>("button[data-popover]")?.dataset.popover;
        if (action === "save") {
          closePopupMenu();
          host.save();
        } else if (action === "tags") {
          closePopupMenu();
          host.phone?.openTags();
        } else if (action === "reset") {
          host.reset();
          draw();
          panel.querySelector<HTMLElement>("button")?.focus({ preventScroll: true });
        }
      });
      panel.addEventListener("change", (event) => {
        const box = event.target instanceof HTMLInputElement && event.target.dataset.popover === "group-packs" ? event.target : null;
        if (box) host.setGroupPacks(box.checked);
        if (event.target instanceof HTMLInputElement && event.target.dataset.popover === "favourites") {
          host.change({ favouritesOnly: event.target.checked });
        }
      });
      draw();
    },
  });
}
