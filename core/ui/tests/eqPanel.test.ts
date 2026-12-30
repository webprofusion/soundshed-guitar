import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { EqCurveInteraction, EQ_BAND_KEYS, EQ_BAND_RANGES, EQ_FREQ_DEFAULTS, buildEqBandConfigsFromParams, graphicEqResponseQuery, parametricEqResponseQuery } from "../ts/eqCurve.js";
import { EQ_STANDARD_BANDS, isEqShaping } from "../ts/eqBands.js";
import { EqPanel, type EqPanelBinding } from "../ts/eqPanel.js";

/** A binding backed by a plain dict, recording what the panel asks of it. */
function makeBinding(initial: Record<string, number> = {}) {
  const params: Record<string, number> = { ...initial };
  let enabled = false;
  const writes: Array<{ changed: Record<string, number>; commit: boolean }> = [];
  const binding: EqPanelBinding = {
    label: "test eq",
    readParams: () => params,
    writeParams: (changed, commit) => {
      Object.assign(params, changed);
      writes.push({ changed, commit });
    },
    readEnabled: () => enabled,
    writeEnabled: (next) => { enabled = next; },
  };
  return { binding, params, writes, isEnabled: () => enabled, setEnabled: (v: boolean) => { enabled = v; } };
}

function mountHost(): { bandsHost: HTMLElement; toggle: HTMLInputElement; resetButton: HTMLElement } {
  document.body.innerHTML = `
    <div id="bands"></div>
    <input type="checkbox" id="toggle" />
    <button id="reset"></button>`;
  return {
    bandsHost: document.getElementById("bands")!,
    toggle: document.getElementById("toggle") as HTMLInputElement,
    resetButton: document.getElementById("reset")!,
  };
}

beforeEach(() => {
  document.body.innerHTML = "";
});

describe("EqPanel rendering", () => {
  it("emits one band row per band in the shared topology", () => {
    const { bandsHost, toggle, resetButton } = mountHost();
    const { binding } = makeBinding();
    new EqPanel({ bandsHost, canvas: null, toggle, resetButton, idPrefix: "test" }, binding);

    expect(bandsHost.querySelectorAll(".eq-band")).toHaveLength(EQ_STANDARD_BANDS);
    expect(bandsHost.querySelectorAll(".knob")).toHaveLength(EQ_STANDARD_BANDS * 3);
  });

  it("marks itself as an .eq-bands host so the shared band styling applies", () => {
    const { bandsHost, toggle, resetButton } = mountHost();
    new EqPanel({ bandsHost, canvas: null, toggle, resetButton, idPrefix: "test" }, makeBinding().binding);
    expect(bandsHost.classList.contains("eq-bands")).toBe(true);
  });

  it("namespaces its knob ids, so two panels on one page never collide", () => {
    document.body.innerHTML = `<div id="a"></div><div id="b"></div>`;
    const hostA = document.getElementById("a")!;
    const hostB = document.getElementById("b")!;
    new EqPanel({ bandsHost: hostA, canvas: null, idPrefix: "global_eq" }, makeBinding().binding);
    new EqPanel({ bandsHost: hostB, canvas: null, idPrefix: "practice_tool_eq" }, makeBinding().binding);

    const idsOf = (host: HTMLElement) =>
      Array.from(host.querySelectorAll(".knob")).map((el) => (el as HTMLElement).dataset.param);
    const a = idsOf(hostA);
    const b = idsOf(hostB);

    expect(a.every((id) => id?.startsWith("global_eq_"))).toBe(true);
    expect(b.every((id) => id?.startsWith("practice_tool_eq_"))).toBe(true);
    expect(a.filter((id) => b.includes(id))).toEqual([]);
  });

  it("reflects the binding's enabled flag onto the toggle and the dim class", () => {
    const { bandsHost, toggle, resetButton } = mountHost();
    const backing = makeBinding();
    const panel = new EqPanel({ bandsHost, canvas: null, toggle, resetButton, idPrefix: "test" }, backing.binding);

    expect(toggle.checked).toBe(false);
    expect(bandsHost.classList.contains("is-eq-enabled")).toBe(false);

    backing.setEnabled(true);
    panel.render();
    expect(toggle.checked).toBe(true);
    expect(bandsHost.classList.contains("is-eq-enabled")).toBe(true);
  });

  it("never writes back to the binding while syncing from it", () => {
    // Pushing values into the knobs fires their own change handlers; without
    // the guard, every render would echo the whole curve back to the engine.
    const { bandsHost, toggle, resetButton } = mountHost();
    const backing = makeBinding({ lowGain: 4, highGain: -3 });
    const panel = new EqPanel({ bandsHost, canvas: null, toggle, resetButton, idPrefix: "test" }, backing.binding);

    backing.writes.length = 0;
    panel.render();
    panel.render();
    expect(backing.writes).toEqual([]);
  });
});

describe("EqPanel wiring", () => {
  it("selects shapes independently, reflects loaded values and resets to shelves", () => {
    const { bandsHost } = mountHost();
    const backing = makeBinding({ lowShape: 1 });
    const panel = new EqPanel({ bandsHost, canvas: null, idPrefix: "test" }, backing.binding);
    const shape = (key: string) => bandsHost.querySelector<HTMLButtonElement>(`.enum-picker-trigger[data-param-key="${key}"]`)!;
    const shown = (key: string) => shape(key).querySelector(".enum-picker-trigger-label")!.textContent;
    expect(shown("lowShape")).toBe("Bell");
    expect(shown("highShape")).toBe("Shelf");

    shape("highShape").click();
    const options = Array.from(document.querySelectorAll<HTMLButtonElement>(".enum-picker-option"));
    expect(options.map((option) => option.querySelector(".enum-picker-option-label")!.textContent)).toEqual(["Shelf", "Bell", "High Cut"]);
    expect(options.every((option) => option.querySelector(".enum-picker-option-icon svg"))).toBe(true);
    // Three choices need no search box, which would bring up a tablet's keyboard.
    expect(document.querySelector(".enum-picker-search")).toBeNull();
    options[1].click();
    expect(document.querySelector(".enum-picker-popover")).toBeNull();
    expect(backing.writes.at(-1)).toEqual({ changed: { highShape: 1 }, commit: true });
    expect(shown("highShape")).toBe("Bell");
    expect(backing.params.lowShape).toBe(1);

    panel.resetToDefaults();
    expect(shown("lowShape")).toBe("Shelf");
    expect(shown("highShape")).toBe("Shelf");
  });

  it("uses whole-Hz steps in frequency inline editors", () => {
    const { bandsHost } = mountHost();
    new EqPanel({ bandsHost, canvas: null, idPrefix: "test" }, makeBinding().binding);
    bandsHost.querySelector<HTMLElement>('[data-knob-value="test_0_freq"]')!
      .dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    expect(bandsHost.querySelector<HTMLInputElement>(".knob-inline-editor")!.step).toBe("1");
  });

  it("routes the toggle through the binding and tells the host", () => {
    const { bandsHost, toggle, resetButton } = mountHost();
    const backing = makeBinding();
    const onChanged = vi.fn();
    new EqPanel({ bandsHost, canvas: null, toggle, resetButton, idPrefix: "test", onChanged }, backing.binding);

    toggle.checked = true;
    toggle.dispatchEvent(new Event("change"));

    expect(backing.isEnabled()).toBe(true);
    expect(onChanged).toHaveBeenCalled();
  });

  it("undims the bands the moment the toggle flips, without waiting for a render", () => {
    // A host that only refreshes its own chrome on change would otherwise
    // leave the panel showing a disabled EQ that is actually running.
    const { bandsHost, toggle, resetButton } = mountHost();
    new EqPanel({ bandsHost, canvas: null, toggle, resetButton, idPrefix: "test" }, makeBinding().binding);

    toggle.checked = true;
    toggle.dispatchEvent(new Event("change"));
    expect(bandsHost.classList.contains("is-eq-enabled")).toBe(true);

    toggle.checked = false;
    toggle.dispatchEvent(new Event("change"));
    expect(bandsHost.classList.contains("is-eq-enabled")).toBe(false);
  });

  it("resets every band to the topology's defaults in a single committed write", () => {
    const { bandsHost, toggle, resetButton } = mountHost();
    const backing = makeBinding({ lowGain: 9, lowMidFreq: 1500 });
    new EqPanel({ bandsHost, canvas: null, toggle, resetButton, idPrefix: "test" }, backing.binding);

    backing.writes.length = 0;
    resetButton.dispatchEvent(new Event("click"));

    expect(backing.writes).toHaveLength(1);
    expect(backing.writes[0].commit).toBe(true);

    const changed = backing.writes[0].changed;
    EQ_BAND_KEYS.slice(0, EQ_STANDARD_BANDS).forEach((keys, index) => {
      expect(changed[keys.gain]).toBe(0);
      expect(changed[keys.freq]).toBe(EQ_FREQ_DEFAULTS[index]);
      expect(changed[keys.q]).toBe(EQ_BAND_RANGES[index].qDefault);
    });
  });

  it("tolerates a host with no toggle, reset button or canvas", () => {
    document.body.innerHTML = `<div id="bands"></div>`;
    const bandsHost = document.getElementById("bands")!;
    expect(() => {
      const panel = new EqPanel({ bandsHost, canvas: null, idPrefix: "test" }, makeBinding().binding);
      panel.render();
      panel.destroy();
    }).not.toThrow();
  });

  it("does nothing at all without a bands host, rather than throwing", () => {
    expect(() => {
      new EqPanel({ bandsHost: null, canvas: null, idPrefix: "test" }, makeBinding().binding).render();
    }).not.toThrow();
  });
});

describe("EqPanel with a band picker", () => {
  const mount = (initial: Record<string, number> = {}) => {
    document.body.innerHTML = `<div id="picker"></div><div id="bands"></div><button id="reset"></button>`;
    const bandsHost = document.getElementById("bands")!;
    const picker = document.getElementById("picker")!;
    const backing = makeBinding(initial);
    const panel = new EqPanel(
      { bandsHost, bandPickerHost: picker, canvas: null, resetButton: document.getElementById("reset"), idPrefix: "test" },
      backing.binding,
    );
    const shown = () => Array.from(bandsHost.querySelectorAll<HTMLElement>(".eq-band"))
      .flatMap((band, index) => (band.hidden ? [] : [index]));
    const buttons = () => Array.from(picker.querySelectorAll<HTMLButtonElement>("[data-eq-band-button]"));
    return { bandsHost, picker, backing, panel, shown, buttons };
  };

  it("shows the four standard bands together, with no band buttons", () => {
    const { picker, shown } = mount();
    expect(shown()).toEqual([0, 1, 2, 3]);
    expect(picker.querySelector<HTMLElement>("[data-eq-band-strip]")!.hidden).toBe(true);
  });

  it("with more bands shows the picked one's controls", () => {
    const { picker, backing, shown, buttons } = mount();
    const count = picker.querySelector<HTMLSelectElement>("[data-eq-bands]")!;
    count.value = "2";
    count.dispatchEvent(new Event("change"));
    expect(backing.writes.at(-1)).toEqual({ changed: { bands: 2 }, commit: true });
    expect(buttons()).toHaveLength(8);
    expect(shown()).toEqual([0]);

    buttons()[6].click();
    expect(shown()).toEqual([6]);
    expect(buttons()[6].getAttribute("aria-pressed")).toBe("true");

    // Fewer bands than the one picked: the last that is left.
    count.value = "1";
    count.dispatchEvent(new Event("change"));
    expect(buttons()).toHaveLength(6);
    expect(shown()).toEqual([5]);
  });

  it("hides the gain of a cut and of a notch", () => {
    const { bandsHost } = mount({ bands: 2, lowShape: 2, band5Type: 5, band6Type: 1 });
    const gainHidden = (band: number) =>
      bandsHost.querySelectorAll<HTMLElement>(".eq-band")[band].querySelector<HTMLElement>(".eq-knob-control")!.hidden;
    expect([0, 1, 4, 5].map(gainHidden)).toEqual([true, false, true, false]);
  });

  it("flattens every band on reset, and keeps how many there are", () => {
    const { backing } = mount({ bands: 2, band8Type: 5, band7Gain: 4 });
    document.getElementById("reset")!.dispatchEvent(new Event("click"));
    expect(backing.params).toMatchObject({ bands: 2, band8Type: 0, band7Gain: 0 });
  });
});

describe("the curve's size", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("is followed while the EQ is open, as when a phone is turned", () => {
    let resized = (): void => {};
    const disconnect = vi.fn();
    vi.stubGlobal("ResizeObserver", class { constructor(callback: () => void) { resized = callback; } observe(): void {} disconnect = disconnect; });
    const { bandsHost } = mountHost();
    const canvas = document.createElement("canvas");
    const size = { width: 0, height: 0 };
    Object.defineProperty(canvas, "clientWidth", { get: () => size.width });
    Object.defineProperty(canvas, "clientHeight", { get: () => size.height });
    const context = new Proxy({}, {
      get: (_target, name) => (name === "measureText" ? () => ({ width: 10 }) : name === "createLinearGradient" ? () => ({ addColorStop: () => {} }) : () => {}),
      set: () => true,
    });
    canvas.getContext = (() => context) as unknown as typeof canvas.getContext;
    const panel = new EqPanel({ bandsHost, canvas, idPrefix: "test" }, makeBinding().binding);
    [[645, 77], [295, 160]].forEach(([width, height]) => {
      Object.assign(size, { width, height });
      resized();
      expect([canvas.width, canvas.height]).toEqual([width, height]);
    });
    panel.destroy();
    expect(disconnect).toHaveBeenCalled();
  });
});

describe("the curve's Q handles", () => {
  const bands = buildEqBandConfigsFromParams({ bands: 2 });
  const mountCurve = (onChange = () => {}, onCommit = () => {}) => {
    const canvas = document.createElement("canvas");
    Object.defineProperty(canvas, "clientWidth", { value: 600 });
    Object.defineProperty(canvas, "clientHeight", { value: 160 });
    const context = new Proxy({}, {
      get: (_target, name) => (name === "measureText" ? () => ({ width: 10 }) : name === "createLinearGradient" ? () => ({ addColorStop: () => {} }) : () => {}),
      set: () => true,
    });
    canvas.getContext = (() => context) as unknown as typeof canvas.getContext;
    const curve = new EqCurveInteraction(canvas, bands, onChange, onCommit);
    const handles = () => (curve as unknown as { handles: Array<{ bandIndex: number; type: string }> }).handles;
    return { curve, qBands: () => handles().filter((handle) => handle.type !== "main").map((handle) => handle.bandIndex), handles };
  };

  it("are there for no band until one is tapped, and then for that band alone", () => {
    const { curve, qBands, handles } = mountCurve();
    expect(handles()).toHaveLength(8);
    expect(qBands()).toEqual([]);
    curve.setSelectedBand(0, false);
    expect(qBands()).toEqual([]);
    curve.setSelectedBand(2, true);
    expect(qBands()).toEqual([2, 2]);
    curve.setSelectedBand(5, true);
    expect(qBands()).toEqual([5, 5]);
    curve.destroy();
  });

  it("a tap that wobbles picks the band and changes nothing; a drag moves it", () => {
    const onChange = vi.fn();
    const onCommit = vi.fn();
    const { curve, handles } = mountCurve(onChange, onCommit);
    const internals = curve as unknown as Record<"handlePointerDown" | "handlePointerMove" | "handlePointerUp", (e: unknown) => void>;
    const { x, y } = handles()[1] as unknown as { x: number; y: number };
    const at = (dx: number) => ({ pointerType: "mouse", button: 0, pointerId: 1, clientX: x + dx, clientY: y, preventDefault() {}, stopPropagation() {} });
    const gesture = (dx: number) => {
      internals.handlePointerDown(at(0));
      internals.handlePointerMove(at(dx));
      internals.handlePointerUp(at(dx));
    };
    gesture(2);
    expect(onChange).not.toHaveBeenCalled();
    expect(onCommit).not.toHaveBeenCalled();
    gesture(20);
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(onCommit).toHaveBeenCalledTimes(1);
    curve.destroy();
  });
});

describe("isEqShaping", () => {
  it("counts a gain, a cut or a notch on a band that plays", () => {
    expect(isEqShaping({})).toBe(false);
    expect(isEqShaping({ lowGain: 3 })).toBe(true);
    expect(isEqShaping({ lowShape: 2 })).toBe(true);
    expect(isEqShaping({ band5Type: 5 })).toBe(false);
    expect(isEqShaping({ band5Type: 5, bands: 1 })).toBe(true);
  });
});

describe("EqPanel spectrum", () => {
  let sent: Array<{ type: string; scope?: string; nodeId?: string }>;

  beforeEach(() => {
    sent = [];
    window.IPlugSendMsg = (payload: string) => {
      sent.push(JSON.parse(payload) as { type: string });
    };
  });

  afterEach(() => {
    delete window.IPlugSendMsg;
  });

  it("taps its source's node while the curve is up, and lets go when destroyed", () => {
    vi.useFakeTimers();
    try {
      const { bandsHost } = mountHost();
      const canvas = document.createElement("canvas");
      // jsdom has no IntersectionObserver, so the panel treats its curve as always on screen.
      const panel = new EqPanel(
        { bandsHost, canvas, idPrefix: "test", spectrumSource: () => ({ scope: "post", nodeId: "global_eq" }) },
        makeBinding().binding,
      );
      expect(sent).toEqual([{ type: "setSpectrumWatch", scope: "post", nodeId: "global_eq" }]);

      panel.destroy();
      vi.advanceTimersByTime(1000);
      expect(sent.at(-1)).toEqual({ type: "setSpectrumWatch" });
    } finally {
      vi.useRealTimers();
    }
  });

  it("asks for nothing without a source", () => {
    const { bandsHost } = mountHost();
    new EqPanel({ bandsHost, canvas: document.createElement("canvas"), idPrefix: "test" }, makeBinding().binding);
    expect(sent).toEqual([]);
  });
});

describe("the curve's engine query", () => {
  it("describes the bands as the parametric EQ's parameters, a bell shape as 1", () => {
    const bands = buildEqBandConfigsFromParams({ lowGain: 4, lowMidFreq: 600, highShape: 1, highQ: 2 });
    const query = parametricEqResponseQuery(bands);
    expect(query.effectType).toBe("eq_parametric");
    expect(query.params).toMatchObject({ lowGain: 4, lowShape: 0, lowMidFreq: 600, highShape: 1, highQ: 2 });
    expect(query.params.bands).toBe(0);
    expect(buildEqBandConfigsFromParams(query.params)).toEqual(bands);
  });

  it("carries the extra bands and their types", () => {
    const bands = buildEqBandConfigsFromParams({ bands: 2, lowShape: 2, band5Type: 3, band8Type: 5, band8Freq: 3300 });
    expect(bands.map((band) => band.type))
      .toEqual(["lowCut", "bell", "bell", "highShelf", "lowCut", "bell", "bell", "notch"]);
    const query = parametricEqResponseQuery(bands);
    expect(query.params).toMatchObject({ bands: 2, lowShape: 2, band5Type: 3, band8Type: 5, band8Freq: 3300 });
    expect(buildEqBandConfigsFromParams(query.params)).toEqual(bands);
  });

  it("passes the graphic EQ's parameters through, leaving out any that are not numbers", () => {
    expect(graphicEqResponseQuery({ bandCount: 5, band1Gain: 3, band2Gain: undefined, band3Gain: Number.NaN }))
      .toEqual({ effectType: "eq_graphic", params: { bandCount: 5, band1Gain: 3 } });
  });
});

describe("parametric EQ curve limits", () => {
  it("defaults to shelves and draws independently selected bells, matching the DSP", () => {
    expect(buildEqBandConfigsFromParams({}).map((band) => band.type))
      .toEqual(["lowShelf", "bell", "bell", "highShelf"]);
    expect(buildEqBandConfigsFromParams({ lowShape: 1 }).map((band) => band.type))
      .toEqual(["bell", "bell", "bell", "highShelf"]);
    expect(buildEqBandConfigsFromParams({ highShape: 1 }).map((band) => band.type))
      .toEqual(["lowShelf", "bell", "bell", "bell"]);
    expect(buildEqBandConfigsFromParams({ lowShape: 1, highShape: 1 }).every((band) => band.type === "bell")).toBe(true);
    expect(buildEqBandConfigsFromParams({ lowShape: NaN, highShape: Infinity }).map((band) => band.type))
      .toEqual(["lowShelf", "bell", "bell", "highShelf"]);
  });

  // ParametricEQEffect clamps each band to ±12 dB and to its own frequency range; a curve
  // allowing more drew a +18 that played at +12, and a saved 3 kHz high shelf at 4 kHz.
  it("are the engine's: ±12 dB and its band frequency ranges", () => {
    expect(EQ_BAND_RANGES.map((range) => [range.freqMin, range.freqMax]))
      .toEqual([[20, 500], [100, 2000], [500, 8000], [2000, 16000], ...Array.from({ length: 4 }, () => [20, 20000])]);

    const configs = buildEqBandConfigsFromParams({ lowGain: 18, lowMidFreq: 150, highMidFreq: 600, highFreq: 3000 });
    expect(configs.map((band) => [band.gainMin, band.gainMax])).toEqual([[-12, 12], [-12, 12], [-12, 12], [-12, 12]]);
    expect(configs[0].gainDb).toBe(12);
    expect(configs.slice(1).map((band) => band.freq)).toEqual([150, 600, 3000]);
  });
});
