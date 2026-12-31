import { updateAppSetting } from "./appSettingsStore.js";
import { showNotification } from "./notifications.js";
import { clonePreset, getActivePresetForRender, uiState } from "./state.js";
import { EffectTypeRegistry } from "./presetV2.js";
import { FEATURE_FLAGS_CHANGED_EVENT, Features, isFeatureEnabled } from "./featureFlags.js";
import type { AppSettingValue, GraphNode, Preset, Setlist } from "./types.js";
import { escapeHtml } from "./utils.js";
import {
  applySignalPathNodeBypassState,
  isNodeBypassed,
  isToggleableSignalPathNode,
  renderSignalPathBar,
} from "./signalPath.js";
import {
  addSetlistBank,
  assignSetlistSlot,
  changeSetlistBank,
  clearSetlistPad,
  deleteActiveSetlistBankWithConfirm,
  getActiveSetlist,
  getSetlistPadCount,
  registerSetlistPadsView,
  renameActiveSetlistBank,
  renderSetlistPadsViews,
  selectSetlistPad,
  setSetlistPadCount,
} from "./setlistPads/actions.js";
import { pressScene, pressStomp, renderLiveRows } from "./setlistPads/liveRows.js";
import { SETLIST_PAD_COUNTS } from "./setlistPads/model.js";
import { beginSetlistPadDrag } from "./setlistPads/padDrag.js";
import { renderBarButton, renderSetlistActions, renderSetlistBar, renderSetlistPads, type SetlistBankViewOptions } from "./setlistPads/view.js";
import { AppSetting } from "./generated/appConfig.js";
import { tr, trHtml } from "./i18n.js";
import { openPopupMenu } from "./popupMenu.js";
import { uiIcon } from "./uiIcon.js";

type PerformancePadMode = "setlist" | "effects";

interface PerformancePadAssignment {
  padIndex: number;
  nodeId: string;
  effectType: string;
  label: string;
}

type PerformancePadAssignments = Record<string, PerformancePadAssignment[]>;

const SETTINGS = {
  mode: AppSetting.performancePadsMode,
  assignments: AppSetting.performancePadsAssignments,
} as const;

let rootElement: HTMLElement | null = null;
let mode: PerformancePadMode = "setlist";
let assignments: PerformancePadAssignments = {};
let draftPadIndex = 0;
let draftEffectType = "";
let draftNodeId = "";
let editingSetlistId: string | null = null;
let drawnMarkup = "";
let longPressTimer: ReturnType<typeof setTimeout> | null = null;

function isPerformancePadMode(value: unknown): value is PerformancePadMode {
  return value === "setlist" || value === "effects";
}

function normalizeAssignments(value: unknown): PerformancePadAssignments {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return {};
  }

  const next: PerformancePadAssignments = {};
  Object.entries(value as Record<string, unknown>).forEach(([presetId, entries]) => {
    if (!Array.isArray(entries)) {
      return;
    }
    const normalized = entries
      .map((entry): PerformancePadAssignment | null => {
        if (!entry || typeof entry !== "object") {
          return null;
        }
        const raw = entry as Record<string, unknown>;
        const rawPadIndex = raw.padIndex;
        const nodeId = typeof raw.nodeId === "string" ? raw.nodeId.trim() : "";
        const effectType = typeof raw.effectType === "string" ? raw.effectType.trim() : "";
        const label = typeof raw.label === "string" ? raw.label.trim() : "";
        if (typeof rawPadIndex !== "number" || !Number.isInteger(rawPadIndex) || rawPadIndex < 0 || !nodeId) {
          return null;
        }
        return {
          padIndex: rawPadIndex,
          nodeId,
          effectType,
          label,
        };
      })
      .filter((entry): entry is PerformancePadAssignment => Boolean(entry));
    if (normalized.length) {
      next[presetId] = normalized;
    }
  });
  return next;
}

function writeSetting(key: string, value: AppSettingValue): void {
  updateAppSetting(key, value);
}

function persistMode(): void {
  writeSetting(SETTINGS.mode, mode);
}

function persistAssignments(): void {
  writeSetting(SETTINGS.assignments, assignments as unknown as AppSettingValue);
}

function isEditingCurrentSetlist(setlist: Setlist | null): boolean {
  return Boolean(setlist && editingSetlistId === setlist.id);
}

function areEffectsPerformancePadsEnabled(): boolean {
  return isFeatureEnabled(Features.EffectsPerformancePads);
}

function setMode(nextMode: PerformancePadMode): void {
  if (nextMode === "effects" && !areEffectsPerformancePadsEnabled()) {
    nextMode = "setlist";
  }
  if (mode === nextMode) {
    return;
  }
  mode = nextMode;
  persistMode();
  renderPerformancePads();
}

function startEditingSetlist(): void {
  const setlist = getActiveSetlist();
  if (!setlist) {
    showNotification(tr("setlist.noSetlistSelected"), tr("setlist.createASetlistBeforeEditing"));
    return;
  }
  editingSetlistId = setlist.id;
  renderPerformancePads();
  focusSetlistNameInput();
}

/** Puts the caret in the bank name field the editor just opened, its text selected to type over. */
function focusSetlistNameInput(): void {
  const input = rootElement?.querySelector<HTMLInputElement>("#performance-setlist-name");
  input?.focus();
  input?.select();
}

/** Enter saves the bank name and Escape cancels, as in the Tones setlist builder. */
function handleSetlistNameKeydown(event: KeyboardEvent): void {
  if (!(event.target instanceof HTMLInputElement) || event.target.id !== "performance-setlist-name") {
    return;
  }
  if (event.key === "Enter") {
    event.preventDefault();
    saveEditedSetlist();
  } else if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    cancelEditingSetlist();
  }
}

function cancelEditingSetlist(): void {
  if (!editingSetlistId) {
    return;
  }
  editingSetlistId = null;
  renderPerformancePads();
}

function saveEditedSetlist(): void {
  const name = rootElement?.querySelector<HTMLInputElement>("#performance-setlist-name")?.value ?? "";
  editingSetlistId = null;
  if (!renameActiveSetlistBank(name)) {
    // A blank name is refused and the editor stays open.
    editingSetlistId = getActiveSetlist()?.id ?? null;
    renderPerformancePads();
  }
}

async function deleteCurrentSetlistWithConfirm(): Promise<void> {
  if (await deleteActiveSetlistBankWithConfirm()) {
    editingSetlistId = null;
    renderPerformancePads();
  }
}

function addNewSetlist(): void {
  editingSetlistId = null;
  const created = addSetlistBank();
  if (created) {
    editingSetlistId = created.id;
    renderPerformancePads();
    focusSetlistNameInput();
  }
}

async function clearSelectedSetlistSlotWithConfirm(): Promise<void> {
  if (mode !== "setlist") {
    return;
  }
  await clearSetlistPad(uiState.setlistCursorIndex ?? 0);
}

function getPresetAssignments(presetId: string): PerformancePadAssignment[] {
  return assignments[presetId] ?? [];
}

function setPresetAssignments(presetId: string, nextAssignments: PerformancePadAssignment[]): void {
  assignments = {
    ...assignments,
    [presetId]: nextAssignments.sort((left, right) => left.padIndex - right.padIndex),
  };
  persistAssignments();
}

function getNodeEffectType(node: GraphNode): string {
  return EffectTypeRegistry.resolve(node.type);
}

function getNodeTypeLabel(node: GraphNode): string {
  const typeInfo = EffectTypeRegistry.get(node.type);
  return typeInfo?.displayName || node.displayName || node.type;
}

function getNodeLabel(node: GraphNode): string {
  const typeLabel = getNodeTypeLabel(node);
  const name = node.title?.trim() || node.displayName;
  return name && name !== typeLabel ? `${name} · ${typeLabel}` : typeLabel;
}

function getAssignableNodes(preset: Preset | null): GraphNode[] {
  return (preset?.graph?.nodes ?? []).filter((node) => isToggleableSignalPathNode(node));
}

function getAssignmentForPad(presetId: string, padIndex: number): PerformancePadAssignment | null {
  return getPresetAssignments(presetId).find((assignment) => assignment.padIndex === padIndex) ?? null;
}

function getAssignedNode(preset: Preset, assignment: PerformancePadAssignment): GraphNode | null {
  return preset.graph?.nodes.find((node) => node.id === assignment.nodeId) ?? null;
}

function toggleEffectPad(padIndex: number): void {
  if (!areEffectsPerformancePadsEnabled()) {
    return;
  }
  const preset = getActivePresetForRender();
  if (!preset?.id) {
    showNotification(tr("common.noActivePreset"), tr("setlist.loadAPresetBeforeUsing"));
    return;
  }
  const assignment = getAssignmentForPad(preset.id, padIndex);
  if (!assignment) {
    draftPadIndex = padIndex;
    showNotification(tr("setlist.padIsUnassigned"), tr("setlist.chooseAnEffectBelowAnd"));
    renderPerformancePads();
    return;
  }

  const node = getAssignedNode(preset, assignment);
  if (!node) {
    showNotification(tr("setlist.assignedEffectMissing"), tr("setlist.reassignThisPadToA"));
    renderPerformancePads();
    return;
  }

  applySignalPathNodeBypassState(node, preset, !isNodeBypassed(node));
  renderPerformancePads();
}

function assignDraftPad(): void {
  if (!areEffectsPerformancePadsEnabled()) {
    return;
  }
  const preset = getActivePresetForRender();
  if (!preset?.id) {
    showNotification(tr("common.noActivePreset"), tr("setlist.loadAPresetBeforeAssigning"));
    return;
  }
  const nodes = getAssignableNodes(preset);
  const node = nodes.find((candidate) => candidate.id === draftNodeId)
    ?? nodes.find((candidate) => getNodeEffectType(candidate) === draftEffectType)
    ?? nodes[0]
    ?? null;
  if (!node) {
    showNotification(tr("setlist.noAssignableEffects"), tr("setlist.addAToggleableEffectTo"));
    return;
  }

  const nextAssignment: PerformancePadAssignment = {
    padIndex: draftPadIndex,
    nodeId: node.id,
    effectType: getNodeEffectType(node),
    label: getNodeLabel(node),
  };
  const next = getPresetAssignments(preset.id)
    .filter((assignment) => assignment.padIndex !== draftPadIndex);
  next.push(nextAssignment);
  setPresetAssignments(preset.id, next);
  showNotification(tr("setlist.padAssigned"), tr("setlist.pad", { draftPadIndex: draftPadIndex + 1, label: nextAssignment.label }));
  renderPerformancePads();
}

function clearDraftPad(): void {
  if (!areEffectsPerformancePadsEnabled()) {
    return;
  }
  const preset = getActivePresetForRender();
  if (!preset?.id) {
    return;
  }
  const next = getPresetAssignments(preset.id)
    .filter((assignment) => assignment.padIndex !== draftPadIndex);
  setPresetAssignments(preset.id, next);
  renderPerformancePads();
}

function renderModeButton(nextMode: PerformancePadMode, label: string): string {
  const active = mode === nextMode;
  return `
    <button
      class="performance-mode-btn${active ? " is-active" : ""}"
      type="button"
      data-performance-action="mode"
      data-mode="${nextMode}"
      aria-pressed="${active}"
    >${label}</button>
  `;
}

function setlistViewOptions(setlist: Setlist | null): SetlistBankViewOptions {
  return {
    variant: "performance",
    padCount: getSetlistPadCount(),
    editing: isEditingCurrentSetlist(setlist),
    nameInputId: "performance-setlist-name",
  };
}

/**
 * One line: the setlist in the middle, and at the right the mode when there is a choice of one, Edit,
 * Add and the options menu.
 */
function renderHeader(): string {
  const setlist = getActiveSetlist();
  const options = setlistViewOptions(setlist);
  const naming = mode === "setlist" && options.editing;
  return `
    <header class="performance-pad-header${mode === "setlist" && !naming ? " is-centred" : ""}">
      ${mode === "setlist" ? renderSetlistBar(setlist, options) : ""}
      <div class="performance-pad-controls" aria-label="${trHtml("setlist.performancePadControls")}">
        ${areEffectsPerformancePadsEnabled() ? `
          <div class="performance-mode-switch" role="group" aria-label="${trHtml("setlist.padMode")}">
            ${renderModeButton("setlist", tr("common.setlist"))}
            ${renderModeButton("effects", tr("common.effects"))}
          </div>` : ""}
        ${mode === "setlist" && !naming ? renderSetlistActions(setlist) : ""}
        ${naming ? "" : renderBarButton("options", uiIcon("ui-more"), tr("common.options"))}
      </div>
    </header>
  `;
}

/** The setlist's pads, then the stomps and scenes of the preset playing, all sharing the height there is. */
function renderSetlistMode(): string {
  const setlist = getActiveSetlist();
  return `
    <section class="performance-pad-rows" aria-label="${trHtml("setlist.setlistPerformancePads")}">
      ${renderSetlistPads(setlist, setlistViewOptions(setlist))}
      ${renderLiveRows()}
    </section>
  `;
}

function ensureDraftSelection(preset: Preset | null): void {
  const nodes = getAssignableNodes(preset);
  if (!nodes.length) {
    draftEffectType = "";
    draftNodeId = "";
    return;
  }

  const hasType = nodes.some((node) => getNodeEffectType(node) === draftEffectType);
  if (!hasType) {
    draftEffectType = getNodeEffectType(nodes[0]);
  }

  const nodesForType = nodes.filter((node) => getNodeEffectType(node) === draftEffectType);
  if (!nodesForType.some((node) => node.id === draftNodeId)) {
    draftNodeId = nodesForType[0]?.id ?? nodes[0].id;
  }
}

function renderEffectAssignmentPanel(preset: Preset | null): string {
  ensureDraftSelection(preset);
  const padCount = getSetlistPadCount();
  const nodes = getAssignableNodes(preset);
  const typeOptions = Array.from(new Map(nodes.map((node) => [getNodeEffectType(node), getNodeTypeLabel(node)])));
  const nodeOptions = nodes.filter((node) => !draftEffectType || getNodeEffectType(node) === draftEffectType);

  if (!preset) {
    return `
      <div class="performance-assignment-panel is-empty">
        ${trHtml("setlist.loadAPresetToAssign")}
      </div>
    `;
  }

  if (!nodes.length) {
    return `
      <div class="performance-assignment-panel is-empty">
        ${trHtml("setlist.addAToggleableEffectToThe")}
      </div>
    `;
  }

  return `
    <div class="performance-assignment-panel" aria-label="${trHtml("setlist.effectPadAssignment")}">
      <label>
        <span>${trHtml("setlist.pad2")}</span>
        <select id="performance-assign-pad" class="themed-select">
          ${Array.from({ length: padCount }, (_, index) => `<option value="${index}"${index === draftPadIndex ? " selected" : ""}>${trHtml("common.pad", { index: index + 1 })}</option>`).join("")}
        </select>
      </label>
      <label>
        <span>${trHtml("setlist.effectType")}</span>
        <select id="performance-assign-effect-type" class="themed-select">
          ${typeOptions.map(([type, label]) => `<option value="${escapeHtml(type)}"${type === draftEffectType ? " selected" : ""}>${escapeHtml(label)}</option>`).join("")}
        </select>
      </label>
      <label>
        <span>${trHtml("common.node")}</span>
        <select id="performance-assign-node" class="themed-select">
          ${nodeOptions.map((node) => `<option value="${escapeHtml(node.id)}"${node.id === draftNodeId ? " selected" : ""}>${escapeHtml(getNodeLabel(node))}</option>`).join("")}
        </select>
      </label>
      <div class="performance-assignment-actions">
        <button class="performance-assign-btn" type="button" data-performance-action="assign-effect">${trHtml("setlist.assign")}</button>
        <button class="performance-clear-btn" type="button" data-performance-action="clear-effect">${trHtml("setlist.clearPad")}</button>
      </div>
    </div>
  `;
}

function renderEffectsMode(): string {
  const preset = getActivePresetForRender();
  const presetId = preset?.id ?? "";
  const presetName = preset?.name ?? tr("setlist.noPresetLoaded");
  const padCount = getSetlistPadCount();
  draftPadIndex = Math.min(draftPadIndex, padCount - 1);
  const padHtml = Array.from({ length: padCount }, (_, padIndex) => {
    const assignment = presetId ? getAssignmentForPad(presetId, padIndex) : null;
    const node = preset && assignment ? getAssignedNode(preset, assignment) : null;
    const missing = Boolean(assignment && !node);
    const on = Boolean(node && !isNodeBypassed(node));
    const assignedLabel = node ? getNodeLabel(node) : assignment?.label || tr("common.unassigned");
    return `
      <button
        class="performance-pad performance-effect-pad${assignment ? " is-assigned" : " is-empty"}${on ? " is-on" : " is-off"}${missing ? " is-missing" : ""}${padIndex === draftPadIndex ? " is-editing" : ""}"
        type="button"
        data-performance-action="effect-pad"
        data-pad-index="${padIndex}"
        aria-pressed="${on}"
      >
        <span class="performance-pad-number">${padIndex + 1}</span>
        <span class="performance-pad-main">${escapeHtml(assignedLabel)}</span>
        <span class="performance-pad-sub">${missing ? trHtml("common.missing") : assignment ? (on ? trHtml("common.on2") : trHtml("common.off")) : trHtml("setlist.tapToAssign")}</span>
      </button>
    `;
  }).join("");

  return `
    <section class="performance-pad-mode performance-pad-mode-effects" aria-label="${trHtml("setlist.effectBypassPads")}">
      <div class="performance-effect-context">
        <span>${trHtml("setlist.activePreset")}</span>
        <strong>${escapeHtml(presetName)}</strong>
        <small>${trHtml("setlist.tapAssignedPadsToToggle")}</small>
      </div>
      <div class="performance-pad-grid performance-pad-grid-${padCount}">${padHtml}</div>
      ${renderEffectAssignmentPanel(preset ? clonePreset(preset) : null)}
    </section>
  `;
}

function renderPerformancePads(): void {
  if (!rootElement) {
    return;
  }

  const markup = `
    ${renderHeader()}
    <div class="performance-pad-body">
      ${mode === "setlist" ? renderSetlistMode() : renderEffectsMode()}
    </div>
  `;
  // The engine's messages ask for this often. The same pads keep their focus and a name being typed.
  if (markup === drawnMarkup) {
    return;
  }
  const focused = focusedControl();
  const typing = rootElement.querySelector<HTMLInputElement>("#performance-setlist-name");
  const typed = typing && document.activeElement === typing ? { value: typing.value, start: typing.selectionStart, end: typing.selectionEnd } : null;
  drawnMarkup = markup;
  rootElement.innerHTML = markup;
  const nameInput = rootElement.querySelector<HTMLInputElement>("#performance-setlist-name");
  if (nameInput && typed) {
    nameInput.value = typed.value;
    nameInput.focus();
    nameInput.setSelectionRange(typed.start, typed.end);
  }
  if (focused) {
    rootElement.querySelector<HTMLElement>(focused)?.focus({ preventScroll: true });
  }
}

/** Finds the pad or button with the keyboard's focus again once it is redrawn. */
function focusedControl(): string {
  const control = document.activeElement;
  if (!(control instanceof HTMLButtonElement) || !rootElement?.contains(control)) {
    return "";
  }
  return Object.entries(control.dataset)
    .map(([key, value]) => `[data-${key.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}="${CSS.escape(value ?? "")}"]`)
    .join("");
}

/** What is set once and then left alone, kept out of the line: how many pads a setlist shows. */
async function openOptionsMenu(anchor: HTMLElement): Promise<void> {
  const padCount = getSetlistPadCount();
  const chosen = await openPopupMenu({
    label: tr("common.options"),
    anchor,
    alignEnd: true,
    items: [
      { id: "pads", label: tr("setlist.padsPerBank"), note: true },
      ...SETLIST_PAD_COUNTS.map((count) => ({
        id: String(count),
        label: String(count),
        radio: true,
        checked: count === padCount,
      })),
    ],
  });
  if (chosen) {
    setSetlistPadCount(Number.parseInt(chosen, 10));
  }
}

function handleRootClick(event: MouseEvent): void {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-performance-action]");
  if (!target || !rootElement?.contains(target)) {
    return;
  }

  const action = target.dataset.performanceAction ?? "";
  if (action === "mode") {
    const nextMode = target.dataset.mode;
    if (isPerformancePadMode(nextMode)) {
      setMode(nextMode);
    }
    return;
  }
  if (action === "options") {
    void openOptionsMenu(target);
    return;
  }
  if (action === "bank-down") {
    changeSetlistBank(-1);
    return;
  }
  if (action === "bank-up") {
    changeSetlistBank(1);
    return;
  }
  if (action === "edit-setlist") {
    startEditingSetlist();
    return;
  }
  if (action === "save-setlist-edit") {
    saveEditedSetlist();
    return;
  }
  if (action === "cancel-setlist-edit") {
    cancelEditingSetlist();
    return;
  }
  if (action === "delete-setlist") {
    void deleteCurrentSetlistWithConfirm();
    return;
  }
  if (action === "add-setlist") {
    addNewSetlist();
    return;
  }
  if (action === "setlist-slot") {
    void selectSetlistPad(Number.parseInt(target.dataset.slotIndex ?? "-1", 10));
    return;
  }
  if (action === "assign-setlist-slot") {
    // A pointer assigns by holding (handleAssignPointerDown). Enter or Space on the focused
    // button (a click with no pointer, detail 0) assigns at once, as its label promises.
    if (event.detail === 0) {
      void assignSetlistSlot(Number.parseInt(target.dataset.slotIndex ?? "-1", 10), uiState.activePresetId?.trim() ?? "");
    }
    return;
  }
  if (action === "stomp") {
    pressStomp(target.dataset.nodeId ?? "");
    renderPerformancePads();
    return;
  }
  if (action === "scene") {
    pressScene(target.dataset.sceneId ?? "");
    renderPerformancePads();
    return;
  }
  if (action === "effect-pad") {
    toggleEffectPad(Number.parseInt(target.dataset.padIndex ?? "-1", 10));
    return;
  }
  if (action === "assign-effect") {
    assignDraftPad();
    return;
  }
  if (action === "clear-effect") {
    clearDraftPad();
  }
}

function handleRootChange(event: Event): void {
  const target = event.target as HTMLSelectElement | null;
  if (!target || !rootElement?.contains(target)) {
    return;
  }

  if (target.id === "performance-assign-pad") {
    draftPadIndex = Math.max(0, Math.min(getSetlistPadCount() - 1, Number.parseInt(target.value, 10)));
    renderPerformancePads();
    return;
  }
  if (target.id === "performance-assign-effect-type") {
    draftEffectType = target.value;
    draftNodeId = "";
    renderPerformancePads();
    return;
  }
  if (target.id === "performance-assign-node") {
    draftNodeId = target.value;
    renderPerformancePads();
  }
}

const LONG_PRESS_MS = 500;

function cancelLongPress(): void {
  if (longPressTimer !== null) {
    clearTimeout(longPressTimer);
    longPressTimer = null;
  }
}

function isEditableKeyboardTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) {
    return true;
  }
  return target.isContentEditable;
}

function handleAssignPointerDown(event: PointerEvent): void {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-performance-action='assign-setlist-slot']");
  if (!target || !rootElement?.contains(target)) {
    return;
  }
  // Prevent the normal click from firing for this element
  event.preventDefault();
  cancelLongPress();

  const slotIndex = Number.parseInt(target.dataset.slotIndex ?? "-1", 10);
  target.setPointerCapture(event.pointerId);

  longPressTimer = setTimeout(() => {
    longPressTimer = null;
    void assignSetlistSlot(slotIndex, uiState.activePresetId?.trim() ?? "");
  }, LONG_PRESS_MS);
}

function handleAssignPointerUp(event: PointerEvent): void {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-performance-action='assign-setlist-slot']");
  if (!target || !rootElement?.contains(target)) {
    cancelLongPress();
    return;
  }

  if (longPressTimer !== null) {
    // Short tap — cancel long press, show hint, and load existing preset if any
    cancelLongPress();
    const slotIndex = Number.parseInt(target.dataset.slotIndex ?? "-1", 10);
    const setlist = getActiveSetlist();
    const existingPresetId = setlist?.slots[slotIndex]?.presetId?.trim() ?? "";
    if (existingPresetId) {
      void selectSetlistPad(slotIndex);
    }
    showNotification(tr("setlist.holdToAssign"), tr("setlist.pressAndHoldTheSave"));
  }
}

function handlePerformancePadsKeydown(event: KeyboardEvent): void {
  // A focused chain node or mixer card handles its own Delete (and prevents the default), so
  // one key press never removes an effect and then offers to clear a pad as well.
  if (event.key !== "Delete" || event.defaultPrevented) {
    return;
  }
  if (!rootElement || mode !== "setlist") {
    return;
  }
  if (rootElement.offsetParent === null || isEditableKeyboardTarget(event.target)) {
    return;
  }
  event.preventDefault();
  void clearSelectedSetlistSlotWithConfirm();
}

export function applyPerformancePadAppSettings(settings = uiState.appSettings): void {
  const storedMode = settings?.[SETTINGS.mode];
  mode = isPerformancePadMode(storedMode) && (storedMode !== "effects" || areEffectsPerformancePadsEnabled())
    ? storedMode
    : "setlist";
  assignments = normalizeAssignments(settings?.[SETTINGS.assignments]);
  // Any setting changing comes here, also while a bank is being named: only a bank that is gone ends that.
  if (editingSetlistId && editingSetlistId !== getActiveSetlist()?.id) {
    editingSetlistId = null;
  }
  renderPerformancePads();
}

/**
 * Redraws the pads and, unless the caller has just drawn it, the signal path bar. A state
 * or preset message draws the chain through renderActivePreset first, so they pass
 * `signalPath: false` rather than build the whole chain twice.
 */
export function refreshPerformancePads(options: { signalPath?: boolean } = {}): void {
  if (!rootElement) {
    return;
  }
  // The setlist builder beside Your Presets shows the same banks, so it is redrawn too.
  renderSetlistPadsViews();
  if (options.signalPath !== false) {
    renderSignalPathBar();
  }
}

export function initializePerformancePads(): void {
  rootElement = document.getElementById("panel-performance");
  if (!rootElement || rootElement.dataset.bound === "true") {
    return;
  }

  rootElement.dataset.bound = "true";
  registerSetlistPadsView(renderPerformancePads);
  rootElement.addEventListener("click", handleRootClick);
  rootElement.addEventListener("change", handleRootChange);
  rootElement.addEventListener("keydown", handleSetlistNameKeydown);
  rootElement.addEventListener("pointerdown", handleAssignPointerDown);
  rootElement.addEventListener("pointerdown", beginSetlistPadDrag);
  rootElement.addEventListener("pointerup", handleAssignPointerUp);
  rootElement.addEventListener("pointercancel", cancelLongPress);
  document.addEventListener("keydown", handlePerformancePadsKeydown);
  document.addEventListener(FEATURE_FLAGS_CHANGED_EVENT, () => {
    if (!areEffectsPerformancePadsEnabled() && mode === "effects") {
      setMode("setlist");
      return;
    }
    renderPerformancePads();
  });

  applyPerformancePadAppSettings();
}
