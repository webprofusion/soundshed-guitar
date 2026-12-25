/**
 * Auditioning a community preset: it asks before it replaces unsaved edits, it ends when another
 * preset loads, and a later preview that fails leaves the earlier one, and the way back, in place.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";

const confirmAnswer = { value: true };
vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));
vi.mock("../ts/dialogs.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  askToSave: vi.fn(async () => (confirmAnswer.value ? "discard" : "cancel")),
}));
vi.mock("../ts/toneSharingPanel/api.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  toneSharingFetch: vi.fn(async () => ({ ok: true, status: 200, arrayBuffer: async () => new ArrayBuffer(1) })),
}));
vi.mock("../ts/toneSharingPanel/install.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  readDownload: vi.fn(async () => ({ base64: "AA==", remoteRefs: [] })),
}));

const sent: Array<Record<string, unknown>> = [];
window.IPlugSendMsg = (message: string) => sent.push(JSON.parse(message) as Record<string, unknown>);

const { uiState } = await import("../ts/state.js");
const { askToSave } = await import("../ts/dialogs.js");
const { previewState } = await import("../ts/toneSharingPanel/state.js");
const { configureToneSharingHostActions } = await import("../ts/toneSharingPanel/hostActions.js");
configureToneSharingHostActions({ prepareArchiveRemoteResourcesForPreview: async () => undefined } as never);
const { previewPreset, onPresetArchivePreviewFailed, onPresetLoadedDuringPreview } = await import("../ts/toneSharingPanel/preview.js");

function lastPreviewRequestId(): string {
  const requests = sent.filter((message) => message.type === "previewPresetArchive");
  return String(requests[requests.length - 1]?.requestId);
}

describe("community preset preview", () => {
  beforeEach(() => {
    sent.length = 0;
    confirmAnswer.value = true;
    vi.mocked(askToSave).mockClear();
    previewState.itemId = null;
    previewState.title = null;
    previewState.priorPresetId = null;
    uiState.activePresetId = "mine";
    uiState.presetDirty = false;
  });

  it("asks before the first preview replaces unsaved edits, and sends nothing when the user keeps them", async () => {
    uiState.presetDirty = true;
    confirmAnswer.value = false;

    await previewPreset("item-1", "Shared Lead");

    expect(askToSave).toHaveBeenCalledTimes(1);
    expect(sent).toEqual([]);
    expect(previewState.itemId).toBeNull();
    expect(uiState.presetDirty).toBe(true);
  });

  it("does not ask when nothing is unsaved", async () => {
    await previewPreset("item-1", "Shared Lead");

    expect(askToSave).not.toHaveBeenCalled();
    expect(previewState).toMatchObject({ itemId: "item-1", title: "Shared Lead", priorPresetId: "mine" });
  });

  it("ends the preview when another preset loads, so × cannot reload the preset from before it", async () => {
    await previewPreset("item-1", "Shared Lead");
    onPresetLoadedDuringPreview("preview-item-1");
    expect(previewState.itemId).toBe("item-1");

    onPresetLoadedDuringPreview("picked-from-library");

    expect(previewState).toMatchObject({ itemId: null, title: null, priorPresetId: null });
  });

  it("keeps the earlier preview and the way back when a later preview fails", async () => {
    await previewPreset("item-1", "Shared Lead");
    uiState.activePresetId = "preview-item-1";
    await previewPreset("item-2", "Broken Pack");

    onPresetArchivePreviewFailed({ type: "presetArchivePreviewFailed", requestId: lastPreviewRequestId() });

    expect(previewState).toMatchObject({ itemId: "item-1", title: "Shared Lead", priorPresetId: "mine" });
  });

  it("clears the preview when the first one fails, since the user's preset still plays", async () => {
    await previewPreset("item-1", "Shared Lead");

    onPresetArchivePreviewFailed({ type: "presetArchivePreviewFailed", requestId: lastPreviewRequestId() });

    expect(previewState).toMatchObject({ itemId: null, title: null, priorPresetId: null });
  });
});
