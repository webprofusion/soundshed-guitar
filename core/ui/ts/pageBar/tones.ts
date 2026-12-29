/** The bars over the Tones pages in a phone-sized window (bar.ts). */

import { postMessage } from "../bridge.js";
import { tr } from "../i18n.js";
import { getPresetSourceFilter } from "../presets/filter.js";
import { openToneSharingPublishPresetModal } from "../toneSharingPanel.js";
import { requestBrowseRefresh } from "../toneSharingPanel/refresh.js";
import { toneSharingState } from "../toneSharingPanel/state.js";
import {
  buttonChoices, choiceButton, closeAfter, iconButton, menuButton, moreButton, offeredButtons, openBarPanel, openChoices,
  searchField, selectChoices, type MoreItem, type PageBar, type PageBarSpec,
} from "./bar.js";

const TABS_ROW = ".tones-tabs";

const press = (selector: string) => (): void => document.querySelector<HTMLElement>(selector)?.click();
const textOf = (selector: string): string => document.querySelector(selector)?.textContent?.trim() ?? "";

/** The menu of the Tones pages, named after the one the bar is on. */
function tonesMenu(bar: PageBar, tab: string): void {
  const own = document.querySelector<HTMLElement>(`.tones-tab-btn[data-tones-tab="${tab}"]`);
  const { button } = menuButton(bar.lead, own?.textContent?.trim() || own?.getAttribute("aria-label") || "", (anchor) => {
    openChoices(anchor, tr("app.tonesSections"), buttonChoices(".tones-tab-btn"));
  }, "page-bar-page");
  // TONE3000's is its wordmark, which says whose tones these are.
  button.querySelector(".models-menu-btn-label")!.innerHTML = own?.innerHTML ?? "";
}

// ── Community Presets ──────────────────────────────────────────────────────────

function communityMenu(): MoreItem[] {
  const asList = document.querySelector('[data-tone-sharing-layout="list"]')?.getAttribute("aria-pressed") === "true";
  const items: MoreItem[] = [
    { label: tr("common.refresh"), press: () => void requestBrowseRefresh() },
    { label: tr("common.layout"), note: true, separator: true },
    { label: tr("common.cards"), radio: true, checked: !asList, press: press('[data-tone-sharing-layout="cards"]') },
    { label: tr("common.list"), radio: true, checked: asList, press: press('[data-tone-sharing-layout="list"]') },
    { label: tr("common.profile"), note: true, separator: true },
  ];
  if (toneSharingState.user) {
    items.push(
      { label: textOf("#tone-sharing-account-btn") || tr("common.signedIn"), press: press("#tone-sharing-account-btn") },
      { label: tr("common.publish"), press: () => openToneSharingPublishPresetModal() },
      { label: tr("common.createPack"), press: press("#tone-sharing-open-pack-modal") },
    );
  } else {
    items.push(
      { label: tr("common.signIn"), press: press("#tone-sharing-account-btn") },
      { label: tr("toneSharing.signInToCreatePacks"), note: true },
    );
  }
  if (offeredButtons("#tone-sharing-tone-builder").length) {
    items.push({ label: tr("app.toneBuilder"), separator: true, press: press("#tone-sharing-tone-builder") });
  }
  return items;
}

const community: PageBarSpec = {
  id: "community",
  label: tr("common.communityPresets"),
  host: "#tones-tab-community",
  watches: "#tones-tab-community .tone-sharing-browse-nav, #tone-sharing-community-search",
  fill(bar) {
    tonesMenu(bar, "community");
    const section = choiceButton(bar.lead, tr("app.toneSharingSections"), () => buttonChoices("#tones-tab-community .tone-sharing-nav-btn"));
    const input = searchField(bar, "#tone-sharing-community-search-input");
    if (input instanceof HTMLInputElement) {
      const { placeholder } = input;
      input.placeholder = tr("tones.searchCommunityPresets");
      bar.onClose(() => { input.placeholder = placeholder; });
    }
    bar.borrow("#tone-sharing-community-tags", bar.find);
    moreButton(bar.tail, communityMenu);
    return () => {
      section();
      const search = document.getElementById("tone-sharing-community-search");
      bar.find.hidden = search?.classList.contains("tone-sharing-community-search--hidden") ?? true;
    };
  },
};

// ── Your Presets ───────────────────────────────────────────────────────────────

const local: PageBarSpec = {
  id: "local",
  label: tr("common.yourPresets"),
  host: "#tones-tab-local",
  watches: "#tones-local-folders, #tones-local-source-filter, #tones-local-tags-btn, #tones-local-setlist-toggle",
  fill(bar) {
    tonesMenu(bar, "local");
    const folder = menuButton(bar.lead, tr("common.folders"), (anchor) => openBarPanel({
      anchor,
      label: tr("presets.presetFolders"),
      build(panel) {
        panel.borrow("#tones-local-folders");
        closeAfter(panel, "[data-folder-id], .preset-folder-new");
      },
    }));
    searchField(bar, "#tones-local-search");
    const filter = menuButton(bar.find, tr("common.filter"), (anchor) => openBarPanel({
      anchor,
      label: tr("common.filter"),
      build(panel) {
        panel.choices(tr("common.source"), () => buttonChoices("#tones-local-source-filter button"));
        panel.choices(tr("common.sort"), () => selectChoices("#tones-local-sort"));
        panel.borrow("#tones-local-tags-btn");
      },
    }));
    const setlist = iconButton(bar.tail, "ui-pads", tr("common.setlist"), press("#tones-local-setlist-toggle"));
    return () => {
      folder.show(textOf("#tones-local-folders .active .folder-name") || tr("common.folders"));
      const tags = Number(textOf("#tones-local-tags-btn .models-count-badge")) || 0;
      filter.show(tr("common.filter"), tags + Number(getPresetSourceFilter() !== "all"));
      setlist.setAttribute("aria-pressed", document.getElementById("tones-local-setlist-toggle")?.getAttribute("aria-pressed") ?? "false");
    };
  },
};

// ── TONE3000 ───────────────────────────────────────────────────────────────────

const MODES = ".tone3000-mode-tab";
const isMode = (mode: string): boolean => Boolean(document.getElementById(`tone3000-mode-${mode}-tab`)?.classList.contains("active"));

function tone3000Menu(): MoreItem[] {
  const items: MoreItem[] = [];
  if (!isMode("audio")) items.push({ label: tr("common.refresh"), press: press("#tone3000-refresh-btn") });
  items.push({
    label: tr("common.visitTone3000"),
    press: () => postMessage({ type: "openUrl", url: document.querySelector<HTMLAnchorElement>(".tones-tone3000-brand-link")?.getAttribute("href") ?? "" }),
  });
  const age = textOf("#tone3000-results-age");
  if (!isMode("audio") && age) items.push({ label: age, note: true });
  return items;
}

const tone3000: PageBarSpec = {
  id: "tone3000",
  label: "TONE3000",
  host: "#tones-tab-tone3000",
  watches: ".tone3000-mode-tabs, #tone3000-category-list",
  fill(bar) {
    tonesMenu(bar, "tone3000");
    const mode = choiceButton(bar.lead, tr("common.search"), () => buttonChoices(MODES));
    searchField(bar, "#tone3000-search-input");
    const filter = menuButton(bar.find, tr("common.filter"), (anchor) => openBarPanel({
      anchor,
      label: tr("common.filter"),
      build(panel) {
        // Discover shows every kind, so there no category is on; choosing one searches in it.
        panel.choices(tr("common.category"), () => buttonChoices(".tone3000-category").map((choice) => ({
          ...choice,
          shown: choice.shown && !isMode("discover"),
          press: () => {
            choice.press();
            if (isMode("discover")) press("#tone3000-search-button")();
          },
        })));
        panel.choices(tr("common.sort"), () => selectChoices("#tone3000-sort-select"));
      },
    }));
    moreButton(bar.tail, tone3000Menu);
    return () => {
      mode();
      bar.find.hidden = !isMode("discover") && !isMode("search");
      // A search is always of one kind, so the button names it.
      filter.show(isMode("search") ? textOf(".tone3000-category.active") || tr("common.filter") : tr("common.filter"));
    };
  },
};

// ── Models & IRs ───────────────────────────────────────────────────────────────

const models: PageBarSpec = {
  id: "models",
  label: tr("library.modelsIrs"),
  host: "#tones-tab-models",
  watches: "#tones-tab-models .models-collection",
  fill(bar) {
    tonesMenu(bar, "models");
    bar.borrow("#models-source", bar.lead);
    searchField(bar, "#models-search");
    bar.borrow("#models-kind", bar.find);
    bar.borrow("#models-filters", bar.find);
    bar.borrow("#models-tools", bar.tail);
    return () => {
      // What the player has made is not filtered.
      const collection = document.querySelector("#tones-tab-models .models-main")?.classList.contains("shows-collection") ?? false;
      bar.find.hidden = collection;
      bar.tail.hidden = collection;
    };
  },
};

export const TONES_BARS: readonly PageBarSpec[] = [community, local, tone3000, models].map((spec) => ({
  ...spec,
  watches: `${TABS_ROW}, ${spec.watches}`,
}));
