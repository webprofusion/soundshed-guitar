/**
 * The answers all three UIs must agree on (data/logic-cases.json), as the web UI gives them.
 * Nano Q's are checked by core/tests/LogicCasesTests.cpp and Rune's by nano-rune/src/logic_cases.rs.
 */
import { describe, expect, it } from "vitest";
import cases from "../data/logic-cases.json";
import { describeBlendMix, selectBlendMix, type BlendModelMapping } from "../ts/blendUtils.js";
import { formatFlyoutParamValue } from "../ts/flyoutParamControls.js";
import { formatParamValue, knobValueFormatter } from "../ts/paramValueFormat.js";
import type { ParamTaper } from "../ts/paramTaper.js";
import { setlistPadCount } from "../ts/setlistPads/model.js";
import { stompPads } from "../ts/setlistPads/liveRows.js";
import { FADER_SPECS } from "../ts/practiceTool/faders.js";
import { saveFolderChoices } from "../ts/presets/saveFolders.js";
import { presetMatchesSearch, presetSearchWords } from "../ts/presets/search.js";
import { normalizePresetSort, sortPresets } from "../ts/presets/sorting.js";
import { offeredPresetTags } from "../ts/presets/tagFilter.js";
import type { ParameterDef } from "../ts/presetV2.js";
import { normaliseLicenceId } from "../ts/remoteResources.js";
import { compareNames } from "../ts/resourceBrowser/nameOrder.js";
import { LAYOUT_PREFERENCES_SETTING, customLayoutEntryFor } from "../ts/layoutPreferences.js";
import { uiState } from "../ts/state.js";
import { inputHeardBy } from "../ts/inputMode.js";
import { suggestTags } from "../ts/resourceBrowser/tagSuggestions.js";
import { formatTone3000CompactCount } from "../ts/tone3000DiscoverModel.js";
import { suggestPresetCopyName } from "../ts/presets/copyName.js";
import { isFactoryProvider } from "../ts/resourceBrowser/factoryProvider.js";
import { describeLibraryFilter, parseSavedLibraryFilters } from "../ts/tonesPanel/savedFilters.js";
import { describeTone3000Licence } from "../ts/tone3000TonePageModel.js";
import { chainOrder } from "../ts/signalPath/graph.js";
import type { AppSettingValue, Setlist, SignalGraph } from "../ts/types.js";
import { formatCents, fretReading, intonationAdvice, intonationQuality, stringAdvice } from "../ts/tunerIntonation.js";

type ParamCase = { unit: string; min: number; max: number; step?: number; labels?: string[]; logTaper?: boolean; value: number; text: string; flyout: string };

describe("shared logic cases", () => {
  it.each(cases.setlistPadCount)("setlist pads: $name", ({ chosen, slots, pads }) => {
    expect(setlistPadCount(chosen, { id: "s", name: "S", slots: slots.map((presetId) => ({ presetId })) } as unknown as Setlist)).toBe(pads);
  });

  it.each(cases.chainOrder)("chain order: $name", ({ nodes, edges, order, ...routing }) => {
    const graph = {
      nodes: ["__input__", "__output__", ...Object.values(routing).slice(1), ...nodes].map((id) => ({ id, type: id })),
      edges: edges.map(([from, to, fromPort]) => ({ from, to, fromPort })),
    } as unknown as SignalGraph;
    expect(chainOrder(graph).map((node) => node.id).filter((id) => nodes.includes(id))).toEqual(order);
  });

  it.each(cases.stomps)("stomps: $name", ({ nodes, stomps }) => {
    expect(stompPads(nodes)).toEqual(stomps);
  });

  it.each(cases.customLayout.cases)("custom layout: $name", ({ layouts, defaults, rules, uses }) => {
    const byEffectType = Object.fromEntries(Object.entries(layouts).map(([key, ids]) => [
      key,
      ids.map((layoutId) => ({ layoutId, isDefault: false, layout: { name: layoutId } })),
    ]));
    uiState.layoutLibrary = { byEffectType, defaults, images: [] } as unknown as typeof uiState.layoutLibrary;
    uiState.appSettings = { [LAYOUT_PREFERENCES_SETTING]: rules };
    const context = { effectType: "amp", blendId: "b1", matchText: "vox ac30 top boost", presetId: "p1" };
    expect(customLayoutEntryFor(context)?.layoutId ?? null).toBe(uses);
  });

  it.each(cases.names as Array<[string, string, number]>)("lists %j against %j", (a, b, order) => {
    expect(Math.sign(compareNames(a, b))).toBe(order);
    expect(Math.sign(compareNames(b, a))).toBe(order === 0 ? 0 : -order);
  });

  it.each(cases.paramValues as ParamCase[])("shows $value $unit as $text", (param) => {
    const taper: ParamTaper | undefined = param.logTaper ? "log" : undefined;
    const knob = document.createElement("div");
    Object.assign(knob.dataset, { min: String(param.min), unit: param.unit, labels: (param.labels ?? []).join("|") });
    if (param.step !== undefined) knob.dataset.step = String(param.step);
    if (taper) knob.dataset.taper = taper;
    const shown = param.unit === "toggle"
      ? formatParamValue(param.value, param.unit, param.labels, taper, param.min, param.step)
      : knobValueFormatter(knob)(param.value);
    expect(shown).toBe(param.text);
    const def = { key: "p", name: "P", default: 0, ...param } as ParameterDef;
    expect(formatFlyoutParamValue(param.value, def)).toBe(param.flyout);
  });

  it.each(cases.recorderInput)("a recording in $mode, running $effectiveMode, hears $hears", (input) => {
    expect(inputHeardBy(input.mode, input.effectiveMode, input.hostControlled)).toBe(input.hears);
  });

  it.each(cases.licences as Array<[string, string, string]>)("reads the licence %j", (raw, id, text) => {
    expect(normaliseLicenceId(raw) ?? "").toBe(id);
    expect(describeTone3000Licence(raw) ?? "").toBe(text);
  });

  it.each(cases.counts as Array<[number, string]>)("shortens %d", (count, text) => {
    expect(formatTone3000CompactCount(count)).toBe(text);
  });

  it("shows and reads the Practice Tool's faders", () => {
    type Fader = keyof typeof FADER_SPECS;
    for (const [fader, value, text] of cases.faders.format as Array<[Fader, number, string]>) {
      expect(FADER_SPECS[fader].format(value), `${fader} ${value}`).toBe(text);
    }
    for (const [fader, text, value] of cases.faders.parse as Array<[Fader, string, number | null]>) {
      const spec = FADER_SPECS[fader];
      const read = spec.parse(text);
      const clamped = read === null ? null : Math.min(spec.max, Math.max(spec.min, read));
      if (value === null) expect(clamped, `${fader} ${text}`).toBeNull();
      else expect(clamped, `${fader} ${text}`).toBeCloseTo(value, 9);
    }
  });

  it("reads intonation", () => {
    const { quality, fret, cents, advice, string } = cases.intonation;
    for (const [off, verdict] of quality as Array<[number, string]>) expect(intonationQuality(off), String(off)).toBe(verdict);
    for (const reading of fret as Array<{ open: number; heard: number; fret: number | null; cents?: number }>) {
      const read = fretReading(reading.open, reading.heard);
      expect(read?.fret ?? null).toBe(reading.fret);
      if (read) expect(read.cents).toBeCloseTo(reading.cents ?? 0, 2);
    }
    for (const [value, text] of cents as Array<[number, string]>) expect(formatCents(value)).toBe(text);
    for (const [at, off, text] of advice as Array<[number, number, string]>) expect(intonationAdvice(at, off)).toBe(text);
    for (const { frets, says } of string) {
      expect(stringAdvice(frets.map((f) => ({ ...f, quality: intonationQuality(f.cents) })))).toEqual(says);
    }
  });

  it.each(cases.blendMix)("plays a blend: $name", ({ mappings, target, blend, snap, plays }) => {
    const models = mappings.map((mapping, index) => ({ id: `m${index}`, ...mapping })) as BlendModelMapping[];
    const mix = selectBlendMix(models, target as unknown as Record<string, number>, blend, snap ? "snap" : "interpolate");
    const heard = mix ? [[mix.primary, mix.primaryWeight], ...(mix.secondary === null ? [] : [[mix.secondary, mix.secondaryWeight]])] : [];
    expect(heard.map(([index, weight]) => [index, Math.round(weight * 100)])).toEqual(plays);
    if (!mix) {
      expect(describeBlendMix(models, {}, blend, "interpolate", (id) => id).name).toBe("—");
    }
  });

  it.each(cases.suggestedTags)("suggests tags for $subject.name", ({ subject, known, siblings, tags }) => {
    expect(suggestTags(subject, known, siblings)).toEqual(tags);
  });

  it.each(cases.suggestedNames as [string, string[], string][])("names a copy of %j beside %j: %j", (name, taken, suggested) => {
    expect(suggestPresetCopyName(name, taken)).toBe(suggested);
  });

  it.each(cases.factoryProviders as [string, boolean][])("knows what comes with the app: %j is %j", (provider, factory) => {
    expect(isFactoryProvider(provider)).toBe(factory);
  });

  it.each(cases.savedFilters)("reads saved filters: $says", ({ setting, reads, says }) => {
    const filters = parseSavedLibraryFilters(setting as unknown as AppSettingValue);
    expect(filters).toEqual(reads);
    expect(filters.map(describeLibraryFilter)).toEqual(says);
  });

  it.each(cases.presetTagFilter)("offers the preset tags worth pressing: $name", ({ tags, chosen, offers }) => {
    expect(offeredPresetTags(tags.map((entry) => ({ tags: entry })), new Set(chosen)).map(({ tag, count }) => [tag, count])).toEqual(offers);
  });

  it.each(cases.presetSort)("orders presets: $name", ({ sort, recents, presets, order }) => {
    const ratings = new Map(presets.map(([id, , rating]) => [id as string, rating as number]));
    const input = presets.map(([id, name]) => ({ id: id as string, name: name as string }));
    const sorted = sortPresets(input, normalizePresetSort(sort), (id) => ratings.get(id) || null, recents);
    expect(sorted.map((preset) => preset.id)).toEqual(order);
    expect(input.map((preset) => preset.id)).toEqual(presets.map(([id]) => id));
  });

  it.each(cases.saveFolders.cases)("offers folders to save in: $name", ({ presetId, last, offers, selected }) => {
    const choices = saveFolderChoices(cases.saveFolders.tree, presetId, last);
    expect(choices.folders.map((folder) => [folder.id, folder.depth])).toEqual(offers);
    expect(choices.selected).toBe(selected);
  });

  it.each(cases.presetSearch.cases)("searches a preset for \"$query\"", ({ query, finds }) => {
    expect(presetMatchesSearch(cases.presetSearch.preset, presetSearchWords(query))).toBe(finds);
  });
});
