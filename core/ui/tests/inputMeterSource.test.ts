/** The control bar's input meter shows what the amp hears, not what arrives at the interface. */
// @vitest-environment jsdom
import { beforeEach, expect, it } from "vitest";
import { readPagePart } from "./pageParts";

const level = (peakDbfs: number) => ({ peakDbfs, rmsDbfs: peakDbfs, clipCount: 0, clipped: false });

beforeEach(() => {
  document.body.innerHTML = readPagePart("input-control-group.html");
});

it("reads silence while a guitar plays into the input that is not selected", async () => {
  const { uiState } = await import("../ts/state.js");
  const { updateSignalDiagnosticsView } = await import("../ts/views.js");
  uiState.signalDiagnostics = { rawInput: level(-12), input: level(-120), output: level(-120), nodes: [] } as never;
  updateSignalDiagnosticsView();
  expect(document.getElementById("input-vu-readout")?.textContent).toBe("-∞ dB");
  uiState.signalDiagnostics = { rawInput: level(-60), input: level(-12), output: level(-120), nodes: [] } as never;
  updateSignalDiagnosticsView();
  expect(document.getElementById("input-vu-readout")?.textContent).toBe("-12 dB");
});
