/**
 * The tag filter of every list that has one: a "Tags" button that says how many are on, and under it
 * a searchable list of the tags with how many of the list carry each. Models & IRs, the model and IR
 * picker, both preset lists, Community and the riff library all use it.
 *
 * The button is `.models-menu-btn` with a `.models-count-badge` in it (css/tones-library.css).
 */

import { htmlTag, htmlText } from "./htmlBuild.js";
import { tr, trHtml } from "./i18n.js";
import { closePopupMenu, openPopupPanel } from "./popupMenu.js";

export interface TagFilterEntry {
  tag: string;
  /** How many of the list carry it; 0 shows no number. */
  count: number;
  active: boolean;
}

/** Marks the tags that are on. One that nothing carries any more stays in the list, to be turned off. */
export function markChosenTags(known: ReadonlyArray<{ tag: string; count: number }>, chosen: readonly string[]): TagFilterEntry[] {
  const active = new Set(chosen.map((tag) => tag.toLowerCase()));
  const listed = new Set(known.map((entry) => entry.tag.toLowerCase()));
  return [
    ...chosen.filter((tag) => !listed.has(tag.toLowerCase())).map((tag) => ({ tag, count: 0, active: true })),
    ...known.map((entry) => ({ ...entry, active: active.has(entry.tag.toLowerCase()) })),
  ];
}

/** Shows on the button how many tags are on. */
export function syncTagFilterButton(button: HTMLElement | null, count: number): void {
  if (!button) return;
  button.classList.toggle("is-set", count > 0);
  const badge = button.querySelector<HTMLElement>(".models-count-badge");
  if (badge) {
    badge.hidden = count === 0;
    badge.textContent = count > 0 ? String(count) : "";
  }
}

export interface TagFilterHost {
  /** The tags to offer, and which are on. Read on each draw. */
  tags(): TagFilterEntry[];
  toggle(tag: string): void;
  /** Opens the tag manager, where the view has one. */
  manage?: () => void;
}

/** Opens the list under the button. It stays open while tags are turned on and off. */
export function openTagFilterMenu(anchor: HTMLElement, host: TagFilterHost): void {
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
