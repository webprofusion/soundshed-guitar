// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { RiffEntry } from "../ts/types.js";
import { readPagePart } from "./pageParts";

const updateRiff = vi.fn();
const saveRiffTake = vi.fn();
const loadRiffTakeForEdit = vi.fn();
const exportRiffTake = vi.fn();
const previewRiffTake = vi.fn();
const setMetronome = vi.fn();
const setAppSetting = vi.fn();
const setRiffPreviewRegion = vi.fn();
const stopPreviewPlayback = vi.fn();
const openMetronomeModal = vi.fn();
const askToSave = vi.fn();

vi.mock("../ts/bridge.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  updateRiff: (...args: unknown[]) => updateRiff(...args),
  saveRiffTake: (...args: unknown[]) => saveRiffTake(...args),
  loadRiffTakeForEdit: (...args: unknown[]) => loadRiffTakeForEdit(...args),
  exportRiffTake: (...args: unknown[]) => exportRiffTake(...args),
  previewRiffTake: (...args: unknown[]) => previewRiffTake(...args),
  setMetronome: (...args: unknown[]) => setMetronome(...args),
  setAppSetting: (...args: unknown[]) => setAppSetting(...args),
  setRiffPreviewRegion: (...args: unknown[]) => setRiffPreviewRegion(...args),
  stopPreviewPlayback: (...args: unknown[]) => stopPreviewPlayback(...args),
}));

vi.mock("../ts/metronome.js", () => ({
  openMetronomeModal: (...args: unknown[]) => openMetronomeModal(...args),
}));
vi.mock("../ts/dialogs.js", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  askToSave: (...args: unknown[]) => askToSave(...args),
}));
vi.mock("../ts/notifications.js", () => ({ showNotification: vi.fn(), clearNotification: vi.fn() }));
vi.mock("../ts/waveform/render.js", () => ({ drawWaveform: vi.fn() }));

const { openRiffEditorModal, closeRiffEditorModal, handleRiffEditAudioLoaded, handleRiffExportFinished } =
  await import("../ts/riffEditorModal.js");
const { isUseRiffPresetOnPlaybackEnabled, setUseRiffPresetOnPlayback } =
  await import("../ts/riffEditorSupport.js");
const { uiState } = await import("../ts/state.js");

const modalHtml = readPagePart("modals/riff-save-modal.html");

function makeRiff(overrides: Partial<RiffEntry> = {}): RiffEntry {
  return {
    id: "riff-1",
    title: "Verse Chug",
    categories: ["metal"],
    tags: ["drop d", "tight"],
    notes: "Bridge pickup",
    favorite: true,
    used: true,
    usedSongTitle: "Song A",
    preferredTakeId: "take-1",
    takes: [
      {
        id: "take-1",
        filePath: "takes/riff-1/verse.wav",
        durationSec: 4.0,
        fullDurationSec: 8.0,
        trimStartRatio: 0.25,
        trimEndRatio: 0.75,
        bars: 2,
        tempoBpm: 120,
        timeSigNum: 4,
        timeSigDen: 4,
        metronomeClickEnabled: false,
      },
    ],
    ...overrides,
  };
}

beforeEach(() => {
  document.body.innerHTML = modalHtml;
  updateRiff.mockReset();
  saveRiffTake.mockReset();
  loadRiffTakeForEdit.mockReset();
  exportRiffTake.mockReset();
  previewRiffTake.mockReset();
  setMetronome.mockReset();
  setAppSetting.mockReset();
  setRiffPreviewRegion.mockReset();
  stopPreviewPlayback.mockReset();
  openMetronomeModal.mockReset();
  askToSave.mockReset();
  uiState.appSettings = {};
  uiState.activePresetId = "preset-a";
  uiState.presets = [
    { id: "preset-a", name: "Clean Sparkle" } as never,
    { id: "preset-b", name: "Modern 5150" } as never,
  ];
  uiState.riffCapture = {
    active: false,
    complete: false,
    takeId: "",
    bars: 1,
    tempoBpm: 120,
    timeSigNum: 4,
    timeSigDen: 4,
    capturedSamples: 0,
    sampleRate: 0,
    hasAudio: false,
    waveformPeaks: [],
  };
});

describe("riffEditorModal", () => {
  it("opens with pill tags + metadata + timing populated, Advanced expanded by default, and saves via updateRiff", () => {
    openRiffEditorModal(makeRiff());

    expect(loadRiffTakeForEdit).toHaveBeenCalledWith("take-1");
    expect(modalHtml).not.toContain(">CSV<");
    expect((document.getElementById("riff-save-title") as HTMLInputElement).value).toBe("Verse Chug");
    expect((document.getElementById("riff-save-used") as HTMLInputElement).checked).toBe(true);
    expect((document.getElementById("riff-save-used-song") as HTMLInputElement).value).toBe("Song A");
    expect((document.getElementById("riff-save-tempo") as HTMLInputElement).value).toBe("120");
    expect((document.getElementById("riff-save-click") as HTMLInputElement).checked).toBe(false);
    expect((document.getElementById("riff-edit-advanced-panel") as HTMLElement).hidden).toBe(false);
    expect((document.getElementById("riff-edit-advanced-toggle") as HTMLButtonElement).getAttribute("aria-expanded")).toBe("true");

    // Existing categories and tags rendered as removable pills
    const catPills = Array.from(document.querySelectorAll("#riff-save-categories-pills .tag-pill-item"));
    const tagPills = Array.from(document.querySelectorAll("#riff-save-tags-pills .tag-pill-item"));
    expect(catPills.length).toBe(1);
    expect(tagPills.length).toBe(2);

    // Add a new tag via pill input
    const tagInput = document.querySelector<HTMLInputElement>("#riff-save-tags-pills .tag-pill-input")!;
    tagInput.value = "chorus";
    tagInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));

    (document.getElementById("riff-save-title") as HTMLInputElement).value = "Verse Chug Edited";
    (document.getElementById("riff-save-used-song") as HTMLInputElement).value = "Song B";
    (document.getElementById("riff-save-tempo") as HTMLInputElement).value = "135";
    (document.getElementById("riff-save-modal-confirm") as HTMLButtonElement).click();

    expect(saveRiffTake).not.toHaveBeenCalled();
    expect(updateRiff).toHaveBeenCalledTimes(1);
    expect(updateRiff).toHaveBeenCalledWith(
      expect.objectContaining({
        riffId: "riff-1",
        takeId: "take-1",
        title: "Verse Chug Edited",
        categories: ["metal"],
        tags: ["drop d", "tight", "chorus"],
        used: true,
        usedSongTitle: "Song B",
        tempoBpm: 135,
      }),
    );
  });

  it("toggling Click switches metronome on immediately and Metronome button opens modal and syncs back", () => {
    openRiffEditorModal(makeRiff());

    const clickInput = document.getElementById("riff-save-click") as HTMLInputElement;
    clickInput.checked = true;
    clickInput.dispatchEvent(new Event("change", { bubbles: true }));
    expect(setMetronome).toHaveBeenCalledWith(
      expect.objectContaining({
        enabled: true,
        bpm: 120,
        timeSigNum: 4,
        timeSigDen: 4,
      }),
    );

    // Launch Metronome modal and simulate user editing BPM & meter inside it
    (document.getElementById("riff-edit-metronome-btn") as HTMLButtonElement).click();
    expect(openMetronomeModal).toHaveBeenCalledTimes(1);
    const onClose = openMetronomeModal.mock.calls[0][0] as () => void;
    uiState.metronome = {
      ...(uiState.metronome ?? {}),
      bpm: 148,
      timeSigNum: 6,
      timeSigDen: 8,
      beatPattern: "HLLMLL",
      enabled: true,
    } as never;
    onClose();

    expect((document.getElementById("riff-save-tempo") as HTMLInputElement).value).toBe("148");
    expect((document.getElementById("riff-save-timesig-num") as HTMLInputElement).value).toBe("6");
    expect((document.getElementById("riff-save-timesig-den") as HTMLInputElement).value).toBe("8");

    (document.getElementById("riff-save-modal-confirm") as HTMLButtonElement).click();
    expect(updateRiff).toHaveBeenCalledWith(
      expect.objectContaining({
        tempoBpm: 148,
        timeSigNum: 6,
        timeSigDen: 8,
        beatPattern: "HLLMLL",
      }),
    );
  });

  it("loads waveform immediately with Advanced expanded, allows collapsing/re-expanding, and supports DI / Rendered export + Reset Bounds", () => {
    openRiffEditorModal(makeRiff());

    expect((document.getElementById("riff-edit-advanced-panel") as HTMLElement).hidden).toBe(false);
    expect(loadRiffTakeForEdit).toHaveBeenCalledTimes(1);
    expect(loadRiffTakeForEdit).toHaveBeenCalledWith("take-1");

    // Can still collapse and re-expand Advanced without re-fetching once loaded
    const toggleBtn = document.getElementById("riff-edit-advanced-toggle") as HTMLButtonElement;
    toggleBtn.click();
    expect((document.getElementById("riff-edit-advanced-panel") as HTMLElement).hidden).toBe(true);
    toggleBtn.click();
    expect((document.getElementById("riff-edit-advanced-panel") as HTMLElement).hidden).toBe(false);

    handleRiffEditAudioLoaded({
      takeId: "take-1",
      originalTakeId: "take-1",
      capturedSamples: 384000,
      sampleRate: 48000,
      fullDurationSec: 8.0,
      trimStartRatio: 0.25,
      trimEndRatio: 0.75,
      waveformPeaks: [0.2, 0.5, 0.8, 0.4],
    });

    expect(uiState.riffCapture.hasAudio).toBe(false);
    expect(document.getElementById("riff-edit-trim-start")?.textContent).toBe("2.00s");
    expect(document.getElementById("riff-edit-trim-end")?.textContent).toBe("6.00s");

    (document.getElementById("riff-edit-export-di") as HTMLButtonElement).click();
    expect(exportRiffTake).toHaveBeenCalledWith({
      takeId: "take-1",
      mode: "di",
      startRatio: 0.25,
      endRatio: 0.75,
    });
    handleRiffExportFinished();

    (document.getElementById("riff-edit-export-rate") as HTMLSelectElement).value = "48000";
    (document.getElementById("riff-edit-export-rendered") as HTMLButtonElement).click();
    expect(exportRiffTake).toHaveBeenLastCalledWith({
      takeId: "take-1",
      mode: "rendered",
      startRatio: 0.25,
      endRatio: 0.75,
      renderSampleRate: 48000,
    });
    handleRiffExportFinished();

    (document.getElementById("riff-edit-trim-reset") as HTMLButtonElement).click();
    (document.getElementById("riff-save-modal-confirm") as HTMLButtonElement).click();
    expect(updateRiff).toHaveBeenCalledWith(
      expect.objectContaining({
        riffId: "riff-1",
        takeId: "take-1",
        trimStartRatio: 0,
        trimEndRatio: 1,
      }),
    );

    closeRiffEditorModal();
  });

  it("allows selecting, switching, or clearing the stored preset and passes useRiffPreset on editor preview", () => {
    const riff = makeRiff();
    riff.takes[0].presetId = "preset-a";
    riff.takes[0].presetName = "Clean Sparkle";
    openRiffEditorModal(riff);

    const presetSelect = document.getElementById("riff-save-preset") as HTMLSelectElement;
    const useActiveBtn = document.getElementById("riff-save-preset-use-active") as HTMLButtonElement;
    expect(presetSelect.value).toBe("preset-a");
    expect(useActiveBtn.disabled).toBe(true);

    // Select a different preset and preview with Use Riff Preset enabled
    presetSelect.value = "preset-b";
    presetSelect.dispatchEvent(new Event("change", { bubbles: true }));
    expect(useActiveBtn.disabled).toBe(false);

    setUseRiffPresetOnPlayback(true);
    expect(isUseRiffPresetOnPlaybackEnabled()).toBe(true);
    expect(setAppSetting).toHaveBeenCalledWith("riffLibrary.usePresetOnPlayback", true);

    (document.getElementById("riff-edit-preview-btn") as HTMLButtonElement).click();
    expect(previewRiffTake).toHaveBeenCalledWith(
      "take-1",
      false,
      expect.objectContaining({ useRiffPreset: true, presetId: "preset-b" }),
    );

    // Save changes with the new preset
    (document.getElementById("riff-save-modal-confirm") as HTMLButtonElement).click();
    expect(updateRiff).toHaveBeenCalledWith(
      expect.objectContaining({
        riffId: "riff-1",
        takeId: "take-1",
        presetId: "preset-b",
        presetName: "Modern 5150",
      }),
    );

    // Reopen and clear to None (empty presetId)
    openRiffEditorModal(riff);
    (document.getElementById("riff-save-preset") as HTMLSelectElement).value = "";
    (document.getElementById("riff-save-modal-confirm") as HTMLButtonElement).click();
    expect(updateRiff).toHaveBeenLastCalledWith(
      expect.objectContaining({
        riffId: "riff-1",
        takeId: "take-1",
        presetId: "",
      }),
    );
  });

  it("cancels at once when nothing was changed, and asks when something was", async () => {
    const modal = document.getElementById("riff-save-modal") as HTMLElement;
    const cancel = document.getElementById("riff-save-modal-cancel") as HTMLButtonElement;
    const title = document.getElementById("riff-save-title") as HTMLInputElement;

    openRiffEditorModal(makeRiff());
    cancel.click();
    expect(askToSave).not.toHaveBeenCalled();
    expect(modal.style.display).toBe("none");

    openRiffEditorModal(makeRiff());
    title.value = "Chorus Chug";
    askToSave.mockResolvedValueOnce("cancel");
    cancel.click();
    await vi.waitFor(() => expect(askToSave).toHaveBeenCalledTimes(1));
    expect(modal.style.display).toBe("flex");

    askToSave.mockResolvedValueOnce("discard");
    cancel.click();
    await vi.waitFor(() => expect(modal.style.display).toBe("none"));
    expect(updateRiff).not.toHaveBeenCalled();
  });
});
