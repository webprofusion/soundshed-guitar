/**
 * The catalogue of addresses the MIDI panel's target picker offers a custom slot, and the
 * label a slot gets from its address. Split from automationPanel.ts, which renders the panel.
 */

import { bypassTargetLabel } from "./midiMapping.js";
import type { AutomationTargetOption, AutomationTargetSection } from "./midiMapping.js";
import { BUILTIN_EFFECTS, EffectTypeRegistry, type EffectTypeInfo } from "./presetV2.js";
import { getActivePresetForRender } from "./state.js";
import type { AutomationRegistryEntry } from "./types.js";
import { tr } from "./i18n.js";

/** The section's heading. */
export function targetSectionLabel(section: AutomationTargetSection): string {
  switch (section) {
    case "current": return tr("common.current");
    case "preset": return tr("midi.inThisPreset");
    case "app": return tr("midi.appControls");
    default: return tr("midi.allEffects");
  }
}

function offersTargets(effect: EffectTypeInfo): boolean {
  return effect.catalogHidden !== true && effect.parameters.length > 0;
}

function effectTargets(effect: EffectTypeInfo, group: string, section: AutomationTargetSection): AutomationTargetOption[] {
  const name = effect.displayName || effect.type;
  return [
    // Both senses of on/off: "enabled" turns the effect on with 127, "bypassed" turns it off.
    ...(["enabled", "bypassed"] as const).map((key) => ({ address: `node.${effect.type}.${key}`, label: bypassTargetLabel(name, key), group, section })),
    ...effect.parameters.map((param) => ({ address: `node.${effect.type}.${param.key}`, label: `${name}: ${param.name || param.key}`, group, section })),
  ];
}

const APP_GROUPS: ReadonlyArray<{ prefix: string; name: () => string }> = [
  { prefix: "global.", name: () => tr("midi.global") },
  { prefix: "scene.", name: () => tr("common.scenes") },
  { prefix: "stomp.", name: () => tr("setlist.stompPads") },
  { prefix: "setlist.preset", name: () => tr("setlist.pads") },
  { prefix: "setlist.", name: () => tr("common.setlist") },
  { prefix: "preset.", name: () => tr("common.presets") },
  { prefix: "", name: () => tr("common.other") },
];

/**
 * Every address a custom slot can point at, by section: each effect type in the playing preset once,
 * the app's own controls, then every effect. BuildTargetOptions in core/src/uiclient/Automation is
 * the same list.
 */
export function buildTargetOptions(registry: AutomationRegistryEntry[]): AutomationTargetOption[] {
  const inPreset = [...new Set((getActivePresetForRender()?.graph?.nodes ?? []).map((node) => node.type))]
    .map((type) => EffectTypeRegistry.get(type))
    .filter((effect): effect is EffectTypeInfo => Boolean(effect && offersTargets(effect)));

  const groupOf = (address: string) => APP_GROUPS.find((group) => address.startsWith(group.prefix))!;
  const app = APP_GROUPS.flatMap((group) => registry
    .filter((entry) => groupOf(entry.address) === group)
    .map((entry): AutomationTargetOption => ({ address: entry.address, label: entry.label, group: group.name(), section: "app" })));

  // The chain's Input and Output are in no effect list, but "MIDI Learn…" on their trim points a
  // slot at them, which the picker has to be able to show.
  const boundaries = BUILTIN_EFFECTS.flatMap((routing) => routing.parameters.map((param): AutomationTargetOption => ({
    address: `node.${routing.type}.${param.key}`,
    label: `${routing.displayName || routing.type}: ${param.name || param.key}`,
    group: tr("common.signalChain"),
    section: "app",
  })));

  const effects = EffectTypeRegistry.getAll().filter(offersTargets).sort((a, b) =>
    (a.category || "").localeCompare(b.category || "") || (a.displayName || a.type).localeCompare(b.displayName || b.type));

  return [
    ...inPreset.flatMap((effect) => effectTargets(effect, effect.displayName || effect.type, "preset")),
    ...app,
    ...boundaries,
    ...effects.flatMap((effect) => effectTargets(effect, effect.category || tr("common.effects"), "effects")),
  ];
}

/** The label a slot pointed at `address` gets when the user gives it none. */
export function deriveLabel(address: string, registry: AutomationRegistryEntry[]): string {
  const entry = registry.find((e) => e.address === address);
  if (entry) return entry.label;

  const nodeMatch = address.match(/^node\.([^.]+)\.(.+)$/);
  if (nodeMatch) {
    const eff = EffectTypeRegistry.get(nodeMatch[1]);
    const effName = eff?.displayName || nodeMatch[1];
    if (nodeMatch[2] === "bypassed" || nodeMatch[2] === "bypass" || nodeMatch[2] === "enabled") {
      return bypassTargetLabel(effName, nodeMatch[2]);
    }
    const param = eff?.parameters.find((p) => p.key === nodeMatch[2]);
    const paramName = param?.name || nodeMatch[2];
    return `${effName}: ${paramName}`;
  }
  return tr("common.custom");
}
