/** Input, Output, a splitter and a mixer carry the signal: they are not effects to switch off or replace. */
import { beforeAll, describe, expect, it, vi } from "vitest";
import type { GraphNode, Preset } from "../ts/types";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));

// Module-level DOM roots are looked up at import, so the page exists first.
document.body.innerHTML = `
  <div id="signal-path-bar"><div class="signal-path-scroll"><div id="signal-path-nodes"></div></div></div>
  <div id="node-params-panel"></div>
`;
window.IPlugSendMsg = () => undefined;

const { showNodeParamsPanel } = await import("../ts/signalPath/paramsPanel/panel.js");
const { isToggleableSignalPathNode } = await import("../ts/signalPath/bypass.js");
const { renderSignalGraphHtml } = await import("../ts/signalPath/graphRender.js");
const { EffectTypeRegistry } = await import("../ts/presetV2.js");

const TYPES: Array<[string, string]> = [["input", "Input"], ["output", "Output"], ["splitter", "Splitter"], ["delay_digital", "Delay"]];

const node = (id: string, type: string, bypassed = false): GraphNode =>
  ({ id, type: EffectTypeRegistry.resolve(type), displayName: "", category: "", bypassed, params: {}, config: {} });

function open(target: GraphNode): HTMLElement {
  const preset: Preset = { id: "p", name: "P", graph: { nodes: [target], edges: [] } };
  showNodeParamsPanel(target, preset);
  return document.getElementById("node-params-panel")!;
}

const hasSwitch = (panel: HTMLElement) => panel.querySelector(".node-bypass-btn") !== null;
const hasPresets = (panel: HTMLElement) => panel.querySelector("[data-effect-presets-open]") !== null;

describe("routing nodes", () => {
  beforeAll(() => {
    for (const [type, displayName] of TYPES) {
      const id = EffectTypeRegistry.resolve(type);
      EffectTypeRegistry.register(id, {
        type: id,
        displayName,
        category: "utility",
        requiresResource: false,
        parameters: [{ key: "gain", name: "Gain", default: 0, min: -24, max: 24, unit: "dB" }],
      });
    }
  });

  it("gives an effect its switch and its presets", () => {
    const panel = open(node("d", "delay_digital"));
    expect(hasSwitch(panel)).toBe(true);
    expect(hasPresets(panel)).toBe(true);
  });

  it.each([["__input__", "input"], ["__output__", "output"]])("gives %s neither, even when a preset holds it off", (id, type) => {
    for (const bypassed of [false, true]) {
      const end = node(id, type, bypassed);
      const panel = open(end);
      expect(hasSwitch(panel)).toBe(false);
      expect(hasPresets(panel)).toBe(false);
      expect(panel.querySelector(".is-bypassed")).toBeNull();
      expect(isToggleableSignalPathNode(end)).toBe(false);
      expect(renderSignalGraphHtml({ nodes: [end], edges: [] }).includes("bypass")).toBe(false);
    }
  });

  it("gives a splitter a switch only to turn it on again", () => {
    expect(hasSwitch(open(node("s", "splitter")))).toBe(false);
    expect(hasSwitch(open(node("s", "splitter", true)))).toBe(true);
  });
});
