/**
 * Audition: ▶ on a model or IR loads it into the chain for a listen, and a bar offers to
 * keep it, put back what was there, or step to its neighbours in the list it came from.
 *
 * A file that is not in the library yet plays straight from its folder; nothing is copied
 * until it is kept. Leaving the bar alone leaves the chain as it sounds.
 */

import { restoreNodeResource } from "../bridge.js";
import { showNotification } from "../notifications.js";
import { getNodeEffectInfo } from "../presetV2.js";
import { uiState } from "../state.js";
import type { GraphNode } from "../types.js";
import { sendNodeResourceUpdate } from "./commands.js";
import { getNodeResourceDisplayName } from "./nodeLabels.js";
import { getNodeResourceAtIndex } from "./nodeResources.js";
import { applyResourceItemDropToNode, findResourceLoadTarget, type NodeResourceDropSlot } from "./resourceItemDrag.js";
import type { DragResourceType, ResourceItemDragPayload, ResourceStepSource } from "./resourceItemDragEvents.js";
import { tr } from "../i18n.js";

const BAR_ID = "resource-audition-bar";

interface AuditionSession {
  presetId: string;
  nodeId: string;
  nodeLabel: string;
  slot: NodeResourceDropSlot;
  resourceType: DragResourceType;
  /** What the slot held before the first listen; an empty id and path is an empty slot. */
  original: { id: string; filePath: string; name: string; parameterValue?: number; source?: Record<string, string> };
  current: ResourceItemDragPayload;
  steps?: ResourceStepSource;
}

let session: AuditionSession | null = null;
let bar: HTMLElement | null = null;
let rowWatcher: MutationObserver | null = null;

const LISTS = ".models-list";
const ROW_CLASS = "is-auditioning";

/** Marks the row being listened to, in whichever Tones list shows it, and keeps it in view. */
function markAuditionRow(reveal: boolean): void {
  const current = session?.current;
  let found: HTMLElement | null = null;
  document.querySelectorAll<HTMLElement>(LISTS).forEach((list) => {
    list.querySelectorAll<HTMLElement>(".resource-browser-item-row[data-resource-id], .resource-browser-folder-entry[data-path]").forEach((row) => {
      const isIt = current?.kind === "library"
        ? row.dataset.resourceId === current.resourceId && row.dataset.resourceType === current.resourceType
        : current?.kind === "folder" && row.dataset.path === current.filePath;
      row.classList.toggle(ROW_CLASS, isIt);
      if (isIt) found = row;
    });
  });
  if (reveal) (found as HTMLElement | null)?.scrollIntoView({ block: "nearest" });
}

function activeNodes(): GraphNode[] {
  const preset = uiState.activePresetDraft;
  const scenes = preset?.scenes ?? [];
  const scene = scenes.find((s) => s.id === preset?.activeSceneId) ?? scenes[0];
  return scene?.graph?.nodes ?? preset?.graph?.nodes ?? [];
}

/** The session, if the preset it began in is still loaded and its node is still there. */
function liveSession(): AuditionSession | null {
  if (!session) return null;
  const stillThere = uiState.activePresetDraft?.id === session.presetId
    && activeNodes().some((node) => node.id === session?.nodeId);
  if (!stillThere) endAudition();
  return session;
}

function isUnimportedFile(payload: ResourceItemDragPayload): boolean {
  return payload.kind === "folder" && !payload.libraryResourceId;
}

async function load(into: AuditionSession, payload: ResourceItemDragPayload): Promise<void> {
  into.current = payload;
  renderBar();
  markAuditionRow(true);
  if (payload.kind === "folder" && !payload.libraryResourceId) {
    sendNodeResourceUpdate(
      into.nodeId, payload.resourceType, "", payload.filePath, into.slot.resourceIndex, undefined, into.slot.exposedResourceId,
    );
    return;
  }
  await applyResourceItemDropToNode(payload, into.nodeId, into.slot);
}

/** Loads `payload` for a listen: into the node being auditioned, or the one a click would load. */
export async function auditionResource(payload: ResourceItemDragPayload, steps?: ResourceStepSource): Promise<void> {
  const target = findResourceLoadTarget(payload.resourceType);
  if (!target) {
    const needed = payload.resourceType === "ir" ? tr("effects.irCabinetOrIrReverb") : tr("effects.namAmpOrNamPedal");
    showNotification(tr("effects.noCompatibleNode"), tr("effects.addANodeToThe", { needed }));
    return;
  }
  await auditionInto(target, payload, steps);
}

type AuditionTarget = NonNullable<ReturnType<typeof findResourceLoadTarget>>;

/**
 * A row dropped on a node. A folder file that is not in the library is auditioned there, as ▶
 * would have it: played by its path, and added only on Keep. Anything else just loads.
 */
export async function dropResourceOnNode(payload: ResourceItemDragPayload, node: AuditionTarget["node"], slot: NodeResourceDropSlot): Promise<void> {
  if (isUnimportedFile(payload)) {
    await auditionInto({ node, slot }, payload);
    return;
  }
  await applyResourceItemDropToNode(payload, node.id, slot);
}

async function auditionInto(target: AuditionTarget, payload: ResourceItemDragPayload, steps?: ResourceStepSource): Promise<void> {
  const live = liveSession();
  if (live && live.nodeId === target.node.id && live.slot.resourceIndex === target.slot.resourceIndex) {
    live.steps = steps ?? live.steps;
    await load(live, payload);
    return;
  }

  const before = getNodeResourceAtIndex(target.node, target.slot.resourceIndex);
  session = {
    presetId: uiState.activePresetDraft?.id ?? "",
    nodeId: target.node.id,
    nodeLabel: target.node.title?.trim() || getNodeEffectInfo(target.node)?.displayName || target.node.displayName || target.node.type,
    slot: target.slot,
    resourceType: payload.resourceType,
    original: {
      id: before.id,
      filePath: before.filePath,
      name: before.id || before.filePath
        ? getNodeResourceDisplayName(target.node, target.slot.resourceIndex, payload.resourceType)
        : "",
      parameterValue: before.parameterValue,
      source: before.source,
    },
    current: payload,
    steps,
  };
  await load(session, payload);
}

export function isAuditioning(): boolean {
  return session !== null;
}

function endAudition(): void {
  session = null;
  bar?.remove();
  bar = null;
  rowWatcher?.disconnect();
  rowWatcher = null;
  markAuditionRow(false);
  document.removeEventListener("keydown", handleKeyDown, true);
  document.removeEventListener("presetDirtyChanged", liveSession);
}

async function keepAudition(): Promise<void> {
  const kept = liveSession();
  if (!kept) return;
  endAudition();
  // Only now does a file from a folder go into the library.
  if (isUnimportedFile(kept.current)) {
    await applyResourceItemDropToNode(kept.current, kept.nodeId, kept.slot);
  }
  showNotification(tr("common.kept"), `${kept.current.name} → ${kept.nodeLabel}`);
}

function revertAudition(): void {
  const reverted = liveSession();
  if (!reverted) return;
  endAudition();
  const { original } = reverted;
  restoreNodeResource(reverted.nodeId, reverted.resourceType, original, reverted.slot.resourceIndex, reverted.slot.exposedResourceId);
  showNotification(tr("common.reverted"), original.name ? tr("library.isBackOn", { nodeLabel: reverted.nodeLabel, name: original.name }) : tr("library.isEmptyAgain", { nodeLabel: reverted.nodeLabel }));
}

function stepAudition(direction: 1 | -1): void {
  const live = liveSession();
  const next = live?.steps?.step(live.current, direction);
  if (live && next) void load(live, next);
}

function handleKeyDown(event: KeyboardEvent): void {
  if (!session || event.defaultPrevented || event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
  const target = event.target instanceof HTMLElement ? event.target : null;
  // Typing, a dialog, or a control elsewhere in the app keeps its own keys.
  if (target?.closest("input, textarea, select, [contenteditable], [role='slider'], .modal, [class*='popover']")) return;
  const inReach = !target || target === document.body
    || Boolean(target.closest(`#${BAR_ID}, .models-shell`));
  if (!inReach) return;

  const onButton = target?.tagName === "BUTTON";
  if ((event.key === "ArrowDown" || event.key === "ArrowUp") && session.steps) {
    stepAudition(event.key === "ArrowDown" ? 1 : -1);
  } else if (event.key === "Enter" && !onButton) {
    void keepAudition();
  } else if (event.key === "Escape") {
    revertAudition();
  } else {
    return;
  }
  event.preventDefault();
  event.stopPropagation();
}

function button(action: string, label: string, className: string): HTMLButtonElement {
  const el = document.createElement("button");
  el.type = "button";
  el.className = className;
  el.dataset.audition = action;
  el.textContent = label;
  return el;
}

function createBar(): HTMLElement {
  const el = document.createElement("div");
  el.id = BAR_ID;
  el.className = "resource-audition-bar";
  el.setAttribute("role", "region");
  el.setAttribute("aria-label", tr("library.audition"));

  const pulse = document.createElement("span");
  pulse.className = "resource-audition-pulse";
  pulse.setAttribute("aria-hidden", "true");

  const text = document.createElement("div");
  text.className = "resource-audition-text";
  const label = document.createElement("span");
  label.className = "resource-audition-label";
  const name = document.createElement("span");
  name.className = "resource-audition-name";
  name.setAttribute("aria-live", "polite");
  text.append(label, name);

  const position = document.createElement("span");
  position.className = "resource-audition-position";

  el.append(
    pulse,
    text,
    position,
    button("prev", "‹", "resource-audition-step"),
    button("next", "›", "resource-audition-step"),
    button("revert", tr("common.revert"), "resource-audition-revert"),
    button("keep", tr("common.keep"), "resource-audition-keep"),
  );
  el.addEventListener("click", (event) => {
    const action = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-audition]")?.dataset.audition;
    if (action === "prev") stepAudition(-1);
    else if (action === "next") stepAudition(1);
    else if (action === "revert") revertAudition();
    else if (action === "keep") void keepAudition();
  });
  document.body.appendChild(el);
  document.addEventListener("keydown", handleKeyDown, true);
  document.addEventListener("presetDirtyChanged", liveSession);
  // The lists redraw themselves as the chain changes; the mark has to survive that.
  rowWatcher = new MutationObserver(() => markAuditionRow(false));
  document.querySelectorAll(LISTS).forEach((list) => rowWatcher?.observe(list, { childList: true, subtree: true }));
  return el;
}

function renderBar(): void {
  if (!session) return;
  bar ??= createBar();
  const { current, steps, original, nodeLabel } = session;
  const set = (selector: string, value: string): void => {
    const el = bar?.querySelector<HTMLElement>(selector);
    if (el) el.textContent = value;
  };
  set(".resource-audition-label", tr("library.auditioningOn", { nodeLabel }));
  set(".resource-audition-name", current.name);

  const where = steps?.position?.(current) ?? null;
  set(".resource-audition-position", where ? tr("common.of", { count: where.index + 1, total: where.total }) : "");
  const stepButton = (action: string, direction: 1 | -1, title: string): void => {
    const el = bar?.querySelector<HTMLButtonElement>(`[data-audition="${action}"]`);
    if (!el) return;
    el.hidden = !steps;
    el.disabled = !where || (direction < 0 ? where.index <= 0 : where.index >= where.total - 1);
    el.title = title;
    el.setAttribute("aria-label", title);
  };
  stepButton("prev", -1, tr("library.previousInTheListUp"));
  stepButton("next", 1, tr("library.nextInTheListDown"));

  const revert = bar.querySelector<HTMLButtonElement>('[data-audition="revert"]');
  if (revert) revert.title = original.name ? tr("library.putBackEsc", { name: original.name }) : tr("library.emptyTheSlotAgainEsc");
  const keep = bar.querySelector<HTMLButtonElement>('[data-audition="keep"]');
  if (keep) {
    keep.title = isUnimportedFile(current)
      ? tr("library.keepThisOneAndAdd")
      : tr("library.keepThisOneEnter");
  }
}
