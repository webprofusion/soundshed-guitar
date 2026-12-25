/**
 * The two levels of tab in this panel: equipment (the sections down the side) and the sub-tabs
 * inside a section (UI, DSP Performance).
 *
 * Resolving a tab id is separate from activating one because a saved view can name a tab that is
 * no longer there; the resolver picks the fallback.
 */

import { flushShownViews } from "../deferredView.js";
import { scheduleDSPPerformancePlotUpdate } from "../dspPerformancePlot.js";
import { updateSignalDiagnosticsView } from "../views.js";
import { equipmentTabButtons, equipmentTabPanels } from "./dom.js";
import { getNavigationViewState } from "../navigationState.js";
import { updateSettingsViewState } from "./viewState.js";

let equipmentTabsInitialized = false;

/**
 * Section tabs that became sub-tabs: Features moved under UI. A saved view or a link that
 * names the old tab opens the section it is in now, on its sub-tab.
 */
const MOVED_EQUIPMENT_TABS: Record<string, { tab: string; subTabs: string; subTab: string }> = {
  features: { tab: "ui", subTabs: "ui", subTab: "features" },
};

/** Where the app has devices to choose they come first; in a plugin the host has them, so General does. */
let ownsAudioDevices = true;

const firstEquipmentTab = (): string => (ownsAudioDevices ? "audio-midi" : "settings");

/** Puts the page people come for first, and opens Settings on it until the player has chosen a tab. */
export function arrangeEquipmentTabs(hasAudioDevices: boolean): void {
  ownsAudioDevices = hasAudioDevices;
  const tab = (id: string) => equipmentTabButtons.find((button) => (button as HTMLElement).dataset.equipmentTab === id);
  const [first, second] = hasAudioDevices ? [tab("audio-midi"), tab("settings")] : [tab("settings"), tab("audio-midi")];
  if (first && second && first.nextElementSibling !== second) {
    second.before(first);
  }
  if (!getNavigationViewState().settings?.equipmentTab) {
    showEquipmentTab(firstEquipmentTab());
  }
}

export function resolveEquipmentTabId(preferredTabId: string): string {
  const tabs = ["settings", "audio-midi", "performance", "ui", "help"];
  const wantedTabId = MOVED_EQUIPMENT_TABS[preferredTabId]?.tab ?? preferredTabId;
  return tabs.includes(wantedTabId) ? wantedTabId : firstEquipmentTab();
}

export function initEquipmentTabs(): void {
  if (equipmentTabsInitialized) {
    return;
  }
  equipmentTabsInitialized = true;
  equipmentTabButtons.forEach((button) => {
    button.addEventListener("click", () => {
      const tabId = (button as HTMLElement).dataset.equipmentTab ?? "settings";
      activateEquipmentTab(tabId);
    });
  });
  initSettingsSubTabs();
  showEquipmentTab(firstEquipmentTab());
}

/**
 * The sub-tabs inside a section: a `[data-sub-tabs="<group>"]` bar of
 * `.settings-sub-tab-btn[data-sub-tab]` buttons, and `[data-sub-panel]` panels beside it.
 */
function initSettingsSubTabs(): void {
  document.querySelectorAll<HTMLElement>("[data-sub-tabs]").forEach((bar) => {
    const group = bar.dataset.subTabs ?? "";
    bar.querySelectorAll<HTMLElement>(".settings-sub-tab-btn").forEach((button) => {
      button.addEventListener("click", () => activateSettingsSubTab(group, button.dataset.subTab ?? ""));
    });
  });
}

export function activateSettingsSubTab(group: string, tabId: string): void {
  const bar = document.querySelector<HTMLElement>(`[data-sub-tabs="${group}"]`);
  const section = bar?.parentElement;
  if (!bar || !section) {
    return;
  }

  const buttons = Array.from(bar.querySelectorAll<HTMLElement>(".settings-sub-tab-btn"));
  if (!buttons.some((button) => button.dataset.subTab === tabId)) {
    return;
  }

  buttons.forEach((button) => {
    const isActive = button.dataset.subTab === tabId;
    button.classList.toggle("active", isActive);
    button.setAttribute("aria-selected", isActive ? "true" : "false");
  });

  Array.from(section.children).forEach((child) => {
    const panel = child as HTMLElement;
    if (panel.dataset.subPanel === undefined) {
      return;
    }
    const isMatch = panel.dataset.subPanel === tabId;
    panel.classList.toggle("active", isMatch);
    panel.toggleAttribute("hidden", !isMatch);
  });

  if (group === "performance" && tabId === "diagnostics") {
    scheduleDSPPerformancePlotUpdate();
    updateSignalDiagnosticsView();
  }

  flushShownViews();
}

export function activateEquipmentTab(tabId: string): void {
  const moved = MOVED_EQUIPMENT_TABS[tabId];
  if (moved) {
    activateSettingsSubTab(moved.subTabs, moved.subTab);
  }
  const resolvedTabId = resolveEquipmentTabId(tabId);
  showEquipmentTab(resolvedTabId);
  updateSettingsViewState({ equipmentTab: resolvedTabId });
}

/** Shows a tab without remembering it as the player's choice. */
function showEquipmentTab(resolvedTabId: string): void {
  equipmentTabButtons.forEach((button) => {
    const isActive = (button as HTMLElement).dataset.equipmentTab === resolvedTabId;
    button.classList.toggle("active", isActive);
    button.setAttribute("aria-selected", isActive ? "true" : "false");
  });

  equipmentTabPanels.forEach((panel) => {
    const isMatch = (panel as HTMLElement).id === `equipment-tab-${resolvedTabId}`;
    panel.classList.toggle("active", isMatch);
    panel.toggleAttribute("hidden", !isMatch);
  });

  if (resolvedTabId === "performance") {
    scheduleDSPPerformancePlotUpdate();
    updateSignalDiagnosticsView();
  }

  flushShownViews();
}
