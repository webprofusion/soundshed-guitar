/**
 * The folder tree and a folder's "⋯" menu: New folder inside, Rename, Create Pack… and Delete.
 * Create Pack… hands the folder's presets (its subfolders' included) to the Tone Sharing pack modal.
 */
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const openFolderPackModal = vi.fn().mockResolvedValue(undefined);
const ensureToneSharingSignedIn = vi.fn();
const openToneSharingSignInModal = vi.fn();
const switchMainPanel = vi.fn();
const closePresetLibraryPopover = vi.fn();

vi.mock("../ts/toneSharingPanel.js", () => ({ ensureToneSharingSignedIn, openFolderPackModal, openToneSharingSignInModal }));
vi.mock("../ts/navigation.js", () => ({ switchMainPanel }));
vi.mock("../ts/presets/popover.js", () => ({ closePresetLibraryPopover }));
vi.mock("../ts/notifications.js", () => ({ showNotification: vi.fn() }));
const { showConfirm, showPrompt } = vi.hoisted(() => ({ showConfirm: vi.fn(), showPrompt: vi.fn() }));
vi.mock("../ts/dialogs.js", async (original) => ({ ...await original<object>(), showConfirm, showPrompt }));

const sent: Array<Record<string, unknown>> = [];
window.IPlugSendMsg = (message: string) => sent.push(JSON.parse(message) as Record<string, unknown>);

const { uiState } = await import("../ts/state.js");
const { PRESET_FOLDER_ALL_ID } = await import("../ts/presets/sorting.js");
const { closePopupMenu } = await import("../ts/popupMenu.js");
const { bindPresetFolderTree, renderPresetFolderTree } = await import("../ts/presets/folderTree.js");

let tree: HTMLElement;
uiState.presets = [
  { id: "a", name: "Crunch" },
  { id: "b", name: "Lead" },
  { id: "c", name: "Elsewhere" },
] as typeof uiState.presets;

beforeEach(() => {
  sent.length = 0;
  document.body.innerHTML = `<div id="tree"></div>`;
  uiState.presetFolders = [
    { id: "gig", name: "Gig", presetIds: ["a"], children: [{ id: "solos", name: "Solos", presetIds: ["b"], children: [] }] },
    { id: "empty", name: "Empty", presetIds: [], children: [] },
  ];
  tree = document.getElementById("tree")!;
  bindPresetFolderTree(tree);
  renderPresetFolderTree(tree, "gig", () => 1);
});

function rightClick(folderId: string): MouseEvent {
  const row = document.querySelector(`[data-folder-id="${folderId}"] .folder-name`);
  const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 40, clientY: 50 });
  row?.dispatchEvent(event);
  return event;
}

function createPackButton(): HTMLButtonElement | null {
  return document.querySelector<HTMLButtonElement>('.popup-menu [data-menu-id="pack"]');
}

afterEach(() => {
  closePopupMenu();
  vi.clearAllMocks();
});

describe("the preset folder menu", () => {
  it("opens Create Pack with the folder's presets, subfolders included", async () => {
    ensureToneSharingSignedIn.mockResolvedValue(true);
    expect(rightClick("gig").defaultPrevented).toBe(true);
    expect(createPackButton()?.disabled).toBe(false);
    expect(document.querySelector(".popup-menu")?.hasAttribute("data-control-bar-popover")).toBe(true);

    createPackButton()?.click();
    await vi.waitFor(() => expect(openFolderPackModal).toHaveBeenCalled());
    expect(document.querySelector(".popup-menu")).toBeNull();
    expect(closePresetLibraryPopover).toHaveBeenCalled();
    const [name, presets] = openFolderPackModal.mock.calls[0];
    expect(name).toBe("Gig");
    expect(presets.map((preset: { id: string }) => preset.id)).toEqual(["a", "b"]);
  });

  it("sends a signed-out user to sign in instead", async () => {
    ensureToneSharingSignedIn.mockResolvedValue(false);
    rightClick("gig");
    createPackButton()?.click();
    await vi.waitFor(() => expect(openToneSharingSignInModal).toHaveBeenCalled());
    expect(openToneSharingSignInModal).toHaveBeenCalledWith(expect.objectContaining({ onSignedIn: expect.any(Function) }));
    expect(openFolderPackModal).not.toHaveBeenCalled();
  });

  it("disables Create Pack on an empty folder and offers nothing on All Presets", () => {
    rightClick("empty");
    expect(createPackButton()?.disabled).toBe(true);
    closePopupMenu();

    expect(rightClick(PRESET_FOLDER_ALL_ID).defaultPrevented).toBe(false);
    expect(document.querySelector(".popup-menu")).toBeNull();
  });

  it("is on a button of the player's own folders, for the keyboard and for touch", () => {
    expect(tree.querySelectorAll(".preset-folder-more")).toHaveLength(3);
    tree.querySelector<HTMLElement>('[data-folder-id="gig"] .preset-folder-more')!.click();
    expect(Array.from(document.querySelectorAll(".popup-menu-label"), (item) => item.textContent))
      .toEqual(["New folder inside…", "Rename folder", expect.stringContaining("Create Pack"), "Delete folder"]);
    expect(sent.some((message) => message.type === "selectPresetFolder")).toBe(false);
  });

  const choose = async (id: string) => {
    tree.querySelector<HTMLElement>('[data-folder-id="gig"] .preset-folder-more')!.click();
    document.querySelector<HTMLElement>(`.popup-menu [data-menu-id="${id}"]`)!.click();
    await Promise.resolve();
  };
  const of = (type: string) => sent.filter((message) => message.type === type);

  it("makes a folder inside it, and one at the top from the tree's own button", async () => {
    showPrompt.mockResolvedValue(" Encores ");
    await choose("new");
    await vi.waitFor(() => expect(of("createPresetFolder")).toEqual([{ type: "createPresetFolder", name: "Encores", parentId: "gig" }]));
    tree.querySelector<HTMLElement>(".preset-folder-new")!.click();
    await vi.waitFor(() => expect(of("createPresetFolder").at(1)).toMatchObject({ parentId: "" }));
  });

  it("renames it, and does nothing on Cancel, no name or the same name", async () => {
    for (const answer of [null, "  ", "Gig"]) {
      showPrompt.mockResolvedValueOnce(answer);
      await choose("rename");
      await vi.waitFor(() => expect(showPrompt).toHaveBeenLastCalledWith("Name", "Gig", expect.anything()));
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    expect(of("renamePresetFolder")).toEqual([]);
    showPrompt.mockResolvedValueOnce("Church");
    await choose("rename");
    await vi.waitFor(() => expect(of("renamePresetFolder")).toEqual([{ type: "renamePresetFolder", folderId: "gig", name: "Church" }]));
  });

  it("deletes it only once confirmed", async () => {
    showConfirm.mockResolvedValueOnce(false);
    await choose("delete");
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(of("deletePresetFolder")).toEqual([]);
    showConfirm.mockResolvedValueOnce(true);
    await choose("delete");
    await vi.waitFor(() => expect(of("deletePresetFolder")).toEqual([{ type: "deletePresetFolder", folderId: "gig" }]));
  });
});

describe("the folder tree", () => {
  it("opens a folder with a press or the keyboard, and keeps the focus when it is redrawn", () => {
    const open = tree.querySelector<HTMLElement>('[data-folder-id="solos"] .preset-folder-open')!;
    open.focus();
    open.click();
    expect(sent).toContainEqual({ type: "selectPresetFolder", folderId: "solos" });
    renderPresetFolderTree(tree, "solos", () => 2);
    const redrawn = tree.querySelector('[data-folder-id="solos"] .preset-folder-open');
    expect(document.activeElement).toBe(redrawn);
    expect(redrawn?.getAttribute("aria-pressed")).toBe("true");
    expect(redrawn?.querySelector(".folder-count")?.textContent).toBe("2");
  });
});
