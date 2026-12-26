/**
 * One line for each preset: name, folder, tags, heart and "⋯". A press anywhere else on the line
 * loads it, and a drag picks it up (drag.ts). Every list of the library's presets draws these.
 */

import { addActivePreset } from "../bridge.js";
import { Features, isFeatureEnabled } from "../featureFlags.js";
import { htmlAttrs, htmlText } from "../htmlBuild.js";
import { tr } from "../i18n.js";
import { removeRigFromMix } from "../mixerRigRemoval.js";
import { addMixerSlot } from "../mixerStore.js";
import { openPopupMenu, type PopupMenuItem } from "../popupMenu.js";
import { cachePreset } from "../presetLibraryStore.js";
import { requestSignalPathRender } from "../signalPath/render.js";
import { uiState } from "../state.js";
import { initializeTouchLongPress } from "../touchLongPress.js";
import type { Preset } from "../types.js";
import { favouriteIcon } from "../uiIcon.js";
import { renderMixerPanel } from "../views.js";
import { beginPresetDrag } from "./drag.js";
import { isPresetFavorite, toggleFavoritePreset } from "./favorites.js";
import { openPresetMoveMenu } from "./folderContextMenu.js";
import { getPresetFolderPaths } from "./folders.js";
import { openLocalPresetDetails } from "./localDetails.js";

const ROW = "article.preset-item[data-id]";

export interface PresetRowActions {
  load(presetId: string): void | Promise<void>;
  /** Before a view that covers the list opens. */
  leave?(): void;
}

function heartAttrs(favourite: boolean): { "aria-pressed": string; "aria-label": string; title: string } {
  const label = favourite ? tr("common.removeFromFavourites") : tr("common.addToFavourites");
  return { "aria-pressed": String(favourite), "aria-label": label, title: label };
}

function renderRow(preset: Preset, folder: string): string {
  const name = preset.name?.trim() || tr("common.untitledPreset2");
  const favourite = isPresetFavorite(preset.id);
  const active = preset.id === uiState.activePresetId;
  const classes = ["preset-item", active ? "active" : "", preset.id === uiState.presetLoadingId ? "loading" : ""].filter(Boolean).join(" ");
  const tags = (preset.tags ?? []).filter((tag) => tag.trim());
  return `
    <article${htmlAttrs({ class: classes, "data-id": preset.id, title: preset.description?.trim() || undefined })}>
      <button${htmlAttrs({ class: "preset-item-name", type: "button", "aria-current": active ? "true" : undefined })}>${htmlText(name)}</button>
      <span${htmlAttrs({ class: "preset-item-folder", title: folder || undefined })}>${htmlText(folder.split(" > ").pop() ?? "")}</span>
      <span class="preset-item-tags">${tags.map((tag) => `<span class="preset-item-tag">${htmlText(tag)}</span>`).join("")}</span>
      <button${htmlAttrs({ class: `preset-item-heart${favourite ? " active" : ""}`, type: "button", ...heartAttrs(favourite) })}>${favouriteIcon(favourite, 15)}</button>
      <button${htmlAttrs({ class: "preset-item-more", type: "button", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": tr("library.moreActionsFor", { name }) })}>⋯</button>
    </article>`;
}

export function renderPresetRows(presets: readonly Preset[]): string {
  const folders = getPresetFolderPaths();
  return presets.map((preset) => renderRow(preset, folders.get(preset.id) ?? "")).join("");
}

export function addToMultiRig(presetId: string): void {
  // The mix no longer matches the Multi-Rig preset it was loaded from, if any.
  uiState.activeCompositePresetId = null;
  const listed = uiState.presets.find((preset) => preset.id === presetId);
  // The chain can draw it before the engine answers.
  if (!uiState.presetCache.get(presetId)?.graph?.nodes?.length && listed?.graph?.nodes?.length) {
    cachePreset(listed, presetId);
  }
  addActivePreset(presetId);
  addMixerSlot(presetId, listed?.name ?? presetId);
  requestSignalPathRender();
}

async function removeFromMultiRig(presetId: string): Promise<void> {
  if (await removeRigFromMix(presetId)) {
    requestSignalPathRender();
    renderMixerPanel();
  }
}

/** The "⋯" menu, also on a right click or a long press on the row. */
async function openRowMenu(row: HTMLElement, actions: PresetRowActions, point?: { x: number; y: number }): Promise<void> {
  const presetId = row.dataset.id ?? "";
  const button = row.querySelector<HTMLElement>(".preset-item-more");
  const name = row.querySelector(".preset-item-name")?.textContent ?? "";
  const mix = uiState.mixer?.activePresetIds ?? [];
  const playing = mix.includes(presetId);
  const items: PopupMenuItem[] = [
    { id: "details", label: tr("common.details") },
    { id: "move", label: tr("presets.moveToFolder") },
  ];
  // The only preset playing is no mix to leave.
  if (isFeatureEnabled(Features.MultiRig) && !(playing && mix.length === 1)) {
    items.push({ id: "rig", label: playing ? tr("presets.removeFromMultiRig") : tr("presets.addToMultiRig"), separator: true });
  }
  // Where the button was: the list can be redrawn while the menu is up.
  const corner = button?.getBoundingClientRect();
  const chosen = await openPopupMenu({ items, label: tr("library.moreActionsFor", { name }), anchor: point ? null : button, point, alignEnd: true });
  if (chosen === "details") {
    actions.leave?.();
    openLocalPresetDetails(presetId);
  } else if (chosen === "move") {
    await openPresetMoveMenu(presetId, point ?? { x: corner?.right ?? 0, y: corner?.bottom ?? 0 });
  } else if (chosen === "rig") {
    if (playing) await removeFromMultiRig(presetId);
    else addToMultiRig(presetId);
  }
}

/** Bound once, to the list itself: the rows are redrawn with every search. */
export function bindPresetRows(list: HTMLElement | null, actions: PresetRowActions): void {
  if (!list) return;
  initializeTouchLongPress();
  const rowAt = (event: Event): HTMLElement | null =>
    event.target instanceof Element ? event.target.closest<HTMLElement>(ROW) : null;

  list.addEventListener("click", (event) => {
    const row = rowAt(event);
    const presetId = row?.dataset.id;
    if (!row || !presetId) return;
    const pressed = event.target as Element;
    const heart = pressed.closest<HTMLElement>(".preset-item-heart");
    if (heart) {
      toggleFavoritePreset(presetId);
      // In place, so that it keeps the focus.
      const favourite = isPresetFavorite(presetId);
      heart.classList.toggle("active", favourite);
      Object.entries(heartAttrs(favourite)).forEach(([key, value]) => heart.setAttribute(key, value));
      heart.innerHTML = favouriteIcon(favourite, 15);
    } else if (pressed.closest(".preset-item-more")) {
      void openRowMenu(row, actions);
    } else {
      void actions.load(presetId);
    }
  });

  list.addEventListener("contextmenu", (event) => {
    const row = rowAt(event);
    if (!row) return;
    event.preventDefault();
    void openRowMenu(row, actions, { x: event.clientX, y: event.clientY });
  });

  list.addEventListener("pointerdown", (event) => {
    const row = rowAt(event);
    const presetId = row?.dataset.id;
    if (!row || !presetId || (event.target as Element).closest(".preset-item-heart, .preset-item-more")) return;
    beginPresetDrag(event, row, ROW, presetId);
  });
}
