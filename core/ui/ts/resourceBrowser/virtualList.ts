/**
 * The windowed renderer behind the long lists of models and IRs: a folder's files, an index
 * listing, the library.
 *
 * A library holds hundreds of entries and the index tens of thousands of files, so only the rows
 * near the viewport are built. Row heights are not known up front (a row grows when its details
 * panel is open, and a meta line can wrap), so each one is measured after it paints and the
 * offsets are rebuilt when a measurement disagrees with the estimate.
 */

import { FOLDER_VIRTUAL_GAP, FOLDER_VIRTUAL_OVERSCAN } from "./settings.js";

export interface VirtualEntry {
  /** Stable across redraws, so a measured height stays with its row. */
  key: string;
}

/** What the list needs from the view around it, read fresh on every pass. */
export interface VirtualListHost<T extends VirtualEntry> {
  /** The scroll container the rows are drawn into. */
  getScrollElement(): HTMLElement | null;
  /** A row's height before it has been measured. */
  estimateHeight(entry: T): number;
  renderEntry(entry: T, index: number): string;
}

export class VirtualList<T extends VirtualEntry> {
  constructor(private readonly host: VirtualListHost<T>) {}

  private entries: T[] = [];

  private offsets: number[] = [];

  /** Real heights, keyed by entry, once a row has actually been measured. */
  private measuredHeights = new Map<string, number>();

  private windowQueued = false;

  private measureQueued = false;

  /** Replace the list's contents. Measurements are kept: the rows are the same. */
  setEntries(entries: T[]): void {
    this.entries = entries;
    this.rebuildOffsets();
  }

  /** Drop measured heights: call when the listing itself changed. */
  resetMeasurements(): void {
    this.measuredHeights.clear();
  }

  /** Forget one row's height, when what it shows is about to change size (its details panel). */
  forgetMeasurement(key: string): void {
    this.measuredHeights.delete(key);
    this.rebuildOffsets();
  }

  get length(): number {
    return this.entries.length;
  }

  entryAt(index: number): T | undefined {
    return this.entries[index];
  }

  indexOfKey(key: string): number {
    return this.entries.findIndex((entry) => entry.key === key);
  }

  private entryHeight(entry: T): number {
    return this.measuredHeights.get(entry.key) ?? this.host.estimateHeight(entry);
  }

  private rebuildOffsets(): void {
    this.offsets = new Array(this.entries.length);
    let offset = 0;
    this.entries.forEach((entry, index) => {
      this.offsets[index] = offset;
      offset += this.entryHeight(entry) + FOLDER_VIRTUAL_GAP;
    });
  }

  private totalHeight(): number {
    if (!this.entries.length) return 0;
    const lastIndex = this.entries.length - 1;
    return this.offsets[lastIndex] + this.entryHeight(this.entries[lastIndex]);
  }

  private indexAtOffset(offset: number): number {
    let low = 0;
    let high = this.offsets.length - 1;
    while (low <= high) {
      const middle = Math.floor((low + high) / 2);
      if (this.offsets[middle] <= offset) low = middle + 1;
      else high = middle - 1;
    }
    return Math.max(0, high);
  }

  /** How far from the end of the list the viewport's bottom edge is, in pixels. */
  distanceFromEnd(): number {
    const scrollElement = this.host.getScrollElement();
    if (!scrollElement) return Number.POSITIVE_INFINITY;
    return this.totalHeight() - (scrollElement.scrollTop + scrollElement.clientHeight);
  }

  /** Scrolls just far enough to bring a row wholly into view, then draws the window there. */
  scrollToIndex(index: number): void {
    const scrollElement = this.host.getScrollElement();
    const entry = this.entries[index];
    if (!scrollElement || !entry) return;
    const top = this.offsets[index];
    const bottom = top + this.entryHeight(entry);
    if (top < scrollElement.scrollTop) scrollElement.scrollTop = top;
    else if (bottom > scrollElement.scrollTop + scrollElement.clientHeight) scrollElement.scrollTop = bottom - scrollElement.clientHeight;
    this.renderWindow();
  }

  renderWindow(restoreScrollTop?: number): void {
    const scrollElement = this.host.getScrollElement();
    if (!scrollElement || !this.entries.length) return;
    const total = this.totalHeight();
    const maxScroll = scrollElement.clientHeight > 0
      ? Math.max(0, total - scrollElement.clientHeight)
      : Math.max(0, total);
    const scrollTop = restoreScrollTop !== undefined
      ? Math.max(0, Math.min(restoreScrollTop, maxScroll))
      : scrollElement.scrollTop;
    const viewportBottom = scrollTop + Math.max(scrollElement.clientHeight, 1);
    const firstVisible = this.indexAtOffset(scrollTop);
    const lastVisible = this.indexAtOffset(viewportBottom);
    const start = Math.max(0, firstVisible - FOLDER_VIRTUAL_OVERSCAN);
    const end = Math.min(this.entries.length, lastVisible + FOLDER_VIRTUAL_OVERSCAN + 1);
    const rows = this.entries.slice(start, end).map((entry, relativeIndex) => {
      const index = start + relativeIndex;
      return `<div class="resource-browser-virtual-entry" data-virtual-index="${index}" style="transform:translateY(${this.offsets[index]}px)">${this.host.renderEntry(entry, index)}</div>`;
    }).join("");

    // A redraw replaces the rows: the keyboard stays in the list rather than falling out of it.
    const heldFocus = scrollElement !== document.activeElement && scrollElement.contains(document.activeElement);
    scrollElement.classList.add("is-virtualized");
    scrollElement.innerHTML = `<div class="resource-browser-virtual-spacer" style="height:${total}px">${rows}</div>`;
    if (restoreScrollTop !== undefined) {
      scrollElement.scrollTop = scrollTop;
    }
    if (heldFocus) scrollElement.focus({ preventScroll: true });
    this.queueMeasurement();
  }

  queueWindowRender(): void {
    if (this.windowQueued) return;
    this.windowQueued = true;
    requestAnimationFrame(() => {
      this.windowQueued = false;
      this.renderWindow();
    });
  }

  private queueMeasurement(): void {
    if (this.measureQueued) return;
    this.measureQueued = true;
    requestAnimationFrame(() => {
      this.measureQueued = false;
      const scrollElement = this.host.getScrollElement();
      if (!scrollElement) return;
      let layoutChanged = false;
      scrollElement.querySelectorAll<HTMLElement>(".resource-browser-virtual-entry[data-virtual-index]").forEach((element) => {
        const index = Number(element.dataset.virtualIndex);
        const entry = this.entries[index];
        if (!entry) return;
        const measuredHeight = Math.ceil(element.offsetHeight);
        if (measuredHeight > 0 && this.measuredHeights.get(entry.key) !== measuredHeight) {
          this.measuredHeights.set(entry.key, measuredHeight);
          layoutChanged = true;
        }
      });
      if (layoutChanged) {
        this.rebuildOffsets();
        this.renderWindow();
      }
    });
  }
}
