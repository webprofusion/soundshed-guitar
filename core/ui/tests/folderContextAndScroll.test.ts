import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ResourceBrowserModal } from "../ts/resourceBrowser.js";
import {
  clearFolderDefaultLocation,
  getFolderDefaultLocation,
  rememberFolderLocation,
  resetSessionFolderLocations,
  resolveFolderStartLocation,
  setActiveRootId,
  setFolderDefaultLocation,
  setFolderLastLocations,
  setFolderRoots,
} from "../ts/resourceBrowser/folderRoots.js";
import type { FolderListing, ResourceBrowserOptions } from "../ts/resourceBrowser/types.js";
import { uiState } from "../ts/state.js";

const markup = readFileSync(join(__dirname, "..", "ui-components", "modals", "resource-browser-modal.html"), "utf8");

const ampSlot: ResourceBrowserOptions = {
  resourceType: "nam",
  nodeId: "amp",
  tone3000CategoryFilter: "amp",
  contextKey: "nam-amp",
  initialTab: "folder",
  onSelect: () => {},
};

const cabSlot: ResourceBrowserOptions = {
  resourceType: "ir",
  nodeId: "cab",
  libraryCategoryHint: "cab",
  contextKey: "ir-cab",
  initialTab: "folder",
  onSelect: () => {},
};

const reverbSlot: ResourceBrowserOptions = {
  resourceType: "ir",
  nodeId: "verb",
  libraryCategoryHint: "reverb",
  contextKey: "ir-reverb",
  initialTab: "folder",
  onSelect: () => {},
};

function dispatchListing(listing: FolderListing): void {
  document.dispatchEvent(new CustomEvent("resource-browser:folder-listing", { detail: listing }));
}

describe("folder browser per-role default and session-last resolution", () => {
  const previousSettings = uiState.appSettings;

  beforeEach(() => {
    uiState.appSettings = {};
    resetSessionFolderLocations();
    window.IPlugSendMsg = () => {};
    setFolderRoots([
      { id: "r-amps", label: "NAM Amps", path: "D:/NAM/Amps" },
      { id: "r-cabs", label: "Cab IRs", path: "D:/IRs/Cabs" },
      { id: "r-reverbs", label: "Reverb IRs", path: "D:/IRs/Reverbs" },
    ]);
    setActiveRootId("r-amps");
  });

  afterEach(() => {
    uiState.appSettings = previousSettings;
    resetSessionFolderLocations();
    delete window.IPlugSendMsg;
  });

  it("opens to a role's configured default on a new session, then uses session-last once browsed", () => {
    setFolderDefaultLocation("nam-amp", "r-amps", "D:/NAM/Amps/HighGain");
    setFolderDefaultLocation("ir-cab", "r-cabs", "D:/IRs/Cabs/4x12");
    setFolderDefaultLocation("ir-reverb", "r-reverbs", "D:/IRs/Reverbs/Halls");
    // Even if a previous session left lastLocationByContext somewhere else:
    setFolderLastLocations({
      "ir-cab": { rootId: "r-cabs", path: "D:/IRs/Cabs/1x12" },
    });

    // Fresh session starts at each role's configured default.
    expect(resolveFolderStartLocation("nam-amp")).toEqual({
      root: { id: "r-amps", label: "NAM Amps", path: "D:/NAM/Amps" },
      path: "D:/NAM/Amps/HighGain",
    });
    expect(resolveFolderStartLocation("ir-cab")).toEqual({
      root: { id: "r-cabs", label: "Cab IRs", path: "D:/IRs/Cabs" },
      path: "D:/IRs/Cabs/4x12",
    });
    // Secondary IR slot shares the role default.
    expect(resolveFolderStartLocation("ir-cab#1")).toEqual({
      root: { id: "r-cabs", label: "Cab IRs", path: "D:/IRs/Cabs" },
      path: "D:/IRs/Cabs/4x12",
    });
    expect(resolveFolderStartLocation("ir-reverb")).toEqual({
      root: { id: "r-reverbs", label: "Reverb IRs", path: "D:/IRs/Reverbs" },
      path: "D:/IRs/Reverbs/Halls",
    });

    // Once browsed in this session, session-last wins for that role without changing its default.
    setActiveRootId("r-cabs");
    rememberFolderLocation("ir-cab", "D:/IRs/Cabs/2x12");
    expect(resolveFolderStartLocation("ir-cab").path).toBe("D:/IRs/Cabs/2x12");
    expect(getFolderDefaultLocation("ir-cab")?.path).toBe("D:/IRs/Cabs/4x12");
    // Other roles stay unaffected.
    expect(resolveFolderStartLocation("nam-amp").path).toBe("D:/NAM/Amps/HighGain");

    // A new session (resetSessionFolderLocations) opens back at the default.
    resetSessionFolderLocations();
    expect(resolveFolderStartLocation("ir-cab").path).toBe("D:/IRs/Cabs/4x12");
  });

  it("falls back to persisted lastLocationByContext when no default is set for a role", () => {
    setFolderLastLocations({
      "ir-reverb": { rootId: "r-reverbs", path: "D:/IRs/Reverbs/Plates" },
    });
    expect(resolveFolderStartLocation("ir-reverb")).toEqual({
      root: { id: "r-reverbs", label: "Reverb IRs", path: "D:/IRs/Reverbs" },
      path: "D:/IRs/Reverbs/Plates",
    });

    clearFolderDefaultLocation("ir-reverb");
    expect(resolveFolderStartLocation("ir-reverb").path).toBe("D:/IRs/Reverbs/Plates");
  });
});

describe("folder tab default controls and scroll restoration", () => {
  const previousSettings = uiState.appSettings;
  let sentMessages: Array<Record<string, unknown>> = [];

  beforeEach(() => {
    document.body.innerHTML = markup;
    uiState.appSettings = {};
    resetSessionFolderLocations();
    sentMessages = [];
    window.IPlugSendMsg = (raw: string) => {
      try {
        sentMessages.push(JSON.parse(raw) as Record<string, unknown>);
      } catch {
        // ignore non-JSON
      }
    };
    vi.stubGlobal("CSS", { escape: (value: string) => value.replace(/["\\]/g, "\\$&") });
    setFolderRoots([
      { id: "r-amps", label: "NAM Amps", path: "D:/NAM/Amps" },
      { id: "r-cabs", label: "Cab IRs", path: "D:/IRs/Cabs" },
    ]);
    setActiveRootId("r-amps");
  });

  afterEach(async () => {
    await new Promise((resolve) => requestAnimationFrame(resolve));
    uiState.appSettings = previousSettings;
    resetSessionFolderLocations();
    delete window.IPlugSendMsg;
    vi.unstubAllGlobals();
    document.body.innerHTML = "";
  });

  it("sets, clears, and jumps to per-role default folders from the folder breadcrumb", () => {
    const browser = new ResourceBrowserModal();
    browser.open(cabSlot);

    // Switch to Cab root in the consolidated rail and navigate to a subfolder, then mark it as default for Cab IRs.
    const cabRootBtn = document.querySelector<HTMLButtonElement>('#resource-browser-rail [data-source="folders:root:r-cabs"]')!;
    cabRootBtn.click();

    dispatchListing({
      path: "D:/IRs/Cabs/Mesa",
      parent: "D:/IRs/Cabs",
      name: "Mesa",
      dirs: [],
      files: [],
    });

    const setDefaultBtn = document.getElementById("resource-browser-folder-set-default") as HTMLButtonElement;
    const goDefaultBtn = document.getElementById("resource-browser-folder-go-default") as HTMLButtonElement;
    expect(setDefaultBtn.getAttribute("aria-pressed")).toBe("false");
    expect(goDefaultBtn.hidden).toBe(true);

    setDefaultBtn.click();
    expect(setDefaultBtn.getAttribute("aria-pressed")).toBe("true");
    expect(getFolderDefaultLocation("ir-cab")).toEqual({ rootId: "r-cabs", path: "D:/IRs/Cabs/Mesa" });
    expect(goDefaultBtn.hidden).toBe(true);

    // Navigate away: Go to Default appears and jumps straight back.
    dispatchListing({
      path: "D:/IRs/Cabs/Marshall",
      parent: "D:/IRs/Cabs",
      name: "Marshall",
      dirs: [],
      files: [],
    });
    expect(setDefaultBtn.getAttribute("aria-pressed")).toBe("false");
    expect(goDefaultBtn.hidden).toBe(false);

    sentMessages = [];
    goDefaultBtn.click();
    expect(sentMessages).toContainEqual({ type: "listResourceFolder", path: "D:/IRs/Cabs/Mesa" });

    // Switching to Amp picker does not inherit Cab's default.
    document.getElementById("resource-browser-cancel")!.click();
    browser.open(ampSlot);
    expect(getFolderDefaultLocation("nam-amp")).toBeNull();
    expect(goDefaultBtn.hidden).toBe(true);
    document.getElementById("resource-browser-cancel")!.click();

    // Opening Reverb picker also has its own independent default state.
    browser.open(reverbSlot);
    expect(getFolderDefaultLocation("ir-reverb")).toBeNull();
    document.getElementById("resource-browser-cancel")!.click();
  });

  it("restores scroll position and highlights the exited subfolder when navigating Up", () => {
    const browser = new ResourceBrowserModal();
    browser.open(cabSlot);
    document.querySelector<HTMLButtonElement>('#resource-browser-rail [data-source="folders:root:r-cabs"]')!.click();

    const manyDirs = Array.from({ length: 60 }, (_, index) => ({
      name: `Brand ${String(index + 1).padStart(2, "0")}`,
      path: `D:/IRs/Cabs/Brand ${String(index + 1).padStart(2, "0")}`,
    }));

    dispatchListing({
      path: "D:/IRs/Cabs",
      parent: "D:/IRs",
      name: "Cabs",
      dirs: manyDirs,
      files: [],
    });

    const listEl = document.getElementById("resource-browser-library-list") as HTMLElement;
    // Simulate scrolling down to row ~25 (25 * 38px = 950px) and clicking Brand 26.
    listEl.scrollTop = 950;
    listEl.dispatchEvent(new Event("scroll"));
    // Trigger virtual window render at scrolled offset so Brand 26 is in the DOM.
    browser.libraryView.draw(false);

    const targetDir = listEl.querySelector('[data-kind="dir"][data-path="D:/IRs/Cabs/Brand 26"]') as HTMLElement | null;
    expect(targetDir).not.toBeNull();
    targetDir!.click();

    // Entering subfolder starts at top.
    dispatchListing({
      path: "D:/IRs/Cabs/Brand 26",
      parent: "D:/IRs/Cabs",
      name: "Brand 26",
      dirs: [],
      files: [{ name: "v30.wav", path: "D:/IRs/Cabs/Brand 26/v30.wav", resourceType: "ir" }],
    });
    expect(listEl.scrollTop).toBe(0);

    // Clicking Up restores the parent folder's saved scroll offset and marks Brand 26 as last visited.
    const upBtn = document.getElementById("resource-browser-folder-up") as HTMLButtonElement;
    upBtn.click();
    dispatchListing({
      path: "D:/IRs/Cabs",
      parent: "D:/IRs",
      name: "Cabs",
      dirs: manyDirs,
      files: [],
    });

    expect(listEl.scrollTop).toBe(950);
    const revisitedDir = listEl.querySelector('[data-kind="dir"][data-path="D:/IRs/Cabs/Brand 26"]');
    expect(revisitedDir?.classList.contains("is-last-visited")).toBe(true);
  });
});
