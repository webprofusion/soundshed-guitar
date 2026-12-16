/**
 * The two small panels of the Models & IRs toolbar: "Tags" (a searchable list of every tag with
 * its count, several can be on) and "Filters" (what is rarely needed: architecture, source,
 * status, pack grouping, saving and resetting). Both stay open while their switches are worked
 * and are redrawn from the page's state after each change.
 */

import { htmlAttrs, htmlTag, htmlText } from "../../htmlBuild.js";
import { closePopupMenu, openPopupPanel } from "../../popupMenu.js";
import { SOURCE_LABELS, STATUS_LABELS, statusesFor, type ModelsFilter, type ModelsSourceGroup } from "./model.js";
import { tr, trHtml } from "../../i18n.js";

export interface TagsPopoverHost {
  /** Every tag with how many of the rows in view carry it, and which are on. Read on each draw. */
  tags(): Array<{ tag: string; count: number; active: boolean }>;
  toggle(tag: string): void;
  manage?: () => void;
}

export function openTagsPopover(anchor: HTMLElement, host: TagsPopoverHost): void {
  void openPopupPanel({
    anchor,
    label: tr("library.filterByTag"),
    className: "models-popover",
    build(panel) {
      panel.innerHTML = `<input class="models-popover-search" type="search" placeholder="${trHtml("library.findATag")}" aria-label="${trHtml("library.findATag2")}" autocomplete="off" />`
        + `<div class="models-popover-list" role="group" aria-label="${trHtml("common.tags")}"></div>`
        + (host.manage ? `<div class="models-popover-actions"><button class="models-link-btn" type="button" data-popover="manage">${trHtml("common.manageTags")}</button></div>` : "");
      const search = panel.querySelector<HTMLInputElement>(".models-popover-search")!;
      const list = panel.querySelector<HTMLElement>(".models-popover-list")!;
      const draw = (): void => {
        const query = search.value.trim().toLowerCase();
        const tags = host.tags()
          .filter((entry) => !query || entry.tag.toLowerCase().includes(query))
          .sort((a, b) => a.tag.localeCompare(b.tag, undefined, { sensitivity: "base" }));
        list.innerHTML = tags.length
          ? tags.map((entry) => htmlTag("button", {
            class: `popup-menu-item${entry.active ? " is-checked" : ""}`,
            type: "button",
            role: "menuitemcheckbox",
            "aria-checked": String(entry.active),
            "data-tag": entry.tag,
          }, `<span class="popup-menu-tick" aria-hidden="true">${entry.active ? "✓" : ""}</span>`
            + `<span class="popup-menu-label">${htmlText(entry.tag)}</span>`
            + `<span class="popup-menu-hint">${entry.count > 0 ? entry.count.toLocaleString("en-GB") : ""}</span>`)).join("")
          : `<div class="models-popover-empty">${query ? trHtml("library.noTagMatches") : trHtml("library.noTagsYet")}</div>`;
      };
      search.addEventListener("input", draw);
      panel.addEventListener("click", (event) => {
        const target = event.target instanceof Element ? event.target : null;
        if (target?.closest("[data-popover='manage']")) {
          closePopupMenu();
          host.manage?.();
          return;
        }
        const tag = target?.closest<HTMLElement>("[data-tag]")?.dataset.tag;
        if (!tag) return;
        const top = list.scrollTop;
        host.toggle(tag);
        draw();
        list.scrollTop = top;
        Array.from(list.querySelectorAll<HTMLElement>("[data-tag]")).find((el) => el.dataset.tag === tag)?.focus({ preventScroll: true });
      });
      panel.addEventListener("keydown", (event) => {
        if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
        const items = Array.from(list.querySelectorAll<HTMLElement>("[data-tag]"));
        if (!items.length) return;
        event.preventDefault();
        const at = items.indexOf(document.activeElement as HTMLElement);
        const next = event.key === "ArrowDown" ? at + 1 : at - 1;
        if (next < 0) search.focus();
        else items[Math.min(next, items.length - 1)].focus();
      });
      draw();
    },
  });
}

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
        } else if (action === "reset") {
          host.reset();
          draw();
          panel.querySelector<HTMLElement>("button")?.focus({ preventScroll: true });
        }
      });
      panel.addEventListener("change", (event) => {
        const box = event.target instanceof HTMLInputElement && event.target.dataset.popover === "group-packs" ? event.target : null;
        if (box) host.setGroupPacks(box.checked);
      });
      draw();
    },
  });
}
