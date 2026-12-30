/**
 * What the slot a browser was opened for decides: the library category it opens filtered
 * to, the Tone3000 gear it searches, the category an import is filed under, and which
 * remembered filters and results it reopens with.
 *
 * IRs are filed under "cab" or "reverb" (the engine's IrResourceCategory.h). The IR Cabinet
 * and the IR Reverb both load type "ir" files, so the category is the only thing that tells
 * their pickers apart; "ir" itself is the type, never a category.
 */

import { DEFAULT_RESOURCE_CONTEXT_KEY } from "./settings.js";
import type { PersistedResourceBrowserState, ResourceBrowserOptions } from "./types.js";
import { tr } from "../i18n.js";

type SlotOptions = Pick<ResourceBrowserOptions, "resourceType" | "libraryCategoryHint" | "tone3000CategoryFilter" | "contextKey">;

export type IrLibraryCategory = "cab" | "reverb";

/// Tone3000's IR gear: cab IRs, rooms ("space"), or every IR, reverb pedals included.
export const TONE3000_IR_GEAR_OPTIONS: ReadonlyArray<{ value: string; label: string }> = [
  { value: "cab", label: tr("common.cabIrs") },
  { value: "space", label: tr("common.roomReverbIrs") },
  { value: "ir", label: tr("library.allIrs") },
];

export function irSlotCategory(options: SlotOptions): IrLibraryCategory {
  return options.libraryCategoryHint === "reverb" || options.contextKey === "ir-reverb" ? "reverb" : "cab";
}

/// The library category the browser opens on.
export function slotLibraryCategoryHint(options: SlotOptions): string | undefined {
  return options.resourceType === "ir" ? irSlotCategory(options) : options.tone3000CategoryFilter;
}

/// The Tone3000 gear an IR browser opens searching.
export function slotTone3000IrGear(options: SlotOptions): string {
  return irSlotCategory(options) === "reverb" ? "space" : "cab";
}

/// What an import made from this browser is filed under. An IR goes to the slot it was
/// picked for. For NAM captures, "full-rig" is only a browse hint when a preset has no cab IR
/// yet, so it is not stamped onto a local capture that did not declare itself a full rig.
export function slotImportCategory(options: SlotOptions | null, fallback: string): string {
  if (options?.resourceType === "ir") {
    return irSlotCategory(options);
  }

  const gear = options?.tone3000CategoryFilter;
  if (gear && gear !== "full-rig") {
    return gear;
  }

  return fallback.trim() || tr("library.local");
}

/// Remembered filters and Tone3000 results are per slot, so the reverb picker never
/// reopens on the cab picker's search, nor the pedal picker on the amp's.
export function slotStateKey(options: SlotOptions): string {
  const contextKey = options.contextKey || DEFAULT_RESOURCE_CONTEXT_KEY;
  return `${options.resourceType}:${contextKey}:${slotLibraryCategoryHint(options) ?? ""}`;
}

/// What a slot's browser opens on the first time.
export function defaultSlotState(options: SlotOptions): PersistedResourceBrowserState {
  const isIr = options.resourceType === "ir";
  return {
    activeTab: "library",
    sourceKey: "library:all",
    librarySearch: "",
    libraryCategory: "all",
    libraryArchitecture: "all",
    libraryCreator: "all",
    libraryTagFilters: [],
    libraryFavoritesOnly: false,
    librarySort: "name",
    libraryStatus: "all",
    tone3000Search: "",
    tone3000Category: isIr ? slotTone3000IrGear(options) : (options.tone3000CategoryFilter ?? "amp"),
    tone3000Sort: "popular",
    tone3000Architecture: isIr ? "all" : "2",
    tone3000FavoritesOnly: false,
    tone3000Page: 1,
    tone3000TotalPages: 1,
    tone3000Tones: [],
    expandedToneId: null,
    toneModelsCache: [],
  };
}

export function slotTitle(options: SlotOptions): string {
  if (options.resourceType === "ir") {
    return irSlotCategory(options) === "reverb" ? tr("library.selectAReverb") : tr("library.selectACab");
  }

  return options.tone3000CategoryFilter === "pedal" ? tr("library.selectAPedal") : tr("library.selectModel");
}
