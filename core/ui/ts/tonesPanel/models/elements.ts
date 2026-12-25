/** The parts of the Models & IRs page, looked up when it is first shown. */

export interface Elements {
  panel: HTMLElement;
  rail: HTMLElement;
  sourceBtn: HTMLButtonElement;
  sourceLabel: HTMLElement;
  search: HTMLInputElement;
  kindBtn: HTMLButtonElement;
  kindLabel: HTMLElement;
  favBtn: HTMLButtonElement;
  tagsBtn: HTMLButtonElement;
  tagsCount: HTMLElement;
  sortBtn: HTMLButtonElement;
  sortLabel: HTMLElement;
  filtersBtn: HTMLButtonElement;
  filtersCount: HTMLElement;
  toolsBtn: HTMLButtonElement;
  count: HTMLElement;
  chips: HTMLElement;
  path: HTMLElement;
  upBtn: HTMLButtonElement;
  crumbs: HTMLElement;
  problems: HTMLElement;
  list: HTMLElement;
  bulk: HTMLElement;
  importInput: HTMLInputElement;
}

export function findElements(): Elements | null {
  const panel = document.getElementById("tones-tab-models");
  const byId = <T extends HTMLElement>(id: string): T | null => document.getElementById(id) as T | null;
  const found = {
    panel,
    rail: byId("models-rail"),
    sourceBtn: byId<HTMLButtonElement>("models-source"),
    sourceLabel: byId("models-source-label"),
    search: byId<HTMLInputElement>("models-search"),
    kindBtn: byId<HTMLButtonElement>("models-kind"),
    kindLabel: byId("models-kind-label"),
    favBtn: byId<HTMLButtonElement>("models-fav"),
    tagsBtn: byId<HTMLButtonElement>("models-tags"),
    tagsCount: byId("models-tags-count"),
    sortBtn: byId<HTMLButtonElement>("models-sort"),
    sortLabel: byId("models-sort-label"),
    filtersBtn: byId<HTMLButtonElement>("models-filters"),
    filtersCount: byId("models-filters-count"),
    toolsBtn: byId<HTMLButtonElement>("models-tools"),
    count: byId("models-count"),
    chips: byId("models-chips"),
    path: byId("models-path"),
    upBtn: byId<HTMLButtonElement>("models-up"),
    crumbs: byId("models-crumbs"),
    problems: byId("models-problems"),
    list: byId("models-list"),
    bulk: byId("models-bulk"),
    importInput: byId<HTMLInputElement>("models-import-input"),
  };
  return Object.values(found).every(Boolean) ? found as Elements : null;
}
