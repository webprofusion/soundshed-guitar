/**
 * Which of the Play panel's two halves is on screen, at compact density.
 *
 * The full layout shows the signal chain and the selected node's controls at the
 * same time, stacked. On a 400px-tall window that split gives the chain 75px and
 * the controls 211px, and neither is comfortable: the chain loses its node labels
 * and the controls lose their knobs below the fold. They are also rarely wanted
 * at the same moment — you pick a node, then you work on it.
 *
 * So at compact density they take turns. The chain gets the whole stage, which is
 * enough for full-size nodes with labels and for parallel branches to stack.
 * Selecting a node gives the same space to the params panel, whose header has the
 * way back to the chain.
 *
 * Inert at full density, in a compact window tall enough to show both halves
 * (`isCompactSplit`), and on every panel but Play: `navigation.ts` stamps
 * `data-main-panel` on the root, and the CSS reads both.
 *
 * This is a leaf: it imports nothing but `compactMode`. Persisting the choice
 * happens the other way round — it announces `compactStageChanged` and
 * `navigation.ts`, which owns the view state, writes it down.
 */

import { isCompactStaged } from "./compactMode.js";

export type CompactStage = "chain" | "detail";

const STAGE_VALUES: readonly CompactStage[] = ["chain", "detail"];

/**
 * Chain first. The detail stage opens on "No Effect Selected" until something is
 * picked, and starting on a panel that tells you to go somewhere else is a poor
 * first screen; the chain is also what orients you in a rig you did not build
 * this minute.
 */
const DEFAULT_STAGE: CompactStage = "chain";

let stage: CompactStage = DEFAULT_STAGE;

export function isCompactStage(value: unknown): value is CompactStage {
  return typeof value === "string" && STAGE_VALUES.includes(value as CompactStage);
}

function applyStage(): void {
  document.documentElement.dataset.compactStage = stage;
}

export function getCompactStage(): CompactStage {
  return stage;
}

/** Apply a stage without announcing it — for a value restored from view state. */
export function applyCompactStage(next: CompactStage): void {
  stage = next;
  applyStage();
}

export function setCompactStage(next: CompactStage): void {
  if (next === stage) {
    return;
  }
  applyCompactStage(next);
  window.dispatchEvent(new CustomEvent("compactStageChanged", { detail: { stage: next } }));
}

/**
 * Bring the node controls into view, if the chain has their place.
 *
 * Called when the user picks a node in the chain. Deliberately not called when
 * the panel re-renders for its own reasons — a state message that happens to
 * restore a selection must not yank the user off the chain mid-edit.
 */
export function revealCompactNodeDetail(): void {
  if (!isCompactStaged()) {
    return;
  }
  // Before the stage: `navigation.ts` puts the pads away, which share it.
  window.dispatchEvent(new CustomEvent("compactNodeDetailRevealed"));
  setCompactStage("detail");
}

export function initCompactStage(): void {
  applyStage();
}
