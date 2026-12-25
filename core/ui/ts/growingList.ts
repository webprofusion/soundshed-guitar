/**
 * A long list drawn a part at a time: the first rows at once, the rest as they come into view. Drawing
 * thousands of rows took a quarter of a second for every letter typed in the search over them.
 *
 * What is not drawn yet is held by a spacer of its height (`--row-height` on the list), so the
 * scrollbar is right from the start. It works in whatever scrolls, the list itself or something round it.
 */

const ROWS_AT_ONCE = 150;
const SPACER_CLASS = "growing-list-rest";

interface Drawn {
  key: string;
  count: number;
  total: number;
  renderRows(from: number, to: number): string;
  observer: IntersectionObserver | null;
  /** Kept from the scroll events: asking the list lays the whole page out, on every letter typed. */
  scrolled: boolean;
}

const drawnLists = new WeakMap<HTMLElement, Drawn>();

function placeSpacer(list: HTMLElement, drawn: Drawn): void {
  const rest = drawn.total - drawn.count;
  let spacer = list.querySelector<HTMLElement>(`:scope > .${SPACER_CLASS}`);
  drawn.observer?.disconnect();
  if (rest <= 0) {
    spacer?.remove();
    return;
  }
  if (!spacer) {
    spacer = document.createElement("div");
    spacer.className = SPACER_CLASS;
    list.append(spacer);
  }
  spacer.style.height = `calc(${rest} * var(--row-height, 32px))`;
  // Observed afresh each time: a spacer that is still in view after a part was drawn says so again.
  drawn.observer?.observe(spacer);
}

/**
 * Draws `total` rows. With the same `key` as the last time the list keeps its place and what it had
 * drawn; with another it starts again from the top.
 */
export function drawGrowingList(list: HTMLElement, key: string, total: number, renderRows: (from: number, to: number) => string): void {
  const before = drawnLists.get(list);
  const same = before?.key === key;
  if (!before) {
    list.addEventListener("scroll", () => {
      const drawn = drawnLists.get(list);
      if (drawn) drawn.scrolled = list.scrollTop > 0;
    }, { passive: true });
  }
  // Without the observer (a test page) everything is drawn.
  const observer = before?.observer ?? (typeof IntersectionObserver === "undefined" ? null : new IntersectionObserver((entries) => {
    const drawn = drawnLists.get(list);
    if (drawn && entries.some((entry) => entry.isIntersecting)) growListTo(list, drawn.count);
  }));
  const wanted = observer ? Math.max(ROWS_AT_ONCE, same ? before.count : 0) : total;
  const drawn: Drawn = { key, total, renderRows, observer, scrolled: before?.scrolled ?? false, count: Math.min(total, wanted) };
  drawnLists.set(list, drawn);
  list.innerHTML = renderRows(0, drawn.count);
  placeSpacer(list, drawn);
  // The place is kept by itself: the list is laid out only once it is full again.
  if (!same && drawn.scrolled) list.scrollTop = 0;
}

/** Draws on until row `index` is there, and some after it. */
export function growListTo(list: HTMLElement, index: number): void {
  const drawn = drawnLists.get(list);
  if (!drawn || index < drawn.count) return;
  const from = drawn.count;
  drawn.count = Math.min(drawn.total, index + ROWS_AT_ONCE);
  const html = drawn.renderRows(from, drawn.count);
  const spacer = list.querySelector(`:scope > .${SPACER_CLASS}`);
  if (spacer) spacer.insertAdjacentHTML("beforebegin", html);
  else list.insertAdjacentHTML("beforeend", html);
  placeSpacer(list, drawn);
}
