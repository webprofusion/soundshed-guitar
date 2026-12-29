/**
 * The parameters a node's panel has controls for, a blend node's mapped knobs first. The params
 * panel and the layout designer's live preview both draw from these.
 */

import type { BlendParamDef } from "../../blendUtils.js";
import { EffectGuids } from "../../effectGuids.js";
import { formatParamLabel } from "../../parameterControlMarkup.js";
import { EffectTypeRegistry, getNodeEffectInfo } from "../../presetV2.js";
import { computeBlendParamRange, getBlendKnobBinding, getBlendState, type BlendParamRange } from "../../signalPathBlend.js";
import type { GraphNode } from "../../types.js";

export interface NodeParamDefs {
  paramDefs: BlendParamDef[];
  /** Each mapped knob's range, by its key. Empty for a node that is not a blend. */
  blendParamRanges: Map<string, BlendParamRange>;
}

export function nodeParamDefs(node: GraphNode): NodeParamDefs {
  // The graphic EQ draws its bands itself.
  const paramDefs: BlendParamDef[] = EffectTypeRegistry.resolve(node.type) === EffectGuids.kEqGraphic
    ? []
    : getNodeEffectInfo(node)?.parameters || [];
  const blendParamRanges = new Map<string, BlendParamRange>();
  const blendState = getBlendState(node);
  if (!blendState) return { paramDefs, blendParamRanges };

  const blendParamDefs = blendState.paramIds.map((paramId) => {
    const range = computeBlendParamRange(paramId, blendState.mappings, node.params[paramId]);
    blendParamRanges.set(paramId, range);
    return {
      key: paramId,
      name: range.spec?.label ?? formatParamLabel(paramId),
      default: range.defaultValue,
      min: range.min,
      max: range.max,
      unit: "amount",
      step: 0.1,
      blend: getBlendKnobBinding(paramId, blendState),
    };
  });
  // With no model captured at any setting there are no mapped knobs, and the Blend sweep
  // is what picks the model, so it stays.
  const nonBlendParams = blendParamDefs.length
    ? paramDefs.filter((paramDef) => paramDef.key !== "blend")
    : paramDefs;
  return { paramDefs: [...blendParamDefs, ...nonBlendParams], blendParamRanges };
}
