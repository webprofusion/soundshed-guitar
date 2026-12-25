/** @vitest-environment jsdom */

import { beforeEach, describe, expect, it, vi } from "vitest";
import { EffectGuids } from "../ts/effectGuids.js";
import { EffectTypeRegistry } from "../ts/presetV2.js";
import { uiState } from "../ts/state.js";
import type { Preset, SignalGraph } from "../ts/types.js";
import { readPagePart } from "./pageParts";

const modalHtml = readPagePart("modals/preset-details-modal.html");

function buildSampleGraph(bypassDelay = false): SignalGraph {
  return {
    nodes: [
      { id: "n-gate", type: EffectGuids.kDynamicsGate, displayName: "Noise Gate", category: "dynamics", params: {}, bypassed: false },
      { id: "n-amp", type: EffectGuids.kAmpNamOptimized, displayName: "NAM", category: "amp", params: {}, resources: [{ resourceType: "nam", resourceId: "res-nam-1" }] },
      { id: "n-delay", type: EffectGuids.kDelayTape, displayName: "Tape Delay", category: "delay", params: {}, bypassed: bypassDelay },
    ],
    edges: [
      { from: "__input__", to: "n-gate" },
      { from: "n-gate", to: "n-amp" },
      { from: "n-amp", to: "n-delay" },
      { from: "n-delay", to: "__output__" },
    ],
  };
}

describe("Preset Details modal", () => {
  beforeEach(() => {
    document.body.innerHTML = modalHtml;
    uiState.presets = [];
    uiState.presetCache.clear();
    uiState.presetFolders = [];
    uiState.activePresetId = null;
    uiState.blendLibrary = [];
    uiState.resourceLibrary = {
      nam: [{ id: "res-nam-1", name: "JCM800 Crunch", filePath: "jcm800.nam", fileMissing: false }],
      ir: [],
    };

    EffectTypeRegistry.register(EffectGuids.kDynamicsGate, {
      type: EffectGuids.kDynamicsGate,
      displayName: "Noise Gate",
      category: "dynamics",
      requiresResource: false,
      parameters: [],
    });
    EffectTypeRegistry.register(EffectGuids.kAmpNamOptimized, {
      type: EffectGuids.kAmpNamOptimized,
      displayName: "NAM",
      category: "amp",
      requiresResource: true,
      resourceType: "nam",
      parameters: [],
    });
    EffectTypeRegistry.register(EffectGuids.kDelayTape, {
      type: EffectGuids.kDelayTape,
      displayName: "Tape Delay",
      category: "delay",
      requiresResource: false,
      parameters: [],
    });
  });

  it("renders local preset metadata and tags, not the category, and read-only signal chain with scene tabs", async () => {
    const { closePresetDetailsModal } = await import("../ts/presets/detailsModal.js");
    const { openLocalPresetDetails } = await import("../ts/presets/localDetails.js");

    const preset: Preset = {
      id: "local-1",
      name: "British Crunch",
      category: "Rock",
      description: "Classic 80s Marshall crunch with optional lead delay.",
      tags: ["rock", "crunch", "marshall"],
      designedPeakInputDbfs: -12.5,
      toneSharingOrigin: {
        source: "toneSharingApi",
        itemId: "item-99",
        creatorHandle: "@ampbuilder",
      },
      graph: buildSampleGraph(true),
      scenes: [
        { id: "s1", title: "Rhythm", graph: buildSampleGraph(true) },
        { id: "s2", title: "Lead", graph: buildSampleGraph(false) },
      ],
    };
    uiState.presets = [preset];
    uiState.presetCache.set(preset.id, preset);
    uiState.presetFolders = [{ id: "f1", name: "Live Set", children: [], presetIds: [preset.id] }];

    openLocalPresetDetails(preset.id);

    const modal = document.getElementById("preset-details-modal") as HTMLElement;
    expect(modal.style.display).toBe("flex");
    expect(document.getElementById("preset-details-title")?.textContent).toBe("British Crunch");
    expect(document.getElementById("preset-details-description")?.textContent).toContain("Classic 80s Marshall crunch");
    expect(document.getElementById("preset-details-badges")?.textContent).not.toContain("Rock");
    expect(document.getElementById("preset-details-tags")?.textContent).toContain("marshall");
    expect(document.getElementById("preset-details-creator")?.textContent).toContain("@ampbuilder");
    expect(document.getElementById("preset-details-meta-grid")?.textContent).toContain("Live Set");
    expect(document.getElementById("preset-details-meta-grid")?.textContent).toContain("-12.5 dBFS");

    // The stars are here, not on the preset's row. Pressing the present rating clears it.
    const stars = Array.from(modal.querySelectorAll<HTMLButtonElement>(".preset-rating-star"));
    expect(stars.filter((star) => star.classList.contains("active"))).toHaveLength(0);
    stars[3].click();
    expect(uiState.presetRatings?.[preset.id]).toBe(4);
    expect(stars.map((star) => star.getAttribute("aria-pressed"))).toEqual(["true", "true", "true", "true", "false"]);
    stars[3].click();
    expect(uiState.presetRatings?.[preset.id]).toBeUndefined();
    expect(stars.some((star) => star.classList.contains("active"))).toBe(false);

    // Reuses normal signal chain tiles without interactive edit controls
    const chain = document.getElementById("preset-details-chain-nodes") as HTMLElement;
    expect(chain.querySelectorAll(".signal-node").length).toBe(5); // Input + 3 effects + Output
    expect(chain.querySelector(".signal-add-btn")).toBeNull();
    expect(chain.querySelector(".signal-node-delete")).toBeNull();
    expect(chain.querySelector(".signal-node-bypass")).toBeNull();
    expect(chain.textContent).toContain("JCM800 Crunch");
    // Scene 1 has Delay bypassed
    expect(chain.querySelector('[data-node-id="n-delay"]')?.classList.contains("bypassed")).toBe(true);

    // Switching to Scene 2 updates the signal chain render
    const sceneTabs = document.querySelectorAll<HTMLButtonElement>(".preset-details-scene-tab");
    expect(sceneTabs.length).toBe(2);
    sceneTabs[1].click();
    expect(chain.querySelector('[data-node-id="n-delay"]')?.classList.contains("bypassed")).toBe(false);

    // Resources summary lists the NAM model
    const resources = document.getElementById("preset-details-resources-list") as HTMLElement;
    expect(resources.textContent).toContain("NAM");
    expect(resources.textContent).toContain("JCM800 Crunch");

    closePresetDetailsModal();
    expect(modal.style.display).toBe("none");
  });

  it("renders async community preset archive signal chain with bundled resource names and no missing badges", async () => {
    const { openPresetDetailsView, closePresetDetailsModal } = await import("../ts/presets/detailsModal.js");

    const archivePreset: Preset = {
      id: "community-p1",
      name: "Djent Machine",
      category: "Metal",
      description: "Tight modern metal rig.",
      graph: {
        nodes: [
          { id: "amp", type: EffectGuids.kAmpNamOptimized, displayName: "NAM", category: "amp", params: {}, resources: [{ resourceType: "nam", resourceId: "uninstalled-nam-id" }] },
        ],
        edges: [
          { from: "__input__", to: "amp" },
          { from: "amp", to: "__output__" },
        ],
      },
    };

    const loadPreset = vi.fn().mockResolvedValue({
      preset: archivePreset,
      bundledResourceIds: new Set(["uninstalled-nam-id"]),
      resolveResourceName: (_type: string | undefined, id: string) =>
        id === "uninstalled-nam-id" ? "5150 III Red" : undefined,
    });

    openPresetDetailsView({
      accentKey: "item-42",
      title: "Djent Machine",
      badges: [{ label: "Community Preset" }, { label: "Featured", variant: "featured" }],
      description: "Tight modern metal rig.",
      tags: ["metal", "djent"],
      creator: { displayName: "Alex", handle: "@alex", bio: "High-gain tones" },
      metaItems: [{ label: "Downloads", value: "1.2k" }],
      showMissingBadges: false,
      loadPreset,
    });

    await vi.waitFor(() => {
      const chain = document.getElementById("preset-details-chain-nodes") as HTMLElement;
      expect(chain.textContent).toContain("5150 III Red");
    });

    const chain = document.getElementById("preset-details-chain-nodes") as HTMLElement;
    expect(chain.querySelector(".node-missing-badge")).toBeNull();
    expect(document.getElementById("preset-details-creator")?.textContent).toContain("High-gain tones");
    expect(document.getElementById("preset-details-resources-list")?.textContent).toContain("Bundled");

    closePresetDetailsModal();
  });

  it("renders compact demo audio controls and ensures the viewed preset & scene are active before playing", async () => {
    const { applyDemoClips, onDemoAudioStarted, onDemoAudioStopped } = await import("../ts/demoAudio.js");
    const { openPresetDetailsView, closePresetDetailsModal } = await import("../ts/presets/detailsModal.js");

    const sent: unknown[] = [];
    (window as unknown as { IPlugSendMsg?: (msg: string) => void }).IPlugSendMsg = (msg: string) => {
      sent.push(JSON.parse(msg));
    };

    applyDemoClips([
      { id: "di-riff-01", title: "Rock Riff 1" },
      { id: "di-riff-02", title: "Clean Arpeggio" },
    ]);

    const order: string[] = [];
    const ensurePresetActiveForAudition = vi.fn(async (sceneId: string | null) => {
      order.push(`activate:${sceneId ?? "none"}`);
    });

    const preset: Preset = {
      id: "demo-test-1",
      name: "Audition Rig",
      graph: buildSampleGraph(false),
      scenes: [
        { id: "s1", title: "Rhythm", graph: buildSampleGraph(true) },
        { id: "s2", title: "Lead", graph: buildSampleGraph(false) },
      ],
    };

    openPresetDetailsView({
      accentKey: preset.id,
      title: preset.name,
      preset,
      ensurePresetActiveForAudition,
    });

    // Switch to Scene 2 ("Lead"), select the second clip, enable Repeat, then click Play
    const sceneTabs = document.querySelectorAll<HTMLButtonElement>(".preset-details-scene-tab");
    sceneTabs[1].click();

    const select = document.getElementById("preset-details-demo-select") as HTMLSelectElement;
    expect(select).not.toBeNull();
    select.value = "di-riff-02";
    select.dispatchEvent(new Event("change"));

    const repeatBtn = document.getElementById("preset-details-demo-repeat") as HTMLButtonElement;
    repeatBtn.click();
    expect(repeatBtn.getAttribute("aria-pressed")).toBe("true");

    const playBtn = document.getElementById("preset-details-demo-play") as HTMLButtonElement;
    playBtn.click();

    await vi.waitFor(() => {
      expect(sent.some((m) => (m as { type?: string }).type === "previewDemoAudio")).toBe(true);
    });

    expect(ensurePresetActiveForAudition).toHaveBeenCalledWith("s2");
    expect(order[0]).toBe("activate:s2");
    const previewMsg = sent.find((m) => (m as { type?: string }).type === "previewDemoAudio") as { clipId?: string; repeat?: boolean };
    expect(previewMsg.clipId).toBe("di-riff-02");
    expect(previewMsg.repeat).toBe(true);

    // Syncs playing state and stops on second click
    onDemoAudioStarted();
    expect(playBtn.classList.contains("is-playing")).toBe(true);
    playBtn.click();
    expect(sent.some((m) => (m as { type?: string }).type === "stopDemoAudio")).toBe(true);
    onDemoAudioStopped();
    expect(playBtn.classList.contains("is-playing")).toBe(false);

    closePresetDetailsModal();
  });

  it("highlights the Previewing button when active and cancels both preview and demo audio when clicked", async () => {
    const { onDemoAudioStarted, onDemoAudioStopped } = await import("../ts/demoAudio.js");
    const { previewState } = await import("../ts/toneSharingPanel/state.js");
    const { viewCommunityPreset, clearCommunityArchiveDetailCache } = await import("../ts/toneSharingPanel/itemDetail.js");
    const { closePresetDetailsModal } = await import("../ts/presets/detailsModal.js");

    clearCommunityArchiveDetailCache();
    const sent: Array<{ type?: string; presetId?: string }> = [];
    (window as unknown as { IPlugSendMsg?: (msg: string) => void }).IPlugSendMsg = (msg: string) => {
      sent.push(JSON.parse(msg) as { type?: string; presetId?: string });
    };

    const priorPreset: Preset = { id: "prior-1", name: "My Rig", graph: buildSampleGraph(false) };
    uiState.presetCache.set(priorPreset.id, priorPreset);
    previewState.itemId = "comm-77";
    previewState.priorPresetId = priorPreset.id;
    onDemoAudioStarted();

    const archiveJson = JSON.stringify({
      preset: {
        id: "comm-p-77",
        name: "Lead Tone",
        graph: buildSampleGraph(true),
        scenes: [
          { id: "s1", title: "Rhythm", graph: buildSampleGraph(true) },
          { id: "s2", title: "Lead", graph: buildSampleGraph(false) },
        ],
      },
    });
    const fetchMock = vi.spyOn(globalThis, "fetch").mockImplementation(async (input) => {
      const url = typeof input === "string" ? input : input instanceof URL ? input.toString() : input.url;
      if (url.endsWith("/preset")) {
        return new Response(archiveJson, { status: 200 });
      }
      return new Response(JSON.stringify({ item: { id: "comm-77", title: "Lead Tone", type: "preset" } }), {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    });

    try {
      await viewCommunityPreset("comm-77", { title: "Lead Tone" });

      // Selecting Scene 2 while previewing sends selectScene to the engine
      await vi.waitFor(() => {
        expect(document.querySelectorAll(".preset-details-scene-tab").length).toBe(2);
      });
      document.querySelectorAll<HTMLButtonElement>(".preset-details-scene-tab")[1].click();
      expect(sent.some((m) => m.type === "selectScene" && (m as { sceneId?: string }).sceneId === "s2")).toBe(true);

      const previewBtn = document.querySelector<HTMLButtonElement>('#preset-details-footer-actions [data-details-action="preview"]')!;
      expect(previewBtn).not.toBeNull();
      expect(previewBtn.classList.contains("is-active")).toBe(true);
      expect(previewBtn.getAttribute("aria-pressed")).toBe("true");
      expect(previewBtn.textContent).toBe("Previewing · Stop");

      // Clicking while active stops demo audio, clears preview, restores prior preset, and resets button
      previewBtn.click();
      await vi.waitFor(() => {
        expect(previewState.itemId).toBeNull();
      });

      expect(sent.some((m) => m.type === "stopDemoAudio")).toBe(true);
      expect(sent.some((m) => m.type === "loadPreset" && m.presetId === "prior-1")).toBe(true);
      expect(previewBtn.classList.contains("is-active")).toBe(false);
      expect(previewBtn.getAttribute("aria-pressed")).toBe("false");
      expect(previewBtn.textContent).toBe("Preview");
    } finally {
      fetchMock.mockRestore();
      onDemoAudioStopped();
      previewState.itemId = null;
      previewState.priorPresetId = null;
      closePresetDetailsModal();
    }
  });

  it("draws a community preset's chain from the preset alone, and from the archive only when it has to", async () => {
    const { viewCommunityPreset, clearCommunityArchiveDetailCache } = await import("../ts/toneSharingPanel/itemDetail.js");
    const { closePresetDetailsModal } = await import("../ts/presets/detailsModal.js");
    const presetJson = JSON.stringify({
      preset: {
        id: "comm-p-80",
        name: "Lead Tone",
        graph: buildSampleGraph(true),
        scenes: [
          { id: "s1", title: "Rhythm", graph: buildSampleGraph(true) },
          { id: "s2", title: "Lead", graph: buildSampleGraph(false) },
        ],
      },
    });

    for (const hasPresetRoute of [true, false]) {
      clearCommunityArchiveDetailCache();
      const asked: string[] = [];
      const fetchMock = vi.spyOn(globalThis, "fetch").mockImplementation(async (input) => {
        const url = typeof input === "string" ? input : input instanceof URL ? input.toString() : input.url;
        asked.push(url.slice(url.lastIndexOf("/") + 1));
        if (url.endsWith("/preset")) {
          return new Response(hasPresetRoute ? presetJson : "{}", { status: hasPresetRoute ? 200 : 404 });
        }
        if (url.endsWith("/download")) {
          return new Response(new TextEncoder().encode(presetJson), { status: 200 });
        }
        return new Response(JSON.stringify({ item: { id: "comm-80", title: "Lead Tone", type: "preset" } }), {
          status: 200,
          headers: { "content-type": "application/json" },
        });
      });
      try {
        await viewCommunityPreset("comm-80", { title: "Lead Tone" });
        await vi.waitFor(() => {
          expect(document.querySelectorAll(".preset-details-scene-tab").length).toBe(2);
        });
        expect(asked).toContain("preset");
        expect(asked.includes("download")).toBe(!hasPresetRoute);
      } finally {
        fetchMock.mockRestore();
        closePresetDetailsModal();
      }
    }
  });
});
