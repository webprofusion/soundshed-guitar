/**
 * The designer's undo steps. Each edit is recorded after it is made, by comparing the design with
 * how it was after the last step, so an edit that changed nothing leaves no step behind.
 *
 * An edit is named by a key: the element and the property. Edits with the same key within a second
 * of each other join into one step (a run of arrow keys, a held spinner), as do those made while
 * a drag or an open colour picker holds the step. An edit with no key is always a step of its own.
 */

import type { EffectLayout } from "../layoutTypes.js";

export const MAX_UNDO_STEPS = 50;
export const JOIN_WITHIN_MS = 1000;

export class EditHistory {
  private undoStack: string[] = [];
  private redoStack: string[] = [];
  /** The design as of the last step. */
  private current = "";
  private lastKey: string | null = null;
  private lastTime = 0;
  private held = false;
  /** The hold has not recorded anything yet, so its first edit is not joined to an older step. */
  private heldFresh = false;

  constructor(private readonly now: () => number = () => Date.now()) {}

  /** Starts again from `layout`, with no steps. */
  reset(layout: EffectLayout | null): void {
    this.undoStack = [];
    this.redoStack = [];
    this.current = layout ? JSON.stringify(layout) : "";
    this.lastKey = null;
    this.held = false;
  }

  /** Makes a step of what has changed since the last one. False when nothing has. */
  record(layout: EffectLayout, key: string | null = null): boolean {
    const next = JSON.stringify(layout);
    if (next === this.current) return false;
    const time = this.now();
    const joins = key !== null && key === this.lastKey && this.undoStack.length > 0
      && ((this.held && !this.heldFresh) || time - this.lastTime <= JOIN_WITHIN_MS);
    if (!joins) {
      this.undoStack.push(this.current);
      if (this.undoStack.length > MAX_UNDO_STEPS) this.undoStack.shift();
    }
    this.redoStack = [];
    this.current = next;
    this.lastKey = key;
    this.lastTime = time;
    this.heldFresh = false;
    return true;
  }

  /** From here to `release`, edits with one key are one step however long they take. */
  hold(): void {
    this.held = true;
    this.heldFresh = true;
  }

  release(): void {
    this.held = false;
  }

  undo(): EffectLayout | null {
    return this.step(this.undoStack, this.redoStack);
  }

  redo(): EffectLayout | null {
    return this.step(this.redoStack, this.undoStack);
  }

  private step(from: string[], to: string[]): EffectLayout | null {
    const snapshot = from.pop();
    if (snapshot === undefined) return null;
    to.push(this.current);
    this.current = snapshot;
    this.lastKey = null;
    return JSON.parse(snapshot) as EffectLayout;
  }

  /** The design as of the last step, to put back when a drag is given up. */
  lastRecorded(): EffectLayout | null {
    return this.current ? JSON.parse(this.current) as EffectLayout : null;
  }

  get undoCount(): number {
    return this.undoStack.length;
  }

  get redoCount(): number {
    return this.redoStack.length;
  }
}
