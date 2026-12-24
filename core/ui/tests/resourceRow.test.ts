/**
 * The one row for a model or an IR (resourceBrowser/resourceRow.ts): what a library entry and a
 * folder file are described as, what their ⋯ menu offers, and how the page and the slot dialog
 * (pick mode) draw them.
 */

import { describe, expect, it, vi } from "vitest";

vi.mock("../ts/bridge.js", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), postMessage: vi.fn() }));

import { renderLibraryItemDetailsPanel } from "../ts/resourceBrowser/libraryDetails.js";
import {
  countLibraryCopies, gearLabel, isRowAvailable, isRowInLibrary, renderResourceRow, resourceRowMenu, rowFromFolderFile,
  rowFromLibraryResource, rowLibraryId, type ResourceRowContext,
} from "../ts/resourceBrowser/resourceRow.js";
import { pressedPackBlend } from "../ts/resourceBrowser/packBlend.js";
import { uiState } from "../ts/state.js";
import { packEntries, renderEntry } from "../ts/tonesPanel/models/list.js";
import { bindRowEvents } from "../ts/tonesPanel/models/rowEvents.js";
import type { ModelsPageHost, PageState } from "../ts/tonesPanel/models/pageState.js";
import type { FolderListingFile } from "../ts/resourceBrowser/types.js";
import type { LibraryResource } from "../ts/types.js";

const context = (over: Partial<ResourceRowContext> = {}): ResourceRowContext => ({ isFavourite: () => false, ...over });

const entry = (over: Partial<LibraryResource> = {}): LibraryResource => ({
  id: "amp-1",
  name: "Plexi <Bright>",
  category: "amp",
  filePath: String.raw`D:\Captures\plexi.nam`,
  hash: "h1",
  tags: ["clean"],
  metadata: { provider: "local", gearMake: "tz-make", gearModel: "tz-model", creatorName: "Ann", architectureVersion: "2" },
  ...over,
} as LibraryResource);

const file = (over: Partial<FolderListingFile> = {}): FolderListingFile => ({
  name: "plexi.nam",
  path: String.raw`D:\Captures\Amps\plexi.nam`,
  resourceType: "nam",
  ...over,
});

const labels = (items: Array<{ label: string }>): string[] => items.map((item) => item.label);

function dom(html: string): HTMLElement {
  const host = document.createElement("div");
  host.innerHTML = html;
  return host;
}

describe("the row model", () => {
  it("never shows gear that was left as a placeholder", () => {
    expect(gearLabel("tz-make", "tz-model")).toBe("");
    expect(gearLabel("Unknown", "")).toBe("");
    expect(gearLabel("Marshall", "Marshall Plexi")).toBe("Marshall Plexi");
    expect(rowFromLibraryResource(entry(), "nam", context()).gear).toBe("");
    expect(rowFromFolderFile(file({ metadata: { gearMake: "my-make", gearModel: "my-model" } }), context()).gear).toBe("");
  });

  it("describes a library entry", () => {
    const copies = countLibraryCopies({ nam: [entry(), entry({ id: "amp-2" }), entry({ id: "amp-3", hash: "other" })], ir: [entry({ id: "ir-1" })] });
    const row = rowFromLibraryResource(entry(), "nam", context({
      isFavourite: (id) => id === "amp-1",
      copiesByHash: copies,
      usedKeys: new Set(["nam:amp-1"]),
      sourceOf: () => "local",
    }));
    expect(row).toMatchObject({
      key: "lib:nam:amp-1", origin: "library", libraryId: "amp-1", category: "amp", creator: "Ann", architecture: "A2",
      source: "local", copies: 2, status: "ok", inUse: true, favourite: true, builtIn: false, tags: ["clean"],
    });
    expect(rowFromLibraryResource(entry({ fileMissing: true }), "nam", context()).status).toBe("notFound");
    expect(rowFromLibraryResource(entry({ metadata: { provider: "Built-In" } }), "nam", context()).builtIn).toBe(true);
  });

  it("counts copies among the models and IRs only, whatever else the library object holds", () => {
    const library = { nam: [entry(), entry({ id: "amp-2" })], ir: [entry({ id: "ir-1" })], plugin: [entry({ id: "p" })], storage: { appDataTotalBytes: 1 }, totalCount: 4 };
    expect([...countLibraryCopies(library as never)]).toEqual([["nam:h1", 2], ["ir:h1", 1]]);
    expect(countLibraryCopies({}).size).toBe(0);
  });

  it("describes a folder file, and knows whether it is in the library", () => {
    const loose = rowFromFolderFile(file(), context());
    expect(loose).toMatchObject({ key: String.raw`file:D:\Captures\Amps\plexi.nam`, origin: "file", libraryId: "", copies: 1, status: "ok" });
    expect(isRowInLibrary(loose)).toBe(false);

    const filed = rowFromFolderFile(file({ alreadyInLibrary: true, libraryId: "amp-1", duplicateCount: 3 }), context({ isFavourite: () => true }));
    expect(filed).toMatchObject({ libraryId: "amp-1", favourite: true, copies: 3 });
    expect(isRowInLibrary(filed)).toBe(true);

    // In the library, under an id the listing did not carry: it is not offered to be added again.
    const unknownId = rowFromFolderFile(file({ alreadyInLibrary: true }), context());
    expect(isRowInLibrary(unknownId)).toBe(true);
    expect(rowLibraryId(unknownId)).toBe("");
  });

  it("reads an index entry's state", () => {
    expect(rowFromFolderFile(file({ indexStatus: "missing" }), context()).status).toBe("notFound");
    expect(rowFromFolderFile(file({ indexStatus: "missing", movedOrHasOtherCopy: true }), context()).status).toBe("moved");
    const offline = rowFromFolderFile(file({ indexStatus: "offline" }), context());
    expect(offline.status).toBe("offline");
    expect(isRowAvailable(offline)).toBe(false);
  });

  it("says where an index entry is, below the folder the listing is rooted at", () => {
    const shown = context({ showFolder: true, basePath: "D:/Captures" });
    expect(rowFromFolderFile(file(), shown)).toMatchObject({ folderLabel: "Amps", folderPath: String.raw`D:\Captures\Amps` });
    expect(rowFromFolderFile(file({ path: "D:/Captures/plexi.nam" }), shown).folderLabel).toBe("");
    expect(rowFromFolderFile(file(), context()).folderLabel).toBe("");
  });
});

describe("the ⋯ menu, which is also the right-click menu", () => {
  it("offers a library entry Edit, Show in folder, Copy path and Delete", () => {
    expect(labels(resourceRowMenu(rowFromLibraryResource(entry(), "nam", context())))).toEqual(["Edit…", "Show in folder", "Copy path", "Delete…"]);
  });

  it("offers a built-in entry no Edit and no Delete", () => {
    const builtIn = rowFromLibraryResource(entry({ metadata: { provider: "built-in" } }), "nam", context());
    expect(labels(resourceRowMenu(builtIn))).toEqual(["Show in folder", "Copy path"]);
  });

  it("does not delete what is in use", () => {
    const used = rowFromLibraryResource(entry(), "nam", context({ usedKeys: new Set(["nam:amp-1"]) }));
    expect(resourceRowMenu(used).find((item) => item.id === "delete")).toMatchObject({ disabled: true, hint: "In use" });
  });

  it("offers a folder file Add to library until it is in it", () => {
    expect(labels(resourceRowMenu(rowFromFolderFile(file(), context())))).toEqual(["Edit…", "Add to library", "Show in folder", "Copy path"]);
    expect(labels(resourceRowMenu(rowFromFolderFile(file({ alreadyInLibrary: true, libraryId: "amp-1" }), context()))))
      .toEqual(["Edit…", "Show in folder", "Copy path"]);
  });

  it("offers Remove from index only for a file that is not found, never for a drive that is not connected", () => {
    const notFound = rowFromFolderFile(file({ indexStatus: "missing", indexEntryId: "e1" }), context());
    expect(labels(resourceRowMenu(notFound))).toEqual(["Show in folder", "Copy path", "Remove from index…"]);
    expect(resourceRowMenu(notFound).find((item) => item.id === "reveal")?.disabled).toBe(true);
    const offline = rowFromFolderFile(file({ indexStatus: "offline", indexEntryId: "e1" }), context());
    expect(labels(resourceRowMenu(offline))).toEqual(["Show in folder", "Copy path"]);
    const present = rowFromFolderFile(file({ indexEntryId: "e1" }), context());
    expect(labels(resourceRowMenu(present))).not.toContain("Remove from index…");
  });
});

describe("drawing a row", () => {
  const actions = (host: HTMLElement): string[] =>
    Array.from(host.querySelectorAll<HTMLElement>(".resource-browser-item-actions [data-row-action]")).map((el) => el.dataset.rowAction ?? "");

  it("draws a library entry on the page with a tick box and the same four actions", () => {
    const row = rowFromLibraryResource(entry(), "nam", context({ copiesByHash: new Map([["nam:h1", 2]]) }));
    const host = dom(renderResourceRow(row, { mode: "page", checked: true, highlighted: true }));
    expect(actions(host)).toEqual(["listen", "favourite", "details", "menu"]);
    expect(host.querySelector<HTMLInputElement>("input.resource-row-check")?.checked).toBe(true);
    expect(host.querySelector(".resource-browser-item-row")?.classList.contains("is-kbd-focused")).toBe(true);
    expect(host.querySelector(".resource-row-name")?.textContent).toBe("Plexi <Bright>");
    expect(host.querySelector("[data-row-key]")?.getAttribute("data-row-key")).toBe("lib:nam:amp-1");
    expect(host.querySelector('[data-row-action="copies"]')?.textContent).toBe("2 copies");
    expect(host.querySelector(".resource-row-kind")?.textContent).toBe("Model · Amps");
    expect(host.querySelector("[data-filter-creator]")?.textContent).toBe("by Ann");
    expect(host.querySelector("[data-filter-tag]")?.getAttribute("data-filter-tag")).toBe("clean");
    // Nothing was written for the placeholder gear.
    expect(host.textContent).not.toContain("tz-make");
    expect(host.innerHTML).not.toContain("<Bright>");
  });

  it("draws a folder file with ＋ until it is in the library, then a quiet mark", () => {
    const loose = dom(renderResourceRow(rowFromFolderFile(file(), context()), { mode: "page" }));
    expect(actions(loose)).toEqual(["add", "listen", "favourite", "details", "menu"]);
    const filed = dom(renderResourceRow(rowFromFolderFile(file({ alreadyInLibrary: true, libraryId: "amp-1" }), context()), { mode: "page" }));
    expect(actions(filed)).toEqual(["listen", "favourite", "details", "menu"]);
    expect(filed.querySelector(".resource-row-in-library")?.textContent).toBe("✓ In library");
    expect(filed.querySelector(".resource-row-in-library")?.getAttribute("title")).not.toMatch(/click/i);
  });

  it("marks what cannot be played, and offers it no ▶", () => {
    const notFound = dom(renderResourceRow(rowFromFolderFile(file({ indexStatus: "missing" }), context()), { mode: "page" }));
    expect(notFound.querySelector(".resource-browser-item-badges")?.textContent).toBe("Not found");
    expect(actions(notFound)).toEqual(["details", "menu"]);
    expect(notFound.querySelector<HTMLInputElement>("input.resource-row-check")?.disabled).toBe(true);
    const offline = dom(renderResourceRow(rowFromFolderFile(file({ indexStatus: "offline" }), context()), { mode: "page" }));
    expect(offline.querySelector(".resource-browser-item-badges")?.textContent).toBe("Drive not connected");
    const moved = dom(renderResourceRow(rowFromFolderFile(file({ indexStatus: "missing", movedOrHasOtherCopy: true }), context()), { mode: "page" }));
    expect(moved.querySelector(".resource-browser-item-badges")?.textContent).toBe("Moved");
  });

  it("shows a subtle 'Not indexed' badge on folder files not yet in the local index", () => {
    const unindexed = dom(renderResourceRow(rowFromFolderFile(file(), context()), { mode: "page" }));
    const badgeEl = unindexed.querySelector(".resource-browser-badge");
    expect(badgeEl?.textContent).toBe("Not indexed");
    expect(badgeEl?.getAttribute("title")).toContain("Rescan folders");

    const indexed = dom(renderResourceRow(rowFromFolderFile(file({ indexEntryId: "idx:1", indexStatus: "present" }), context()), { mode: "page" }));
    expect(indexed.querySelector(".resource-browser-item-badges")).toBeNull();
  });

  it("keeps row metadata consistent and quiet across library and folder views", () => {
    const libHost = dom(renderResourceRow(
      rowFromLibraryResource(
        entry({
          name: "Marshall Plexi Driven",
          fileSizeBytes: 294_912,
          metadata: { provider: "local", gearMake: "Marshall", gearModel: "Plexi", toneType: "crunch", creatorName: "Ann", architectureVersion: "2" },
        }),
        "nam",
        context({ sourceOf: () => "local" }),
      ),
      { mode: "page" },
    ));
    const libMeta = libHost.querySelector(".resource-browser-item-meta")?.textContent ?? "";
    expect(libMeta).toContain("Model · Amps");
    expect(libMeta).toContain("by Ann");
    expect(libMeta).toContain("A2");
    expect(libMeta).toContain("crunch");
    // Gear already in the title, source label, and file size stay out of the row subtitle.
    expect(libMeta).not.toContain("Marshall Plexi");
    expect(libMeta).not.toContain("local");
    expect(libMeta).not.toContain("KB");

    const folderHost = dom(renderResourceRow(
      rowFromFolderFile(
        file({
          name: "Marshall Plexi Driven.nam",
          displayName: "Marshall Plexi Driven",
          path: String.raw`D:\opentones\Marshall\1959 Plexi\Marshall Plexi Driven.nam`,
          sizeBytes: 294_912,
          indexEntryId: "idx:1",
          indexStatus: "present",
          category: "amp",
          metadata: { gearMake: "Marshall", gearModel: "Plexi", toneType: "crunch", creatorName: "Ann", architectureVersion: "2", sampleRate: 48000 },
        }),
        context({ showFolder: true }),
      ),
      { mode: "page" },
    ));
    // Full folder path is never placed on the title line; compact leaf folder sits quietly in meta.
    expect(folderHost.querySelector(".resource-browser-item-title .resource-row-folder")).toBeNull();
    const folderBtn = folderHost.querySelector(".resource-browser-item-meta .resource-row-folder");
    expect(folderBtn?.textContent).toBe("in 1959 Plexi");
    expect(folderBtn?.getAttribute("title")).toBe(String.raw`Open D:\opentones\Marshall\1959 Plexi`);
    const folderMeta = folderHost.querySelector(".resource-browser-item-meta")?.textContent ?? "";
    expect(folderMeta).not.toContain("48000 Hz");
    expect(folderMeta).not.toContain("KB");
    expect(folderMeta).not.toContain("Marshall Plexi");
  });

  it("draws the same row in the slot dialog with no tick box, and ▶ only for the type the slot takes", () => {
    const row = rowFromLibraryResource(entry(), "nam", context());
    const pick = dom(renderResourceRow(row, { mode: "pick", selected: true, wantedType: "nam", hideKind: true }));
    expect(pick.querySelector("input.resource-row-check")).toBeNull();
    expect(actions(pick)).toEqual(["listen", "favourite", "details", "menu"]);
    expect(pick.querySelector(".resource-browser-item-select")?.getAttribute("aria-pressed")).toBe("true");
    expect(pick.querySelector(".resource-browser-item-row")?.classList.contains("is-selected")).toBe(true);
    expect(pick.querySelector(".resource-row-kind")?.textContent).toBe("Amps");
    expect(pick.querySelector("[data-resource-drag-item]")).toBeNull();

    const wrongType = dom(renderResourceRow(rowFromFolderFile(file(), context()), { mode: "pick", wantedType: "ir" }));
    expect(actions(wrongType)).toEqual(["add", "favourite", "details", "menu"]);
  });

  it("draws the details panel only under an expanded row", () => {
    const row = rowFromLibraryResource(entry(), "nam", context());
    expect(renderResourceRow(row, { mode: "page", detailsHtml: "<p id=\"d\"></p>" })).not.toContain("id=\"d\"");
    const open = dom(renderResourceRow(row, { mode: "page", expanded: true, detailsHtml: "<p id=\"d\"></p>" }));
    expect(open.querySelector("#d")).not.toBeNull();
    expect(open.querySelector('[data-row-action="details"]')?.getAttribute("aria-expanded")).toBe("true");
  });

  it("shows an in-library folder file's edited library name immediately", () => {
    const edited = entry({ id: "lib-1", name: "Renamed Plexi" });
    const row = rowFromFolderFile(
      file({ name: "old.nam", displayName: "Old Name", alreadyInLibrary: true, libraryId: "lib-1" }),
      context({ libraryEntryOf: () => edited }),
    );
    expect(row.name).toBe("Renamed Plexi");
  });

  it("expands grouped packs with indented member rows and a Details tab when pack details exist", () => {
    const first = rowFromLibraryResource(
      entry({ id: "p-1", name: "Plexi Pack - Clean", description: "Marshall pack", metadata: { toneId: "42", toneTitle: "Plexi Pack", creatorName: "Ann" } }),
      "nam",
      context(),
    );
    const second = rowFromLibraryResource(
      entry({ id: "p-2", name: "Plexi Pack - Crunch", metadata: { toneId: "42", toneTitle: "Plexi Pack", creatorName: "Ann" } }),
      "nam",
      context(),
    );
    const openModels = packEntries([first, second], () => true, false, false, () => "models");
    expect(openModels.map((item) => item.kind)).toEqual(["pack", "pack-tabs", "row", "row"]);
    expect(openModels[2].kind === "row" && openModels[2].groupMember).toBe(true);

    const openDetails = packEntries([first, second], () => true, false, false, () => "details");
    expect(openDetails.map((item) => item.kind)).toEqual(["pack", "pack-tabs", "pack-details"]);
    const html = renderEntry(openDetails[2], { selected: new Set(), highlightKey: null, expandedKey: null, detailsFor: () => "", hideCategory: false });
    expect(html).toContain("models-pack-details-entry");
    expect(html).toContain("Marshall pack");
  });

  it("offers Create blend beside a pack's tabs while its models are listed, and keeps the header's ⋯ for what is unused", () => {
    const previous = uiState.appSettings;
    const state = { selected: new Set<string>(), highlightKey: null, expandedKey: null, detailsFor: () => "", hideCategory: false };
    // Nothing else is known of these, so the tabs are there for the blend alone.
    const members = (inUse: boolean) => ["p-1", "p-2"].map((id) => rowFromLibraryResource(
      entry({ id, name: `Plexi "A" ${id}`, category: "", tags: [], inUse, metadata: { factoryArchiveKey: "Plexi" } }), "nam", context(),
    ));
    const open = (inUse: boolean, section: "models" | "details" = "models") => packEntries(members(inUse), () => true, false, false, () => section);
    try {
      uiState.appSettings = { "features.blendTools.enabled": true };
      const entries = open(false);
      expect(entries.map((item) => item.kind)).toEqual(["pack", "pack-tabs", "row", "row"]);
      const button = dom(renderEntry(entries[1], state)).querySelector(".resource-browser-pack-blend-btn")!;
      expect(button.textContent).toBe("Create blend");
      expect(pressedPackBlend(button)).toMatchObject({ modelIds: ["p-1", "p-2"] });
      for (const entry of open(false, "details")) {
        expect(dom(renderEntry(entry, state)).querySelector(".resource-browser-pack-blend-btn")).toBeNull();
      }

      const menu = (list: ReturnType<typeof open>) => dom(renderEntry(list[0], state)).querySelector<HTMLButtonElement>("[data-pack-menu]")!;
      expect(menu(entries).disabled).toBe(false);
      expect(menu(open(true)).disabled).toBe(true);

      uiState.appSettings = { "features.blendTools.enabled": false };
      expect(open(false).map((item) => item.kind)).toEqual(["pack", "row", "row"]);
    } finally {
      uiState.appSettings = previous;
    }
  });

  it("makes the In use badge clickable on the page and renders a Used by tab with Play and Edit actions", () => {
    const usedEntry = entry({
      inUse: true,
      usedBy: ["Crunch Rig", "Blend: Plexi Blend"],
      usedByCount: 4,
      usedByItems: [
        { kind: "preset", id: "p-1", name: "Crunch Rig" },
        { kind: "composite", id: "c-1", name: "Lead Stack" },
        { kind: "blend", id: "b-1", name: "Plexi Blend" },
        { kind: "globalChain", id: "", name: "Global Pre-Chain" },
      ],
    });
    const row = rowFromLibraryResource(usedEntry, "nam", context());
    const pageHost = dom(renderResourceRow(row, { mode: "page" }));
    const badgeBtn = pageHost.querySelector<HTMLButtonElement>('button[data-row-action="used-by"]');
    expect(badgeBtn?.textContent).toBe("In use");

    const pickHost = dom(renderResourceRow(row, { mode: "pick", wantedType: "nam" }));
    expect(pickHost.querySelector('button[data-row-action="used-by"]')).toBeNull();
    expect(pickHost.querySelector(".resource-browser-badge--accent")?.textContent).toBe("In use");

    // Details tab shows tab bar + jump button when activeTab is provided.
    const detailsHost = dom(renderLibraryItemDetailsPanel(usedEntry, { activeTab: "details" }));
    const tabs = Array.from(detailsHost.querySelectorAll<HTMLButtonElement>("[data-details-tab].resource-browser-details-tab"));
    expect(tabs.map((el) => el.textContent)).toEqual(["Details", "Used by (4)"]);
    expect(detailsHost.querySelector(".resource-browser-usage-jump-btn")?.textContent).toContain("View 4 items");

    // Used by tab lists interactive Play + Edit actions and marks the active preset.
    const usageHost = dom(renderLibraryItemDetailsPanel(usedEntry, { activeTab: "used-by", activePresetId: "p-1" }));
    expect(usageHost.querySelectorAll(".resource-browser-usage-row").length).toBe(4);
    expect(usageHost.querySelector('[data-use-action="play"][data-use-kind="preset"][data-use-id="p-1"]')).not.toBeNull();
    expect(usageHost.querySelector('[data-use-action="edit"][data-use-kind="preset"][data-use-id="p-1"]')).not.toBeNull();
    expect(usageHost.querySelector('[data-use-action="edit"][data-use-kind="composite"][data-use-id="c-1"]')).not.toBeNull();
    expect(usageHost.querySelector('[data-use-action="edit"][data-use-kind="blend"][data-use-id="b-1"]')).not.toBeNull();
    expect(usageHost.querySelector('[data-use-action="edit"][data-use-kind="globalChain"]')).not.toBeNull();
    expect(usageHost.textContent).toContain("Active");

    // Without activeTab (slot picker), no tab strip is drawn.
    const pickerDetails = dom(renderLibraryItemDetailsPanel(usedEntry));
    expect(pickerDetails.querySelector(".resource-browser-details-tabs")).toBeNull();
  });

  it("highlights a row in place on click so a double click toggles expanded details without detaching the row", () => {
    const first = rowFromLibraryResource(entry({ id: "amp-1", name: "First Amp" }), "nam", context());
    const second = rowFromLibraryResource(entry({ id: "amp-2", name: "Second Amp" }), "nam", context());
    const list = document.createElement("div");
    const bulk = document.createElement("div");
    list.innerHTML = renderResourceRow(first, { mode: "page" }) + renderResourceRow(second, { mode: "page" });

    const state: PageState = {
      source: { group: "library", id: "all" },
      filter: { query: "", type: "all", category: "all", creator: "", source: "all", architecture: "all", usage: "all", status: "all", tags: [], favouritesOnly: false, sort: "name", copiesOf: null },
      folderPath: "",
      selected: new Set(),
      anchorKey: null,
      highlightKey: null,
      expandedKey: null,
      expandedTab: "details",
      allMetadataKey: null,
      packSections: new Map(),
      entries: [],
      rows: [first, second],
      mode: "library",
      tagCounts: [],
      kindOptions: [],
    };
    const redrawRows = vi.fn();
    const forgetMeasurement = vi.fn();
    const host: ModelsPageHost = {
      state,
      virtualList: { indexOfKey: () => -1, scrollToIndex: vi.fn(), forgetMeasurement, queueWindowRender: vi.fn(), distanceFromEnd: () => 9999 } as never,
      draw: vi.fn(),
      redrawRows,
      reload: vi.fn(),
      setFilter: vi.fn(),
      clearFilters: vi.fn(),
      openFolder: vi.fn(),
      addFolder: vi.fn(),
      togglePack: vi.fn(),
      nextPage: vi.fn(),
    };
    if (!globalThis.CSS?.escape) {
      vi.stubGlobal("CSS", { escape: (value: string) => value.replace(/["\\]/g, "\\$&") });
    }
    bindRowEvents(list, bulk, host);

    const rowEl = list.querySelector<HTMLElement>(`[data-row-key="${first.key}"] > .resource-browser-item`)!;
    rowEl.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 1 }));
    // Highlight updates in place without redrawing innerHTML (which would break dblclick).
    expect(redrawRows).not.toHaveBeenCalled();
    expect(rowEl.classList.contains("is-kbd-focused")).toBe(true);
    expect(list.contains(rowEl)).toBe(true);

    rowEl.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 2 }));
    rowEl.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, detail: 2 }));
    expect(state.expandedKey).toBe(first.key);
    expect(redrawRows).toHaveBeenCalledTimes(1);

    // Double-clicking again collapses the details panel.
    rowEl.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, detail: 2 }));
    expect(state.expandedKey).toBeNull();
  });
});
