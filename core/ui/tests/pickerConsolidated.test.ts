import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";

const postMessageMock = vi.fn();

vi.mock("../ts/bridge.js", () => ({
  postMessage: (...args: unknown[]) => postMessageMock(...args),
  setAppSetting: vi.fn(),
}));

vi.mock("../ts/notifications.js", () => ({
  showNotification: vi.fn(),
  showError: vi.fn(),
}));

import { ResourceBrowserModal } from "../ts/resourceBrowser.js";
import { applyLocalIndexStatus, aggregatedFacets } from "../ts/resourceBrowser/localIndexStore.js";
import { pickerKindOptions, pickerTagCounts } from "../ts/resourceBrowser/pickerLibraryModel.js";
import { FOLDER_ROOTS_SETTING } from "../ts/resourceBrowser/settings.js";
import { uiState } from "../ts/state.js";

const MODAL_HTML = readFileSync(
  resolve(process.cwd(), "ui-components/modals/resource-browser-modal.html"),
  "utf8",
);

function mountModal(): void {
  document.body.innerHTML = MODAL_HTML;
  const list = document.getElementById("resource-browser-library-list");
  if (list) {
    Object.defineProperty(list, "clientHeight", { value: 480, configurable: true });
    Object.defineProperty(list, "scrollHeight", { value: 480, configurable: true });
  }
}

describe("Consolidated Effect Resource Picker & aggregated facets", () => {
  beforeEach(() => {
    mountModal();
    postMessageMock.mockClear();
    uiState.appSettings = {
      [FOLDER_ROOTS_SETTING]: [
        { id: "root-cabs", path: "D:/IRs/Cabs", label: "Cabs" },
      ],
    };
    uiState.resourceLibrary = {
      nam: [
        {
          id: "amp-1",
          name: "Twin Clean",
          category: "amp",
          tags: ["clean", "fender"],
          filePath: "D:/Models/TwinClean.nam",
        },
        {
          id: "pedal-1",
          name: "Tube Screamer",
          category: "pedal",
          tags: ["drive"],
          filePath: "D:/Models/TS.nam",
        },
      ],
      ir: [
        {
          id: "cab-1",
          name: "Greenback 4x12",
          category: "cab",
          tags: ["marshall", "v30"],
          filePath: "D:/IRs/Cabs/Greenback.wav",
        },
      ],
    };
    applyLocalIndexStatus({
      running: false,
      stats: { totalEntries: 2, presentLocations: 2, offlineLocations: 0, missingLocations: 0 },
      roots: [{ id: "root-cabs", path: "D:/IRs/Cabs", label: "Cabs" }],
      facets: {
        categories: [
          { resourceType: "nam", category: "amp", count: 5 },
          { resourceType: "nam", category: "pedal", count: 3 },
          { resourceType: "ir", category: "cab", count: 12 },
          { resourceType: "ir", category: "reverb", count: 4 },
        ],
        tagCounts: [
          ["clean", 6],
          ["folder-only-tag", 4],
          ["v30", 9],
        ],
        namTagCounts: [
          ["clean", 6],
          ["folder-only-tag", 4],
        ],
        irTagCounts: [
          ["v30", 9],
          ["room", 2],
        ],
      },
    });
  });

  it("exposes the same aggregated kind and tag facets across Library and Folders", () => {
    const facets = aggregatedFacets();
    expect(facets.categories).toHaveLength(4);
    expect(facets.tagCounts.map((t) => t.tag)).toContain("folder-only-tag");

    const namKinds = pickerKindOptions("nam");
    expect(namKinds.map((k) => `${k.category}:${k.count}`)).toEqual([
      "all:8",
      "amp:5",
      "pedal:3",
    ]);
    expect(pickerTagCounts("nam").map((t) => `${t.tag}:${t.count}`)).toEqual([
      "clean:6",
      "folder-only-tag:4",
    ]);

    const irKinds = pickerKindOptions("ir");
    expect(irKinds.map((k) => `${k.category}:${k.count}`)).toEqual([
      "all:16",
      "cab:12",
      "reverb:4",
    ]);
    expect(pickerTagCounts("ir").map((t) => `${t.tag}:${t.count}`)).toEqual([
      "v30:9",
      "room:2",
    ]);
  });

  it("renders a consolidated Library tab with Folders mode in the rail and no separate Folder tab", async () => {
    const modal = new ResourceBrowserModal();
    modal.open({
      resourceType: "ir",
      nodeId: "cab-node",
      libraryCategoryHint: "cab",
      contextKey: "ir-cab",
      currentResourceId: "cab-1",
      onSelect: () => {},
    });

    const tabs = [...document.querySelectorAll<HTMLElement>(".resource-browser-tab-btn[data-tab]")].map(
      (el) => el.dataset.tab,
    );
    expect(tabs).toEqual(["library", "tone3000"]);

    const rail = document.getElementById("resource-browser-rail")!;
    expect(rail.querySelector('[data-source="all"]')).not.toBeNull();
    expect(rail.querySelector('[data-source="all"]')?.textContent).toContain("16");
    expect(rail.querySelector('[data-source="library:all"]')).not.toBeNull();
    expect(rail.querySelector('[data-source="library:favourites"]')).not.toBeNull();
    expect(rail.querySelector('[data-source="folders:all"]')).not.toBeNull();
    expect(rail.querySelector('[data-source="folders:root:root-cabs"]')).not.toBeNull();

    // Category button initializes from the cab_ir slot hint while in Library mode.
    const kindBtn = document.getElementById("resource-browser-kind")!;
    expect(kindBtn.dataset.category).toBe("cab");
    expect(document.getElementById("resource-browser-kind-label")!.textContent).toBe("Cabs");

    // Switching to All folders clears the implicit slot hint so uncategorized folder files appear.
    postMessageMock.mockClear();
    rail.querySelector<HTMLElement>('[data-source="folders:all"]')!.click();
    const indexCall = postMessageMock.mock.calls.find(
      (call) => (call[0] as { type?: string })?.type === "queryLocalIndex",
    );
    expect(indexCall).toBeDefined();
    expect(indexCall![0]).toMatchObject({
      type: "queryLocalIndex",
      resourceType: "ir",
    });
    expect((indexCall![0] as { category?: string }).category).toBeUndefined();

    // Switching to a specific folder root lists its directory (subfolders + files).
    postMessageMock.mockClear();
    rail.querySelector<HTMLElement>('[data-source="folders:root:root-cabs"]')!.click();
    const dirCall = postMessageMock.mock.calls.find(
      (call) => (call[0] as { type?: string })?.type === "listResourceFolder",
    );
    expect(dirCall).toBeDefined();
    expect(dirCall![0]).toMatchObject({
      type: "listResourceFolder",
      path: "D:/IRs/Cabs",
    });

    // Explicitly choosing a category while in a folder root queries the index with that category.
    postMessageMock.mockClear();
    kindBtn.click();
    const cabMenuItem = [...document.querySelectorAll<HTMLElement>(".popup-menu-item")].find((el) =>
      el.textContent?.includes("Cabs"),
    );
    expect(cabMenuItem).toBeDefined();
    cabMenuItem!.click();
    await Promise.resolve();
    const catIndexCall = postMessageMock.mock.calls.find(
      (call) => (call[0] as { type?: string })?.type === "queryLocalIndex",
    );
    expect(catIndexCall).toBeDefined();
    expect(catIndexCall![0]).toMatchObject({
      type: "queryLocalIndex",
      resourceType: "ir",
      folderPath: "D:/IRs/Cabs",
      category: "cab",
    });
    modal.close();
  });

  it("supports top-level All source searching both Library and Indexed Folders without duplicates", () => {
    const modal = new ResourceBrowserModal();
    modal.open({
      resourceType: "ir",
      nodeId: "cab-node",
      libraryCategoryHint: "cab",
      contextKey: "ir-cab",
      currentResourceId: "cab-1",
      onSelect: () => {},
    });

    const rail = document.getElementById("resource-browser-rail")!;
    postMessageMock.mockClear();
    rail.querySelector<HTMLElement>('[data-source="all"]')!.click();

    const indexCall = postMessageMock.mock.calls.find(
      (call) => (call[0] as { type?: string })?.type === "queryLocalIndex",
    );
    expect(indexCall).toBeDefined();
    const req = indexCall![0] as { requestId: string; resourceType: string; library: string; category?: string };
    expect(req).toMatchObject({
      type: "queryLocalIndex",
      resourceType: "ir",
      library: "notIn",
    });
    expect(req.category).toBeUndefined();

    // Deliver indexed folder results containing one unimported file and one duplicate of cab-1.
    document.dispatchEvent(new CustomEvent("resource-browser:local-index-results", {
      detail: {
        requestId: req.requestId,
        total: 2,
        offset: 0,
        hasMore: false,
        files: [
          {
            name: "AlnicoBlue.wav",
            displayName: "Alnico Blue 2x12",
            path: "D:/IRs/Cabs/AlnicoBlue.wav",
            resourceType: "ir",
            indexStatus: "present",
          },
          {
            name: "Greenback.wav",
            displayName: "Greenback 4x12",
            path: "D:/IRs/Cabs/Greenback.wav",
            resourceType: "ir",
            indexStatus: "present",
          },
        ],
      },
    }));

    const list = document.getElementById("resource-browser-library-list")!;
    const names = [...list.querySelectorAll<HTMLElement>(".resource-row-name")].map((el) => el.textContent);
    expect(names).toEqual(["Alnico Blue 2x12", "Greenback 4x12"]);
    // One library row and one folder file row rendered together.
    expect(list.querySelectorAll('[data-source="library"]').length).toBe(1);
    expect(list.querySelectorAll('[data-kind="file"]').length).toBe(1);

    // When the indexer picks up a new file (stats count changes without needing a full rescan click),
    // the open picker in All mode must re-query the index rather than only redrawing stale results.
    postMessageMock.mockClear();
    applyLocalIndexStatus({
      type: "localIndexStatus",
      running: false,
      stats: { totalEntries: 3, presentLocations: 3, offlineLocations: 0, missingLocations: 0 },
    });
    const refreshCall = postMessageMock.mock.calls.find(
      (call) => (call[0] as { type?: string })?.type === "queryLocalIndex",
    );
    expect(refreshCall).toBeDefined();
    expect(refreshCall![0]).toMatchObject({
      type: "queryLocalIndex",
      resourceType: "ir",
      library: "notIn",
    });
    modal.close();
  });
});
