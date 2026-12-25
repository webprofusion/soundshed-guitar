/**
 * The folders the save dialog offers, and the one it starts on. No DOM and no uiState, and the same
 * answer in all three UIs (data/logic-cases.json, saveFolders).
 */

import type { PresetFolder } from "../types.js";
import { sortPresetFoldersAlphabetically } from "./folders.js";

/** A factory pack's own folder. An update rebuilds the pack, so the player's presets do not belong there. */
export function isFactoryFolderId(folderId: string): boolean {
  return folderId.startsWith("factory-archive::") || folderId.startsWith("factory-archive-folder::");
}

export interface SaveFolderChoices {
  /** Top to bottom; `depth` is how far a folder steps in under another that is listed. */
  folders: Array<{ id: string; name: string; depth: number }>;
  /** Empty for no folder. */
  selected: string;
}

/**
 * The player's folders, never a factory pack's, unless the preset being changed is already in one.
 * It starts on that preset's folder. A new copy, or a preset in no folder, starts on the folder last
 * saved to while that is still there, else on none.
 */
export function saveFolderChoices(tree: readonly PresetFolder[], presetId: string | null, lastFolderId: string): SaveFolderChoices {
  const choices: SaveFolderChoices = { folders: [], selected: "" };
  const walk = (folders: readonly PresetFolder[], depth: number): void => {
    for (const folder of folders) {
      const holdsPreset = presetId !== null && (folder.presetIds ?? []).includes(presetId);
      const listed = holdsPreset || !isFactoryFolderId(folder.id);
      if (holdsPreset) choices.selected = folder.id;
      if (listed) choices.folders.push({ id: folder.id, name: folder.name, depth });
      walk(folder.children ?? [], listed ? depth + 1 : depth);
    }
  };
  walk(sortPresetFoldersAlphabetically([...tree]), 0);
  if (!choices.selected && !isFactoryFolderId(lastFolderId) && choices.folders.some((folder) => folder.id === lastFolderId)) {
    choices.selected = lastFolderId;
  }
  return choices;
}
