/** What the New Riff recorder says and shows before, during and after a take, on the dialog's own markup. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { RiffCaptureState } from "../ts/types.js";
import { readPagePart } from "./pageParts";

const audioDeviceProblem = vi.fn(() => "");
vi.mock("../ts/settings/audioDevice.js", () => ({ audioDeviceProblem }));

const { renderRiffRecorder } = await import("../ts/riffRecorder.js");
const { handleInputModeChanged } = await import("../ts/inputMode.js");

const el = (id: string): HTMLElement => document.getElementById(id)!;
const said = (): string => el("riff-capture-status").textContent ?? "";
const takeParts = ["riff-capture-waveform-wrap", "riff-capture-trim-row", "riff-capture-trim-hint"];
const shown = (): boolean[] => takeParts.map((id) => !el(id).hidden);

const capture = (state: Partial<RiffCaptureState>): RiffCaptureState => ({
  active: false, complete: false, armed: false, hasAudio: false, takeId: "", bars: 1, tempoBpm: 120, timeSigNum: 4, timeSigDen: 4,
  capturedSamples: 0, sampleRate: 48000, waveformPeaks: [], ...state,
} as RiffCaptureState);

beforeEach(() => {
  document.body.innerHTML = readPagePart("modals/riff-capture-modal.html");
  audioDeviceProblem.mockReturnValue("");
  handleInputModeChanged({ mode: "mono2", effectiveMode: "mono", hostControlled: false } as never);
});

describe("the New Riff recorder", () => {
  it("shows nothing to trim until there is a take", () => {
    renderRiffRecorder(undefined, false);
    expect(said()).toBe("Press Record and play");
    expect(shown()).toEqual([false, false, false]);

    renderRiffRecorder(capture({ active: true, capturedSamples: 192000 }), false);
    expect(said()).toBe("Recording · ~2 bars @ 120 BPM");
    expect(shown()).toEqual([true, false, false]);

    renderRiffRecorder(capture({ complete: true, hasAudio: true, takeId: "take-17", capturedSamples: 192000, bars: 2 }), false);
    expect(said()).toBe("Recorded · 4.0 s, 2 bars");
    expect(shown()).toEqual([true, true, true]);
    expect((el("riff-capture-modal-save-take") as HTMLButtonElement).disabled).toBe(false);
  });

  it("names the input it listens to", () => {
    renderRiffRecorder(capture({}), true);
    expect(said()).toBe("Play to start. Listening to Input 2.");
    expect(shown()).toEqual([false, false, false]);

    handleInputModeChanged({ mode: "stereo", effectiveMode: "stereo", hostControlled: true } as never);
    renderRiffRecorder(capture({}), true);
    expect(said()).toBe("Play to start. Listening to the track.");
  });

  it("says what is wrong when no input can start it", () => {
    audioDeviceProblem.mockReturnValue("No input is selected, so the amp hears nothing.");
    renderRiffRecorder(capture({}), true);
    expect(said()).toBe("No input is selected, so the amp hears nothing.");
  });

  it("says so when a take came to nothing", () => {
    renderRiffRecorder(capture({ complete: true, takeId: "take-1" }), false);
    expect(said()).toBe("Nothing was recorded");
    expect(shown()).toEqual([false, false, false]);
  });
});
