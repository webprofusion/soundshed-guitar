/**
 * movePresetFolder: the target is checked before the folder leaves its parent, so a target that
 * is not there (or the folder's own parent) changes nothing and sends nothing.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";

const sent = vi.hoisted(() => [] as Array<Record<string, unknown>>);
vi.mock("../ts/bridge.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  postMessage: (message: Record<string, unknown>) => sent.push(message),
}));

const { uiState } = await import("../ts/state.js");
const { movePresetFolder } = await import("../ts/presets/folderControls.js");

type Folder = { id: string; name: string; children?: Folder[]; presetIds?: string[] };

function tree(): Folder[] {
  return [
    { id: "a", name: "A", children: [{ id: "a1", name: "A1", children: [] }] },
    { id: "b", name: "B", children: [] },
  ];
}

const ids = (folders: Folder[] | undefined): unknown =>
  (folders ?? []).map((folder) => [folder.id, ids(folder.children)]);

describe("movePresetFolder", () => {
  beforeEach(() => {
    sent.length = 0;
    (uiState as { presetFolders?: Folder[] }).presetFolders = tree();
  });

  it("keeps the folder where it is when the target is not there", () => {
    movePresetFolder("a1", "missing");
    expect(ids(uiState.presetFolders as Folder[])).toEqual(ids(tree()));
    expect(sent.filter((message) => message.type === "movePresetFolder")).toEqual([]);
  });

  it("sends nothing for a move to the parent it already has", () => {
    movePresetFolder("a1", "a");
    expect(ids(uiState.presetFolders as Folder[])).toEqual(ids(tree()));
    expect(sent.filter((message) => message.type === "movePresetFolder")).toEqual([]);
  });

  it("moves it into another folder and tells the engine", () => {
    movePresetFolder("a1", "b");
    expect(ids(uiState.presetFolders as Folder[])).toEqual([["a", []], ["b", [["a1", []]]]]);
    expect(sent.filter((message) => message.type === "movePresetFolder")).toEqual([
      { type: "movePresetFolder", folderId: "a1", parentId: "b" },
    ]);
  });

  it("refuses to nest a folder inside its own child", () => {
    movePresetFolder("a", "a1");
    expect(ids(uiState.presetFolders as Folder[])).toEqual(ids(tree()));
    expect(sent).toEqual([]);
  });
});
