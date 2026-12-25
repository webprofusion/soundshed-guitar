/**
 * The library popover's tabs: Presets and Multi-Rig (with the feature on).
 */

import {
  presetLibraryMultiRigPanel,
  presetLibraryMultiRigTab,
  presetLibraryPresetsPanel,
  presetLibraryPresetsTab,
  presetLibraryTabs,
  presetSortSelect,
  presetSourceFilter,
} from "./dom.js";

export type PresetLibraryTab = "presets" | "multiRig";

let currentTab: PresetLibraryTab = "presets";
let initialized = false;

export function getPresetLibraryTab(): PresetLibraryTab {
  return currentTab;
}

export function selectPresetLibraryTab(tab: PresetLibraryTab): void {
  currentTab = tab;

  const buttons: Array<[HTMLElement | null, PresetLibraryTab]> = [
    [presetLibraryPresetsTab, "presets"],
    [presetLibraryMultiRigTab, "multiRig"],
  ];
  for (const [button, id] of buttons) {
    button?.classList.toggle("active", id === tab);
    button?.setAttribute("aria-selected", String(id === tab));
  }

  if (presetLibraryPresetsPanel) {
    presetLibraryPresetsPanel.hidden = tab !== "presets";
  }
  if (presetLibraryMultiRigPanel) {
    presetLibraryMultiRigPanel.hidden = tab !== "multiRig";
  }
  // Neither applies to the saved Multi-Rigs.
  for (const control of [presetSourceFilter, presetSortSelect]) {
    if (control) control.hidden = tab !== "presets";
  }
}

/** The tab row shows whenever there is more than one tab (Multi-Rig on). */
export function syncPresetLibraryTabsVisibility(multiRigEnabled: boolean): void {
  if (presetLibraryTabs) {
    presetLibraryTabs.hidden = !multiRigEnabled;
    presetLibraryTabs.setAttribute("aria-hidden", String(!multiRigEnabled));
  }
  if (!multiRigEnabled && currentTab === "multiRig") {
    selectPresetLibraryTab("presets");
  } else {
    selectPresetLibraryTab(currentTab);
  }
}

/**
 * Binds the Presets tab (the Multi-Rig tab is bound by multiPresetMixer.ts, which owns that list).
 */
export function initPresetLibraryTabs(isMultiRigEnabled: () => boolean): void {
  if (initialized) {
    return;
  }
  initialized = true;
  presetLibraryPresetsTab?.addEventListener("click", () => selectPresetLibraryTab("presets"));
  syncPresetLibraryTabsVisibility(isMultiRigEnabled());
}
