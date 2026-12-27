/**
 * A tooltip for every control. Where the markup writes a `title` that is the tip; a control without
 * one gets its name as the pointer comes over it: its aria-label, its field label, or the caption
 * beside it. Text a button already shows in full is not repeated, only text that is cut short.
 */

const CONTROLS = [
  "button",
  "select",
  "input",
  "textarea",
  "summary",
  "a[href]",
  "label",
  "[role='button']",
  "[role='tab']",
  "[role='slider']",
  "[role='switch']",
  "[role='checkbox']",
  "[role='radio']",
  "[role='option']",
  "[role='menuitem']",
].join(",");

/** Captions drawn beside a control and not tied to it with `for` or aria-labelledby. */
const CAPTIONS = [
  ".node-param-label",
  ".knob-label",
  ".toggle-label",
  ".flyout-param-label",
  ".custom-control-label",
  ".control-stack-label",
].join(",");

const CAPTION_LEVELS = 3;

/** The tips written here, so that a name that has changed since is read again, and no other is touched. */
const written = new WeakMap<HTMLElement, string>();

function clean(text: string | null | undefined): string {
  return (text ?? "").replace(/\s+/g, " ").trim();
}

/** What the element shows: innerText leaves out hidden parts (and jsdom has none). */
function shownText(el: HTMLElement): string {
  return clean(typeof el.innerText === "string" ? el.innerText : el.textContent);
}

function captionBeside(el: HTMLElement): string {
  let parent = el.parentElement;
  for (let level = 0; parent && level < CAPTION_LEVELS; level += 1, parent = parent.parentElement) {
    const captions = parent.querySelectorAll<HTMLElement>(CAPTIONS);
    // More than one caption is a row of controls: none of them is known to be this one's.
    if (captions.length > 1) return "";
    if (captions.length === 1) return shownText(captions[0]);
  }
  return "";
}

function fieldLabel(el: HTMLElement): string {
  if (!("labels" in el)) return "";
  const labels = Array.from((el as HTMLInputElement).labels ?? []);
  return clean(labels.map((label) => {
    // A label around its control holds the control's text too (a select's options).
    const copy = label.cloneNode(true) as HTMLElement;
    copy.querySelectorAll("select, input, textarea, button, output").forEach((control) => control.remove());
    return copy.textContent;
  }).join(" "));
}

function nameOf(el: HTMLElement): string {
  const label = clean(el.getAttribute("aria-label"));
  if (label) return label;
  const ids = clean(el.getAttribute("aria-labelledby"));
  if (ids) {
    const text = clean(ids.split(" ").map((id) => document.getElementById(id)?.textContent ?? "").join(" "));
    if (text) return text;
  }
  return fieldLabel(el);
}

function isField(el: HTMLElement): boolean {
  if (el instanceof HTMLInputElement) return !["button", "submit", "reset"].includes(el.type);
  return el instanceof HTMLSelectElement || el instanceof HTMLTextAreaElement || el.getAttribute("role") === "slider";
}

/** Whether any of the element's text runs past its box and is cut off. */
function isCut(el: HTMLElement): boolean {
  return [el, ...Array.from(el.querySelectorAll<HTMLElement>("*"))].some((part) =>
    part.scrollWidth > part.clientWidth + 1 && part.clientWidth > 0
      && getComputedStyle(part).overflowX !== "visible");
}

/** The tip for a control with no title of its own, or "" where it would tell nothing new. */
export function controlTip(el: HTMLElement): string {
  if (el instanceof HTMLLabelElement) {
    // A switch is a hidden checkbox in a label: the pointer only ever meets the label.
    const control = el.control;
    if (!control) return "";
    const tip = clean(control.title) || nameOf(control) || captionBeside(control);
    return tip === shownText(el) && !isCut(el) ? "" : tip;
  }
  if (isField(el)) {
    return nameOf(el) || captionBeside(el) || clean(el.getAttribute("placeholder"));
  }
  const text = shownText(el);
  const name = nameOf(el) || text;
  return name === text && !isCut(el) ? "" : name;
}

function showTip(event: PointerEvent): void {
  if (event.pointerType === "touch" || !(event.target instanceof Element)) return;
  const el = event.target.closest<HTMLElement>(CONTROLS);
  if (!el || (el.title && el.title !== written.get(el))) return;
  const tip = controlTip(el);
  if (tip) {
    written.set(el, tip);
    if (el.title !== tip) el.title = tip;
  } else if (el.title) {
    written.delete(el);
    el.removeAttribute("title");
  }
}

export function initializeControlTips(): void {
  document.addEventListener("pointerover", showTip, { capture: true, passive: true });
}
