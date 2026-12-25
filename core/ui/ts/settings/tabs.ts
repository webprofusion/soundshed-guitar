/**
 * The levels of tab in this panel — equipment (the sections down the side), the
 * sub-tabs inside a section (UI, DSP Performance), library, and the advanced
 * sub-tabs — and the feature flags that decide which of them exist.
 *
 * Resolving a tab id is separate from activating one because a tab can be
 * disabled while it is the one being restored; the resolver picks the fallback.
 */

import { initBlendManager, renderBlendList } from "../blendManager.js";
import { postMessage } from "../bridge.js";
import { flushShownViews } from "../deferredView.js";
import { initCompositeEditor, renderCompositeList } from "../compositeEditor.js";
import { Features, areAdvancedLibraryFeaturesEnabled, isFeatureEnabled } from "../featureFlags.js";
import { initLayoutManager, renderLayoutList } from "../layoutManager.js";
import { scheduleDSPPerformancePlotUpdate } from "../dspPerformancePlot.js";
import { updateSignalDiagnosticsView } from "../views.js";
import { equipmentTabButtons, equipmentTabPanels, libraryTabButtons, libraryTabPanels } from "./dom.js";
import { getNavigationViewState } from "../navigationState.js";
import { isSettingsViewStateSuppressed, updateSettingsViewState } from "./viewState.js";

let equipmentTabsInitialized = false;

let libraryTabsInitialized = false;

/** Models and IRs are under Tones → Models & IRs; Settings → Library keeps the admin tools (Composites, Blends, Layouts). */
const LIBRARY_TAB_IDS = ["advanced"];

export function isLibraryTabEnabled(tabId: string): boolean {
  switch (tabId) {
    case "advanced":
      return areAdvancedLibraryFeaturesEnabled();
    default:
      return false;
  }
}

export function resolveLibraryTabId(preferredTabId: string): string | null {
  if (isLibraryTabEnabled(preferredTabId)) {
    return preferredTabId;
  }

  return LIBRARY_TAB_IDS.find((tabId) => isLibraryTabEnabled(tabId)) ?? null;
}

export function isEquipmentTabEnabled(tabId: string): boolean {
  switch (tabId) {
    case "library":
      return areAdvancedLibraryFeaturesEnabled();
    default:
      return true;
  }
}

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
  const tabs = ["settings", "audio-midi", "performance", "ui", "library", "help"];
  const wantedTabId = MOVED_EQUIPMENT_TABS[preferredTabId]?.tab ?? preferredTabId;
  return tabs.includes(wantedTabId) && isEquipmentTabEnabled(wantedTabId) ? wantedTabId : firstEquipmentTab();
}

export function isAdvancedSubTabEnabled(tabId: string): boolean {
  switch (tabId) {
    case "composites":
      return isFeatureEnabled(Features.CompositeEffects);
    case "blends":
      return isFeatureEnabled(Features.BlendTools);
    case "layouts":
      return isFeatureEnabled(Features.EffectLayouts);
    default:
      return true;
  }
}

export function resolveAdvancedSubTabId(preferredTabId: string): string | null {
  const orderedTabs = ["composites", "blends", "layouts"];
  if (isAdvancedSubTabEnabled(preferredTabId)) {
    return preferredTabId;
  }

  return orderedTabs.find((tabId) => isAdvancedSubTabEnabled(tabId)) ?? null;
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

export function initLibraryTabs(): void {
  if (libraryTabsInitialized) {
    return;
  }
  libraryTabsInitialized = true;

  libraryTabButtons.forEach((button) => {
    button.addEventListener("click", () => {
      const tabId = (button as HTMLElement).dataset.libraryTab ?? "advanced";
      activateLibraryTab(tabId);
    });
  });

  // "Open Library →" is wired by navigation.ts (initSettingsClose), which owns panel switching:
  // importing navigation here made a navigation ↔ settings cycle.

  activateLibraryTab("advanced");
}

export function activateLibraryTab(tabId: string): void {
  const resolvedTabId = resolveLibraryTabId(tabId);

  libraryTabButtons.forEach((button) => {
    const isActive = resolvedTabId !== null && (button as HTMLElement).dataset.libraryTab === resolvedTabId;
    button.classList.toggle("active", isActive);
  });

  libraryTabPanels.forEach((panel) => {
    const isMatch = resolvedTabId !== null && (panel as HTMLElement).id === `library-tab-${resolvedTabId}`;
    panel.classList.toggle("active", isMatch);
  });

  if (!resolvedTabId) {
    return;
  }

  // The engine re-checks which files are missing each time the list is opened.
  if (resolvedTabId === "resources" && !isSettingsViewStateSuppressed()) {
    postMessage({ type: "requestResourceLibrary" });
  }

  if (resolvedTabId === "riffs") {
    postMessage({ type: "getRiffLibrary" });
  }

  if (resolvedTabId === "advanced") {
    initAdvancedSubTabs();
  }

  flushShownViews();
  updateSettingsViewState({ libraryTab: resolvedTabId });
}

let advancedSubTabsInitialized = false;

export function initAdvancedSubTabs(): void {
  if (advancedSubTabsInitialized) return;
  advancedSubTabsInitialized = true;

  initCompositeEditor();
  initBlendManager();
  initLayoutManager();

  const subTabButtons = Array.from(document.querySelectorAll<HTMLElement>(".advanced-sub-tab-btn"));
  const subTabPanels = Array.from(document.querySelectorAll<HTMLElement>(".advanced-sub-panel"));

  subTabButtons.forEach((button) => {
    button.addEventListener("click", () => {
      const tabId = (button as HTMLElement).dataset.advancedTab ?? "composites";
      applyAdvancedSubTab(tabId, subTabButtons, subTabPanels);
    });
  });
}

export function activateAdvancedSubTab(tabId: string): void {
  initAdvancedSubTabs();
  const subTabButtons = Array.from(document.querySelectorAll<HTMLElement>(".advanced-sub-tab-btn"));
  const subTabPanels = Array.from(document.querySelectorAll<HTMLElement>(".advanced-sub-panel"));
  applyAdvancedSubTab(tabId, subTabButtons, subTabPanels);
}

export function applyAdvancedSubTab(tabId: string, subTabButtons: HTMLElement[], subTabPanels: HTMLElement[]): void {
  const resolvedTabId = resolveAdvancedSubTabId(tabId);

  subTabButtons.forEach((b) => {
    b.classList.toggle("active", resolvedTabId !== null && (b as HTMLElement).dataset.advancedTab === resolvedTabId);
  });
  subTabPanels.forEach((p) => {
    p.classList.toggle("active", resolvedTabId !== null && (p as HTMLElement).id === `advanced-tab-${resolvedTabId}`);
  });

  if (!resolvedTabId) {
    return;
  }

  if (resolvedTabId === "composites") {
    renderCompositeList();
  } else if (resolvedTabId === "blends") {
    renderBlendList();
  } else if (resolvedTabId === "layouts") {
    renderLayoutList();
  }

  updateSettingsViewState({ advancedTab: resolvedTabId });
}
