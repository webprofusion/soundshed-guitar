/** Opens Tones > Your Presets on the presets a name finds, whatever folder they are in. */

import { switchMainPanel } from "../navigation.js";
import { setPresetSearch } from "./filter.js";
import { setActivePresetFolder } from "./folderControls.js";
import { PRESET_FOLDER_ALL_ID } from "./sorting.js";

export function showPresetsNamed(name: string): void {
  setPresetSearch(name);
  setActivePresetFolder(PRESET_FOLDER_ALL_ID);
  switchMainPanel("tones-local");
}
