/**
 * Blends, effect layouts and composite effects: what the player has made here, listed beside the
 * models and IRs. Each list belongs to the module that edits it and draws itself; this decides
 * which are offered (each follows its feature) and shows one in place of the list of files.
 */

import { initBlendManager, renderBlendList } from "../../blendManager.js";
import { initCompositeEditor, renderCompositeList } from "../../compositeEditor.js";
import { Features, isFeatureEnabled, type FeatureId } from "../../featureFlags.js";
import { tr } from "../../i18n.js";
import { initLayoutManager, renderLayoutList } from "../../layoutManager.js";
import { COLLECTION_KEY } from "./model.js";
import type { RailCollection } from "./view.js";

const COLLECTIONS: (RailCollection & { feature: FeatureId; render: () => void })[] = [
  { id: "blends", label: tr("library.blends"), feature: Features.BlendTools, render: renderBlendList },
  { id: "layouts", label: tr("common.effectLayouts"), feature: Features.EffectLayouts, render: renderLayoutList },
  { id: "composites", label: tr("common.compositeEffects"), feature: Features.CompositeEffects, render: renderCompositeList },
];

let shown: string | null = null;

/** Connects the lists' buttons. They are drawn as their data arrives, whether they show or not. */
export function initCollections(): void {
  initCompositeEditor();
  initBlendManager();
  initLayoutManager();
}

/** The collections whose feature is on, for the rail. */
export function availableCollections(): RailCollection[] {
  return COLLECTIONS.filter((entry) => isFeatureEnabled(entry.feature)).map(({ id, label }) => ({ id, label }));
}

/** The collection on show, or null while the page lists files. */
export function shownCollection(): string | null {
  return shown;
}

/** The collection a remembered or pressed key names, or null when it is not one or is switched off. */
export function collectionFromKey(key: unknown): string | null {
  const id = typeof key === "string" && key.startsWith(COLLECTION_KEY) ? key.slice(COLLECTION_KEY.length) : "";
  return availableCollections().some((entry) => entry.id === id) ? id : null;
}

/** Shows a collection in place of the list of files, or the files again for null. */
export function showCollection(id: string | null): void {
  shown = id;
  const main = document.querySelector<HTMLElement>("#tones-tab-models .models-main");
  main?.classList.toggle("shows-collection", id !== null);
  main?.querySelectorAll<HTMLElement>("[data-collection]").forEach((panel) => {
    panel.hidden = panel.dataset.collection !== id;
  });
  COLLECTIONS.find((entry) => entry.id === id)?.render();
}
