import type {
  GraphNode,
} from "../types.js";
import { showPrompt } from "../dialogs.js";
import { showNotification } from "../notifications.js";
import { getNodeEffectInfo } from "../presetV2.js";
import { saveCurrentCustomEffect } from "../customEffects.js";
import { getNodeCategory } from "./nodeTypes.js";
import { getLinkedCustomEffectEntry, getNodeDisplayName, hasCustomEffectModuleSelection } from "./nodeLabels.js";
import { tr } from "../i18n.js";
export async function promptSaveCurrentCustomEffect(node: GraphNode, applyToNode: boolean): Promise<void> {
  if (!hasCustomEffectModuleSelection(node)) {
    showNotification(tr("customEffects.customEffectSaveFailed"), tr("customEffects.selectAWasmModuleFirst"));
    return;
  }

  const linkedEntry = getLinkedCustomEffectEntry(node);
  const typeInfo = getNodeEffectInfo(node);

  const suggestedName = linkedEntry?.name
    || getNodeDisplayName(node)
    || typeInfo?.displayName
    || tr("common.customEffect");
  const rawName = await showPrompt(tr("common.name"), suggestedName, { title: tr("customEffects.saveCustomEffect"), required: true });
  if (rawName === null) {
    return;
  }

  const name = rawName.trim();
  if (!name) {
    showNotification(tr("customEffects.customEffectSaveFailed"), tr("customEffects.aNameIsRequired"));
    return;
  }

  const suggestedCategory = linkedEntry?.category
    || getNodeCategory(node)
    || typeInfo?.category
    || "utility";
  const rawCategory = await showPrompt(tr("common.category"), suggestedCategory, { title: tr("customEffects.saveCustomEffect") });
  if (rawCategory === null) {
    return;
  }

  const descriptionDefault = linkedEntry?.description ?? typeInfo?.description ?? "";
  const rawDescription = await showPrompt(tr("common.description"), descriptionDefault, { title: tr("customEffects.saveCustomEffect"), multiline: true });
  if (rawDescription === null) {
    return;
  }

  saveCurrentCustomEffect(node.id, {
    ...(linkedEntry?.id ? { id: linkedEntry.id } : {}),
    name,
    category: rawCategory.trim() || suggestedCategory,
    description: rawDescription.trim(),
    origin: linkedEntry?.origin ?? "imported",
  }, applyToNode);
}
