/**
 * The riff capture modal's view of a take, as the engine's messages move it along.
 *
 *   - Cancel and × ask before a take that is being recorded, or was not saved, goes, and tell the
 *     engine when the user throws it away.
 *
 *   - Arming ends when the take starts: the engine never sends `armed` itself. Left set, a take the
 *     engine finished on its own (the buffer full) still read "Armed", and Stop or Close then sent
 *     a cancel that threw the finished take away.
 *   - The bar-align offset belongs to the take recorded in arm mode, not to a crop or an import,
 *     which used to have it applied again.
 */
// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

const stopRiffCapture = vi.fn();
const discardRiffTake = vi.fn();
const previewCapturedRiffRange = vi.fn();
const setRiffPreviewRegion = vi.fn();
vi.mock("../ts/bridge.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  stopRiffCapture: (...args: unknown[]) => stopRiffCapture(...args),
  discardRiffTake: (...args: unknown[]) => discardRiffTake(...args),
  previewCapturedRiffRange: (...args: unknown[]) => previewCapturedRiffRange(...args),
  setRiffPreviewRegion: (...args: unknown[]) => setRiffPreviewRegion(...args),
}));
const showConfirm = vi.fn<(message: string, title?: string) => Promise<boolean>>();
const askToSave = vi.fn<(message: string) => Promise<"save" | "discard" | "cancel">>();
vi.mock("../ts/dialogs.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  showConfirm: (message: string, title?: string) => showConfirm(message, title),
  askToSave: (message: string) => askToSave(message),
}));
vi.mock("../ts/notifications.js", () => ({ showNotification: vi.fn(), clearNotification: vi.fn() }));

const { uiState } = await import("../ts/state.js");
const { applyRiffCaptureState, initializeRiffLibraryPanel } = await import("../ts/riffLibrary.js");
const { onRiffCaptureCanceled, onRiffCaptureStarted, onRiffCaptureStopped, onRiffSaved } = await import("../ts/messages/captureHandlers.js");

beforeEach(() => {
  for (const mock of [stopRiffCapture, discardRiffTake, setRiffPreviewRegion]) mock.mockReset();
  uiState.riffCapture = undefined as never;
  applyRiffCaptureState({ active: false, complete: false, armed: false, hasAudio: false, waveformPeaks: [] });
});

describe("riff capture state", () => {
  it("is no longer armed once the take starts, or once the engine finishes it", () => {
    applyRiffCaptureState({ armed: true, active: false, complete: false });
    expect(uiState.riffCapture.armed).toBe(true);

    onRiffCaptureStarted({ type: "riffCaptureStarted", takeId: "t1", barAlignOffsetSamples: 0 } as never);
    expect(uiState.riffCapture.armed).toBe(false);

    applyRiffCaptureState({ armed: true, active: false, complete: false });
    onRiffCaptureStopped({ type: "riffCaptureStopped", takeId: "t1", capturedSamples: 48000, sampleRate: 48000, hasAudio: true } as never);
    expect(uiState.riffCapture.armed).toBe(false);
  });

  it("keeps the bar-align offset for the recorded take only", () => {
    onRiffCaptureStarted({ type: "riffCaptureStarted", takeId: "t2", barAlignOffsetSamples: 4800 } as never);
    onRiffCaptureStopped({ type: "riffCaptureStopped", takeId: "t2", capturedSamples: 96000, sampleRate: 48000, hasAudio: true } as never);
    expect(uiState.riffCapture.barAlignOffsetSamples).toBe(4800);

    onRiffCaptureStopped({ type: "riffCaptureStopped", source: "trim", takeId: "t2", capturedSamples: 91200, sampleRate: 48000, hasAudio: true } as never);
    expect(uiState.riffCapture.barAlignOffsetSamples).toBe(0);
  });
});

describe("closing New Riff", () => {
  const modal = () => document.getElementById("riff-capture-modal") as HTMLElement;
  const press = async (id: string) => {
    document.getElementById(id)!.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
  };
  const record = (takeId: string) =>
    applyRiffCaptureState({ active: false, complete: true, hasAudio: true, takeId, capturedSamples: 48000, sampleRate: 48000 });

  beforeEach(() => {
    showConfirm.mockReset();
    askToSave.mockReset();
    document.body.innerHTML = `
      <button id="riff-open-capture-modal"></button>
      <div id="riff-capture-modal" style="display: none">
        <button id="riff-capture-modal-close"></button>
        <button id="riff-capture-modal-cancel"></button>
      </div>`;
    initializeRiffLibraryPanel();
  });

  it("closes without asking when nothing was recorded", async () => {
    await press("riff-open-capture-modal");
    await press("riff-capture-modal-cancel");
    expect(showConfirm).not.toHaveBeenCalled();
    expect(askToSave).not.toHaveBeenCalled();
    expect(modal().style.display).toBe("none");
  });

  it("asks before an unsaved take goes, and stays open when the user cancels", async () => {
    await press("riff-open-capture-modal");
    record("new-take");
    askToSave.mockResolvedValueOnce("cancel");
    await press("riff-capture-modal-close");
    expect(askToSave).toHaveBeenCalledWith("This take has not been saved. Save it?");
    expect(modal().style.display).toBe("flex");
    expect(discardRiffTake).not.toHaveBeenCalled();

    askToSave.mockResolvedValueOnce("discard");
    await press("riff-capture-modal-cancel");
    expect(modal().style.display).toBe("none");
    expect(discardRiffTake).toHaveBeenCalledExactlyOnceWith("new-take");

    // The engine lets go of Auto Record's take, and so does the dialog.
    onRiffCaptureCanceled({ type: "riffCaptureCanceled", takeId: "new-take", source: "autoRecord" } as never);
    expect(uiState.riffCapture.hasAudio).toBe(false);
  });

  it("presses the dialog's own Save when the user wants the take", async () => {
    const save = document.createElement("button");
    save.id = "riff-capture-modal-save-take";
    const pressed = vi.fn();
    save.addEventListener("click", pressed);
    const title = Object.assign(document.createElement("input"), { id: "riff-capture-save-title", value: "Verse" });
    document.getElementById("riff-capture-modal")!.append(save, title);
    await press("riff-open-capture-modal");
    record("new-take");
    discardRiffTake.mockClear();
    askToSave.mockResolvedValueOnce("save");
    await press("riff-capture-modal-cancel");
    expect(pressed).toHaveBeenCalledTimes(1);
    expect(discardRiffTake).not.toHaveBeenCalled();
  });

  it("forgets the take once it is saved, but not when Auto Record saves past it", async () => {
    record("new-take");
    onRiffSaved({ type: "riffSaved", source: "autoRecord", library: { path: "", riffs: [] } } as never);
    expect(uiState.riffCapture.hasAudio).toBe(true);
    onRiffSaved({ type: "riffSaved", library: { path: "", riffs: [] } } as never);
    expect(uiState.riffCapture).toMatchObject({ hasAudio: false, takeId: "" });
  });

  it("asks while recording, and leaves the recording running when the user says no", async () => {
    await press("riff-open-capture-modal");
    applyRiffCaptureState({ active: true, takeId: "running" });
    showConfirm.mockResolvedValue(false);
    await press("riff-capture-modal-cancel");
    expect(showConfirm).toHaveBeenCalledTimes(1);
    expect(stopRiffCapture).not.toHaveBeenCalled();
  });

  it("does not ask about a take that was there before it opened", async () => {
    record("old-take");
    await press("riff-open-capture-modal");
    await press("riff-capture-modal-cancel");
    expect(showConfirm).not.toHaveBeenCalled();
    expect(askToSave).not.toHaveBeenCalled();
  });
});
