import { uiState, getActivePresetForRender } from "../state.js";
import type {
  GraphNode,
  Preset,
  StoredEffectPreset,
} from "../types.js";
import { postMessage } from "../bridge.js";
import { escapeHtml } from "../utils.js";
import { showNotification } from "../notifications.js";
import { isDialogOpen, showConfirm } from "../dialogs.js";
import { getUiZoom } from "../pointerDrag.js";
import { EffectTypeRegistry, getNodeEffectInfo } from "../presetV2.js";
import {
  nodeParamsPanelElement,
} from "./state.js";
import { sendApplyEffectPreset, sendSignalPathNodeParamUpdate } from "./commands.js";
import { requestNodeParamsRefresh } from "./render.js";
import { tr, trHtml } from "../i18n.js";
/**
 * Storage key for a node's user presets. Resolved to the canonical effect type so
 * a node still carrying a legacy alias (e.g. "eq_graphic") shares one bucket with
 * nodes using the GUID, instead of quietly splitting the user's saved presets.
 */
export function effectPresetStorageKey(node: GraphNode): string {
  return EffectTypeRegistry.resolve(node.type) || node.type;
}

export function getUserEffectPresets(node: GraphNode): StoredEffectPreset[] {
  return uiState.effectPresets?.[effectPresetStorageKey(node)] ?? [];
}

/**
 * Read-only effect presets the factory archives ship, by canonical effect type, as the
 * engine's last `effectPresets` broadcast had them. Unlike the registry's factory presets
 * they can choose a factory model, IR or blend, so the engine applies them.
 */
let factoryPackEffectPresets: Record<string, StoredEffectPreset[]> = {};

export function setFactoryPackEffectPresets(byEffectType: Record<string, StoredEffectPreset[]>): void {
  factoryPackEffectPresets = byEffectType;
}

/** The factory archives' presets for this node's effect: read-only, and listed as factory. */
export function getFactoryPackEffectPresets(node: GraphNode): StoredEffectPreset[] {
  return factoryPackEffectPresets[effectPresetStorageKey(node)] ?? [];
}

/**
 * Apply a preset's parameters to a node.
 *
 * `order` is a factory preset's parameterOrder: the keys it names go first, in
 * that order, then the rest, as the native UI's UiCommands::ApplyEffectPreset sends them.
 * The Graphic EQ does not depend on it: its band frequencies no longer clamp
 * against their neighbours, and bandCount bounds no band value. Keys the effect
 * no longer declares are skipped, so a snapshot saved before a parameter was
 * renamed cannot inject dead keys.
 */
export function applyEffectPresetParams(
  node: GraphNode,
  preset: Preset,
  parameters: Record<string, number>,
  order?: string[],
): void {
  const known = new Set((getNodeEffectInfo(node)?.parameters ?? []).map((def) => def.key));
  const explicitOrder = order ?? [];
  const ordered = [
    ...explicitOrder.filter((key) => key in parameters),
    ...Object.keys(parameters).filter((key) => !explicitOrder.includes(key)),
  ];

  for (const key of ordered) {
    const value = parameters[key];
    if (!known.has(key) || typeof value !== "number" || !Number.isFinite(value)) {
      continue;
    }
    node.params[key] = value;
    sendSignalPathNodeParamUpdate(node.id, key, value);
  }
  // Re-render so knobs, toggles and the EQ/spatial visualisations reflect the load.
  requestNodeParamsRefresh();
}

/**
 * Load a stored preset into a node: one of the user's, or one a factory archive ships.
 * The engine applies it, since only it holds everything the preset restores (a hosted
 * plugin's state never reaches the UI, and a factory archive's models and IRs are
 * library entries it resolves), and echoes the node back; the parameters are set here
 * as well so the knobs move without waiting for that.
 */
export function applyStoredEffectPreset(node: GraphNode, entry: StoredEffectPreset): void {
  const known = new Set((getNodeEffectInfo(node)?.parameters ?? []).map((def) => def.key));
  for (const [key, value] of Object.entries(entry.parameters ?? {})) {
    if (known.has(key) && typeof value === "number" && Number.isFinite(value)) {
      node.params[key] = value;
    }
  }
  sendApplyEffectPreset(node.id, effectPresetStorageKey(node), entry.id);
  requestNodeParamsRefresh();
}

export let effectPresetsPopover: HTMLElement | null = null;

export let closeEffectPresetsPopover: (() => void) | null = null;

/** Points the open flyout at a re-rendered Presets button for the same node. */
let reanchorEffectPresetsPopover: ((button: HTMLElement) => void) | null = null;

/** Closes the presets flyout if it is open. Safe to call at any time. */
export function closeEffectPresetsFlyout(): void {
  closeEffectPresetsPopover?.();
}

/** Re-render in place; called when the backend re-broadcasts the preset store. */
export function refreshEffectPresetsFlyout(): void {
  effectPresetsPopover?.dispatchEvent(new CustomEvent("effect-presets-refresh"));
}

/**
 * Factory presets in alphanumeric order, numbers by value ("1960 4x12" before "AC30",
 * "Band 2" before "Band 10"), ignoring case. Stable, so equal names keep their order.
 */
export function sortFactoryEffectPresets<T extends { name: string }>(entries: readonly T[]): T[] {
  return [...entries].sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" }));
}

/**
 * Option values encode which list an entry came from: "factory:id" (the effect's own),
 * "pack:id" (a factory archive's) or "user:id".
 */
export function parseEffectPresetOptionValue(value: string): { kind: string; id: string } | null {
  const separator = value.indexOf(":");
  if (separator <= 0) return null;
  return { kind: value.slice(0, separator), id: value.slice(separator + 1) };
}

export function openEffectPresetsFlyout(initialAnchor: HTMLElement, nodeId: string): void {
  // Re-clicking the same anchor closes, matching the layout picker.
  if (effectPresetsPopover) {
    const sameAnchor = effectPresetsPopover.dataset.anchorId === nodeId;
    closeEffectPresetsFlyout();
    if (sameAnchor) return;
  }

  // The params panel rebuilds its header whenever the node's state comes back from the
  // engine, replacing this button; bindEffectPresetsButton hands the new one over.
  let anchor = initialAnchor;
  /** The picker's value, kept across re-renders so the list does not reset under the user. */
  let selectedValue = "";
  /** A name just saved, to select once the engine's re-broadcast brings its entry in. */
  let pendingSelectName: string | null = null;

  /** Resolve the node fresh each render: a preset switch can invalidate it. */
  const resolveTarget = (): { node: GraphNode; preset: Preset } | null => {
    const preset = getActivePresetForRender() ?? undefined;
    const node = preset?.graph?.nodes.find((candidate) => candidate.id === nodeId);
    return preset && node ? { node, preset } : null;
  };

  if (!resolveTarget()) return;

  const popover = document.createElement("div");
  popover.className = "effect-presets-popover";
  popover.dataset.anchorId = nodeId;
  popover.setAttribute("role", "dialog");
  popover.setAttribute("aria-label", tr("common.effectPresets"));
  document.body.appendChild(popover);
  effectPresetsPopover = popover;

  const position = (): void => {
    // A detached anchor measures as a zero rect, which would throw the flyout into the
    // window's corner. It is only left detached when the panel now shows something else.
    if (!anchor.isConnected) {
      close();
      return;
    }
    const rect = anchor.getBoundingClientRect();
    const zoom = getUiZoom();
    const margin = 8;
    const vw = window.innerWidth / zoom;
    const vh = window.innerHeight / zoom;
    let left = rect.right / zoom - popover.offsetWidth;
    left = Math.max(margin, Math.min(left, vw - popover.offsetWidth - margin));
    let top = rect.bottom / zoom + 6;
    if (top + popover.offsetHeight > vh - margin) {
      top = Math.max(margin, rect.top / zoom - popover.offsetHeight - 6);
    }
    popover.style.left = `${Math.round(left)}px`;
    popover.style.top = `${Math.round(top)}px`;
  };

  // The flyout's own Overwrite and Delete confirms open over it: while one is up, clicks and
  // Escape belong to that dialog, and the flyout stays until it has been answered.
  const onDocumentPointerDown = (event: PointerEvent) => {
    const target = event.target as Node | null;
    if (!target || isDialogOpen()) return;
    if (popover.contains(target) || anchor.contains(target)) return;
    close();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && !isDialogOpen()) {
      event.stopPropagation();
      close();
    }
  };
  const onReposition = () => position();

  function close(): void {
    document.removeEventListener("pointerdown", onDocumentPointerDown, true);
    document.removeEventListener("keydown", onKeyDown, true);
    window.removeEventListener("resize", onReposition);
    window.removeEventListener("scroll", onReposition, true);
    popover.remove();
    if (effectPresetsPopover === popover) {
      effectPresetsPopover = null;
      closeEffectPresetsPopover = null;
      reanchorEffectPresetsPopover = null;
    }
    anchor.setAttribute("aria-expanded", "false");
  }

  function render(): void {
    const target = resolveTarget();
    if (!target) {
      close();
      return;
    }
    const { node } = target;
    const factoryPresets = getNodeEffectInfo(node)?.presets ?? [];
    const packPresets = getFactoryPackEffectPresets(node);
    const userPresets = getUserEffectPresets(node);

    const option = (entry: { id: string; name: string }, kind: string): string =>
      `<option value="${escapeHtml(kind)}:${escapeHtml(entry.id)}">${escapeHtml(entry.name)}</option>`;
    const options = (entries: { id: string; name: string }[], kind: string): string =>
      entries.map((entry) => option(entry, kind)).join("");
    // The effect's own and the factory archives' presets as one list, in name order.
    const factoryOptions = sortFactoryEffectPresets([
      ...factoryPresets.map((entry) => ({ ...entry, kind: "factory" })),
      ...packPresets.map((entry) => ({ ...entry, kind: "pack" })),
    ])
      .map((entry) => option(entry, entry.kind))
      .join("");

    // With nothing to choose from, the flyout collapses to just the save row —
    // an empty dropdown and a permanently disabled Delete are only clutter.
    const hasFactoryPresets = factoryPresets.length > 0 || packPresets.length > 0;
    const hasAnyPresets = hasFactoryPresets || userPresets.length > 0;

    popover.innerHTML = `
      ${hasAnyPresets ? `
      <select class="effect-presets-picker" aria-label="${trHtml("presets.loadAPresetForThis")}">
        <option value="">${trHtml("presets.selectAPreset")}</option>
        ${hasFactoryPresets ? `<optgroup label="${trHtml("common.factory")}">${factoryOptions}</optgroup>` : ""}
        ${userPresets.length ? `<optgroup label="${trHtml("presets.myPresets")}">${options(userPresets, "user")}</optgroup>` : ""}
      </select>` : ""}
      <div class="effect-presets-popover-row">
        <input class="effect-presets-popover-name" type="text" placeholder="${trHtml("presets.saveCurrentAs")}" aria-label="${trHtml("presets.nameForTheSavedEffect")}" />
        <button class="effect-presets-popover-save" type="button">${trHtml("common.save")}</button>
      </div>
      ${userPresets.length ? `<button class="effect-presets-popover-delete" type="button" disabled>${trHtml("presets.deleteSelected")}</button>` : ""}
    `;

    if (pendingSelectName !== null) {
      const saved = userPresets.find((entry) => entry.name === pendingSelectName);
      if (saved) {
        selectedValue = `user:${saved.id}`;
        pendingSelectName = null;
      }
    }
    const picker = popover.querySelector<HTMLSelectElement>(".effect-presets-picker");
    if (picker && Array.from(picker.options).some((option) => option.value === selectedValue)) {
      picker.value = selectedValue;
    } else {
      selectedValue = "";
    }

    bind();
    position();
  }

  function bind(): void {
    const picker = popover.querySelector<HTMLSelectElement>(".effect-presets-picker");
    const nameInput = popover.querySelector<HTMLInputElement>(".effect-presets-popover-name");
    const saveBtn = popover.querySelector<HTMLButtonElement>(".effect-presets-popover-save");
    const deleteBtn = popover.querySelector<HTMLButtonElement>(".effect-presets-popover-delete");
    if (!nameInput || !saveBtn) return;

    // Only the user's own presets can be deleted; factory ones are read-only.
    if (deleteBtn) deleteBtn.disabled = parseEffectPresetOptionValue(selectedValue)?.kind !== "user";

    picker?.addEventListener("change", () => {
      selectedValue = picker.value;
      const selection = parseEffectPresetOptionValue(picker.value);
      if (deleteBtn) deleteBtn.disabled = selection?.kind !== "user";

      const target = resolveTarget();
      if (!target || !selection) return;

      if (selection.kind === "factory") {
        const entry = (getNodeEffectInfo(target.node)?.presets ?? []).find((c) => c.id === selection.id);
        if (entry) applyEffectPresetParams(target.node, target.preset, entry.parameters, entry.parameterOrder);
      } else {
        const stored = selection.kind === "pack" ? getFactoryPackEffectPresets(target.node) : getUserEffectPresets(target.node);
        const entry = stored.find((c) => c.id === selection.id);
        if (entry) applyStoredEffectPreset(target.node, entry);
      }
    });

    const save = async (): Promise<void> => {
      const target = resolveTarget();
      if (!target) return;
      const name = nameInput.value.trim();
      if (!name) {
        nameInput.focus();
        showNotification(tr("common.nameRequired"), tr("presets.enterANameForThis"));
        return;
      }
      if (getUserEffectPresets(target.node).some((c) => c.name === name)) {
        const confirmed = await showConfirm(tr("presets.replaceTheSavedSettingsNamed", { name }), tr("presets.overwritePreset"), { ok: tr("common.replace2"), danger: true });
        if (!confirmed) return;
      }
      // The backend owns the store and re-broadcasts, which re-renders this flyout. It
      // snapshots its own copy of the node, resources and config included; `parameters`
      // is the fallback it uses when it cannot find the node.
      pendingSelectName = name;
      postMessage({
        type: "saveEffectPreset",
        effectType: effectPresetStorageKey(target.node),
        nodeId: target.node.id,
        name,
        parameters: { ...target.node.params },
      });
      nameInput.value = "";
      showNotification(tr("presets.effectPresetSaved"), name);
    };

    saveBtn.addEventListener("click", () => void save());
    nameInput.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        void save();
      }
    });

    deleteBtn?.addEventListener("click", () => {
      const selection = parseEffectPresetOptionValue(picker?.value ?? "");
      const target = resolveTarget();
      if (!target || selection?.kind !== "user") return;
      const entry = getUserEffectPresets(target.node).find((c) => c.id === selection.id);
      if (!entry) return;
      void (async () => {
        const confirmed = await showConfirm(tr("presets.deleteTheSavedSettingsNamed", { name: entry.name }), tr("common.deletePreset"), { ok: tr("common.delete"), danger: true });
        if (!confirmed) return;
        postMessage({
          type: "deleteEffectPreset",
          effectType: effectPresetStorageKey(target.node),
          presetId: entry.id,
        });
        showNotification(tr("presets.effectPresetDeleted"), entry.name);
      })();
    });
  }

  popover.addEventListener("effect-presets-refresh", () => render());

  closeEffectPresetsPopover = close;
  reanchorEffectPresetsPopover = (button) => {
    if (button === anchor) return;
    anchor = button;
    anchor.setAttribute("aria-expanded", "true");
    position();
  };
  anchor.setAttribute("aria-expanded", "true");
  document.addEventListener("pointerdown", onDocumentPointerDown, true);
  document.addEventListener("keydown", onKeyDown, true);
  window.addEventListener("resize", onReposition);
  window.addEventListener("scroll", onReposition, true);

  render();
}

export function bindEffectPresetsButton(node: GraphNode): void {
  const button = nodeParamsPanelElement?.querySelector<HTMLButtonElement>("[data-effect-presets-open]");
  // The panel has just been rebuilt, so an open flyout's button is gone: follow the new
  // one if the panel still shows that node, and close if it has moved on to another.
  if (effectPresetsPopover) {
    if (button && effectPresetsPopover.dataset.anchorId === node.id) {
      reanchorEffectPresetsPopover?.(button);
    } else {
      closeEffectPresetsFlyout();
    }
  }
  if (!button) return;
  button.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    openEffectPresetsFlyout(button, node.id);
  });
}
