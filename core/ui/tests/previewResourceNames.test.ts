/**
 * A community preview's models are temporary files the library does not know. They are there, so nothing may
 * call them missing, and their path (with the player's user name in it) is never shown.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { GraphNode } from "../ts/types.js";

vi.mock("../ts/bridge.js", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), postMessage: vi.fn() }));

const { uiState } = await import("../ts/state.js");
const { EffectGuids } = await import("../ts/effectGuids.js");
const { buildMissingResourceTooltip, getMissingResourceEntries, getNodeResourceDisplayName } = await import("../ts/signalPath/nodeLabels.js");
const { libraryPickerControlsHtml } = await import("../ts/resourceSlotMarkup.js");

const STAGED = "C:\\Users\\Sam\\AppData\\Roaming\\Soundshed\\temp\\preview\\1\\Plexi Lead.nam";

function amp(ref: Record<string, unknown>): GraphNode {
  return { id: "amp", type: EffectGuids.kAmpNam, resources: [{ resourceType: "nam", type: "nam", ...ref }] } as unknown as GraphNode;
}

const picker = (filePath: string, displayName: string): string => libraryPickerControlsHtml({
  nodeId: "amp", resourceType: "nam", resourceIndex: 0, includeIndexAttr: false,
  labelState: { resourceType: "nam", displayName }, hasCurrentSelection: true, showBrowseButton: false, navigation: null, currentFilePath: filePath,
} as never);

beforeEach(() => {
  uiState.resourceLibrary = { nam: [], ir: [] };
  uiState.missingNodeResources = [];
  uiState.activePresetId = "preview-item-1";
});

describe("a model the engine staged for a preview", () => {
  const node = amp({ id: "tone3000:7", filePath: STAGED });

  it("is not missing, unless the engine says so", () => {
    expect(getMissingResourceEntries(node)).toEqual([]);
    uiState.missingNodeResources = [{ nodeId: "amp", resourceType: "nam", resourceId: "tone3000:7", filePath: STAGED }];
    expect(getMissingResourceEntries(node)).toHaveLength(1);
    expect(buildMissingResourceTooltip(getMissingResourceEntries(node))).not.toContain("Sam");
  });

  it("goes by its own name, and its path is nowhere", () => {
    expect(getNodeResourceDisplayName(node)).toBe("Plexi Lead");
    expect(getNodeResourceDisplayName(amp({ id: "x", filePath: STAGED, source: { name: "Plexi, lead channel" } }))).toBe("Plexi, lead channel");
    expect(picker(STAGED, "Plexi Lead")).not.toContain("Sam");
  });

  it("is missing when the preview came without it", () => {
    expect(getMissingResourceEntries(amp({ id: "tone3000:8" }))).toHaveLength(1);
  });
});

describe("a preset of the player's own", () => {
  it("still says when the library has lost a model", () => {
    uiState.activePresetId = "user-1";
    expect(getMissingResourceEntries(amp({ id: "tone3000:7", filePath: STAGED }))).toHaveLength(1);
  });

  it("says where a file outside the library is only when its name is pointed at", () => {
    uiState.activePresetId = "user-1";
    const html = picker("D:/NAM/crunch.nam", "crunch.nam");
    document.body.innerHTML = html;
    expect(document.querySelector<HTMLElement>(".resource-picker-label")?.title).toBe("D:/NAM/crunch.nam");
    expect(document.body.textContent).not.toContain("D:/NAM");
  });
});
