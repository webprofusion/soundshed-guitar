import { BLEND_EDITOR_OPEN_EVENT, type BlendEditorOpenDetail } from "../ts/blendUtils.js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ResourceBrowserModal } from "../ts/resourceBrowser.js";
import { formatTone3000Architecture } from "../ts/resourceBrowser/tone3000Rows.js";
import { uiState } from "../ts/state.js";
import { clearTone3000ResultsCache } from "../ts/tone3000BrowserCache.js";
import { readPagePart } from "./pageParts";

const markup = readPagePart("modals/resource-browser-modal.html");
const json = (body: unknown, status = 200): Response => new Response(JSON.stringify(body), { status });

describe("Tone 3000 resource browser usability and consistency", () => {
  const previousLibrary = uiState.resourceLibrary;
  const previousSettings = uiState.appSettings;
  const previousSession = uiState.tone3000Session;
  let browser: ResourceBrowserModal;
  let fetchMock: ReturnType<typeof vi.fn<typeof fetch>>;

  beforeEach(() => {
    clearTone3000ResultsCache();
    localStorage.clear();
    document.body.innerHTML = markup;
    uiState.resourceLibrary = { nam: [], ir: [] };
    uiState.appSettings = {
      "features.tone3000.enabled": true,
      "tone3000.useSoundshedToneSearchApi": true,
    };
    window.IPlugSendMsg = () => {};
    vi.stubGlobal("CSS", { escape: (value: string) => value.replace(/["\\]/g, "\\$&") });
    if (!("scrollIntoView" in Element.prototype)) {
      Element.prototype.scrollIntoView = () => {};
    }
    fetchMock = vi.fn<typeof fetch>(async () => json({
      data: [{ id: 10, title: "Super Reverb", gear: "amp", platform: "nam", models_count: 1, downloads_count: 1200 }],
      page: 1,
      total: 1,
      total_pages: 1,
    }));
    vi.stubGlobal("fetch", fetchMock);
    browser = new ResourceBrowserModal();
  });

  afterEach(async () => {
    browser.close();
    await new Promise((resolve) => requestAnimationFrame(resolve));
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    delete window.IPlugSendMsg;
    uiState.resourceLibrary = previousLibrary;
    uiState.appSettings = previousSettings;
    uiState.tone3000Session = previousSession;
    document.body.innerHTML = "";
  });

  it("uses Browse | Favourites instead of duplicate Search buttons and shows Powered by TONE3000 only on the Tone 3000 tab", () => {
    browser.open({ resourceType: "nam", nodeId: "amp", onSelect: () => {} });

    const tabBtn = document.querySelector<HTMLButtonElement>("[data-tab='tone3000']")!;
    const brand = document.getElementById("resource-browser-tone3000-brand")!;
    const modeBrowse = document.getElementById("resource-browser-tone3000-mode-search-tab")!;
    const modeFavs = document.getElementById("resource-browser-tone3000-mode-favorites-tab")!;
    const searchBtn = document.getElementById("resource-browser-tone3000-search-btn")!;

    expect(tabBtn.textContent?.trim()).toBe("Tone 3000");
    expect(brand.hasAttribute("hidden")).toBe(true);
    expect(modeBrowse.textContent?.trim()).toBe("Browse");
    expect(modeFavs.textContent?.trim()).toBe("Favourites");
    expect(searchBtn.textContent?.trim()).toBe("Search");

    tabBtn.click();
    expect(brand.hasAttribute("hidden")).toBe(false);

    document.querySelector<HTMLButtonElement>("[data-tab='library']")!.click();
    expect(brand.hasAttribute("hidden")).toBe(true);
  });

  it("reuses cached results on Search and fetches fresh results with Refresh", async () => {
    browser.open({ resourceType: "nam", nodeId: "amp", onSelect: () => {} });
    document.querySelector<HTMLButtonElement>("[data-tab='tone3000']")!.click();

    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    const age = document.getElementById("resource-browser-tone3000-results-age")!;
    expect(age.textContent).toContain("Updated ");

    // Clicking Search with unchanged criteria reuses the fresh cache.
    document.getElementById("resource-browser-tone3000-search-btn")!.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(fetchMock).toHaveBeenCalledTimes(1);

    // Clicking Refresh forces a fresh fetch.
    document.getElementById("resource-browser-tone3000-refresh")!.click();
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));
  });

  it("keeps Refresh reachable when the result list is empty", async () => {
    fetchMock.mockResolvedValueOnce(json({ data: [], page: 1, total: 0, total_pages: 1 }));
    browser.open({ resourceType: "nam", nodeId: "amp", onSelect: () => {} });
    document.querySelector<HTMLButtonElement>("[data-tab='tone3000']")!.click();

    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    const pagination = document.getElementById("resource-browser-tone3000-pagination")!;
    const nav = document.getElementById("resource-browser-tone3000-pagination-nav")!;
    const refreshBtn = document.getElementById("resource-browser-tone3000-refresh") as HTMLButtonElement;

    expect(pagination.hasAttribute("hidden")).toBe(false);
    expect(nav.hasAttribute("hidden")).toBe(true);
    expect(refreshBtn.disabled).toBe(false);
  });

  it("formats model architecture badges cleanly", () => {
    expect(formatTone3000Architecture("2")).toBe("A2");
    expect(formatTone3000Architecture("1")).toBe("A1");
    expect(formatTone3000Architecture("custom")).toBe("Custom");
    expect(formatTone3000Architecture("A2")).toBe("A2");
    expect(formatTone3000Architecture(null)).toBe("");
  });

  it("looks up a selected local model by content hash on the Tone 3000 tab and shows its tone collection", async () => {
    const hash = `nam-content-v1:${"a".repeat(64)}`;
    uiState.resourceLibrary = {
      nam: [{
        id: "local-1",
        name: "My Imported Amp",
        filePath: "C:\\NAM\\amp.nam",
        metadata: { provider: "local", contentHash: hash, architectureVersion: "2" },
      }],
      ir: [],
    };
    fetchMock.mockImplementation(async (input) => {
      const url = new URL(String(input));
      if (url.pathname.endsWith("/models/lookup")) {
        return json({ data: [{ id: 501, tone_id: 77, name: "Clean", model_url: "https://x/501.nam", architecture_version: "2" }] });
      }
      if (url.pathname.endsWith("/tones/77")) {
        return json({ id: 77, title: "Deluxe Pack", gear: "amp", platform: "nam", user: { username: "creator" } });
      }
      if (url.pathname.endsWith("/models")) {
        return json({
          data: [
            { id: 501, tone_id: 77, name: "Clean", model_url: "https://x/501.nam", architecture_version: "2" },
            { id: 502, tone_id: 77, name: "Crunch", model_url: "https://x/502.nam", architecture_version: "2" },
            { id: 503, tone_id: 77, name: "Lead", model_url: "https://x/503.nam", architecture_version: "2" },
          ],
          total_pages: 1,
        });
      }
      return json({ data: [], total_pages: 1 });
    });

    browser.open({ resourceType: "nam", currentId: "local-1", nodeId: "amp", onSelect: () => {} });
    // Local model starts on Library; switching to Tone 3000 looks up its metadata by content hash.
    expect(document.querySelector(".resource-browser-tab-btn.active")?.getAttribute("data-tab")).toBe("library");
    document.querySelector<HTMLButtonElement>("[data-tab='tone3000']")!.click();

    const list = document.getElementById("resource-browser-tone3000-list")!;
    await vi.waitFor(() => expect(list.querySelectorAll(".resource-browser-model")).toHaveLength(3));
    expect(list.textContent).toContain("Deluxe Pack");
    expect(list.textContent).toContain("Crunch");
    expect(list.textContent).toContain("Lead");
    expect(uiState.resourceLibrary.nam[0].metadata?.toneId).toBe("77");
  });

  it("widens to Any Architecture when an architecture-filtered source tone only shows the single imported model", async () => {
    uiState.resourceLibrary = {
      nam: [{
        id: "tone3000:601",
        name: "Mix Pack - A2",
        filePath: "C:\\NAM\\mix.nam",
        metadata: { provider: "tone3000", toneId: "88", toneTitle: "Mix Pack", modelId: "601", architectureVersion: "2" },
      }],
      ir: [],
    };
    fetchMock.mockImplementation(async (input) => {
      const url = new URL(String(input));
      if (url.pathname.endsWith("/models") && url.searchParams.get("architecture") === "2") {
        return json({
          data: [{ id: 601, tone_id: 88, name: "Clean A2", model_url: "https://x/601.nam", architecture_version: "2" }],
          total_pages: 1,
        });
      }
      if (url.pathname.endsWith("/models") && !url.searchParams.has("architecture")) {
        return json({
          data: [
            { id: 601, tone_id: 88, name: "Clean A2", model_url: "https://x/601.nam", architecture_version: "2" },
            { id: 602, tone_id: 88, name: "Crunch A1", model_url: "https://x/602.nam", architecture_version: "1" },
            { id: 603, tone_id: 88, name: "Lead A1", model_url: "https://x/603.nam", architecture_version: "1" },
          ],
          total_pages: 1,
        });
      }
      return json({ data: [], total_pages: 1 });
    });

    browser.open({ resourceType: "nam", currentId: "tone3000:601", nodeId: "amp", onSelect: () => {} });
    const list = document.getElementById("resource-browser-tone3000-list")!;
    await vi.waitFor(() => expect(list.querySelectorAll(".resource-browser-model")).toHaveLength(3));
    expect(document.querySelector<HTMLSelectElement>("#resource-browser-tone3000-architecture")!.value).toBe("all");
    expect(list.textContent).toContain("Crunch A1");
  });

  it("recovers a stale toneId via content hash lookup instead of falling back to Library", async () => {
    const hash = `nam-content-v1:${"b".repeat(64)}`;
    uiState.resourceLibrary = {
      nam: [{
        id: "tone3000:701",
        name: "Moved Pack - Clean",
        filePath: "C:\\NAM\\moved.nam",
        metadata: { provider: "tone3000", toneId: "999", toneTitle: "Old Pack", modelId: "701", contentHash: hash },
      }],
      ir: [],
    };
    fetchMock.mockImplementation(async (input) => {
      const url = new URL(String(input));
      if (url.pathname.endsWith("/models") && url.searchParams.get("tone_id") === "999") {
        return json({}, 404);
      }
      if (url.pathname.endsWith("/models/lookup")) {
        return json({ data: [{ id: 702, tone_id: 1000, name: "Clean", model_url: "https://x/702.nam" }] });
      }
      if (url.pathname.endsWith("/tones/1000")) {
        return json({ id: 1000, title: "Relocated Pack", gear: "amp", platform: "nam" });
      }
      if (url.pathname.endsWith("/models") && url.searchParams.get("tone_id") === "1000") {
        return json({
          data: [
            { id: 702, tone_id: 1000, name: "Clean", model_url: "https://x/702.nam" },
            { id: 703, tone_id: 1000, name: "Dirty", model_url: "https://x/703.nam" },
          ],
          total_pages: 1,
        });
      }
      return json({ data: [], total_pages: 1 });
    });

    browser.open({ resourceType: "nam", currentId: "tone3000:701", nodeId: "amp", onSelect: () => {} });
    const list = document.getElementById("resource-browser-tone3000-list")!;
    await vi.waitFor(() => expect(list.querySelectorAll(".resource-browser-model")).toHaveLength(2));
    expect(document.querySelector(".resource-browser-tab-btn.active")?.getAttribute("data-tab")).toBe("tone3000");
    expect(list.textContent).toContain("Relocated Pack");
    expect(list.textContent).toContain("Dirty");
  });

  it("shows thumbnails only at the group level in Resource Library and provides Models/Details tabs", () => {
    const meta = {
      provider: "tone3000",
      toneId: "44209",
      toneTitle: "Marshall JCM800 Pack",
      authorUsername: "2dor",
      imageUrl: "https://www.tone3000.com/jcm.png",
    };
    uiState.resourceLibrary = {
      nam: [
        { id: "m1", name: "Marshall JCM800 Pack - Blend 1", description: "Pack description", filePath: "C:\\NAM\\1.nam", metadata: { ...meta, modelId: "1" } },
        { id: "m2", name: "Marshall JCM800 Pack - Blend 2", description: "Pack description", filePath: "C:\\NAM\\2.nam", metadata: { ...meta, modelId: "2" } },
        { id: "solo", name: "Standalone Amp", filePath: "C:\\NAM\\solo.nam", metadata: { provider: "local" } },
      ],
      ir: [],
    };
    browser.open({ resourceType: "nam", nodeId: "amp", onSelect: () => {} });
    const libList = document.getElementById("resource-browser-library-list")!;

    // Open the pack group.
    libList.querySelector<HTMLElement>('.resource-browser-pack-header[data-pack-key="tone:44209"]')!.click();

    // Group header has a thumbnail slot; grouped child rows do NOT; standalone row still DOES.
    const packHeader = libList.querySelector('.resource-browser-pack-header[data-pack-key="tone:44209"]')!;
    expect(packHeader.querySelector(".resource-browser-item-thumb")).not.toBeNull();
    const packChildRows = libList.querySelectorAll(".resource-browser-pack-items .resource-browser-item-row");
    expect(packChildRows).toHaveLength(2);
    packChildRows.forEach((row) => {
      expect(row.querySelector(".resource-browser-item-thumb")).toBeNull();
    });
    const soloRow = libList.querySelector('.resource-browser-item-row[data-resource-id="solo"]')!;
    expect(soloRow.querySelector(".resource-browser-item-thumb")).not.toBeNull();

    // Switch the group to Details tab.
    libList.querySelector<HTMLButtonElement>('[data-pack-key="tone:44209"][data-pack-section="details"]')!.click();
    const detailsPanel = libList.querySelector(".resource-browser-pack-details-panel")!;
    expect(detailsPanel).not.toBeNull();
    expect(detailsPanel.textContent).toContain("Pack description");
    expect(detailsPanel.textContent).toContain("Open on Tone3000");
  });

  it("makes a blend of a Library group from its Details, closing the picker first", () => {
    const settings = uiState.appSettings;
    uiState.appSettings = { ...settings, "features.blendTools.enabled": true };
    uiState.resourceLibrary = {
      nam: ["m1", "m2"].map((id) => ({ id, name: `Pack - ${id}`, filePath: `C:\\NAM\\${id}.nam`, metadata: { toneId: "7", toneTitle: "Pack" } })),
      ir: [],
    };
    const opened: BlendEditorOpenDetail[] = [];
    const listen = (event: Event): void => { opened.push((event as CustomEvent<BlendEditorOpenDetail>).detail); };
    document.addEventListener(BLEND_EDITOR_OPEN_EVENT, listen);
    const showDetails = (): HTMLElement => {
      const list = document.getElementById("resource-browser-library-list")!;
      const header = list.querySelector<HTMLElement>('.resource-browser-pack-header[data-pack-key="tone:7"]')!;
      if (header.getAttribute("aria-expanded") !== "true") header.click();
      list.querySelector<HTMLElement>('[data-pack-key="tone:7"][data-pack-section="details"]')!.click();
      return list;
    };
    try {
      browser.open({ resourceType: "nam", nodeId: "amp", onSelect: () => {}, onImportMany: () => {} });
      expect(showDetails().querySelector(".resource-browser-details-blend-btn")).toBeNull();
      browser.close();

      browser.open({ resourceType: "nam", nodeId: "amp", onSelect: () => {} });
      showDetails().querySelector<HTMLElement>(".resource-browser-details-blend-btn")!.click();
      expect(opened.map((detail) => [detail.blend.name, detail.blend.models])).toEqual([["Pack", ["m1", "m2"]]]);
      expect(document.getElementById("resource-browser-modal")!.style.display).toBe("none");
    } finally {
      document.removeEventListener(BLEND_EDITOR_OPEN_EVENT, listen);
      uiState.appSettings = settings;
    }
  });
});
