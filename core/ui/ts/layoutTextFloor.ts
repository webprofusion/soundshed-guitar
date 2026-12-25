/**
 * Keeps the names and values in a custom layout readable when it is drawn small.
 *
 * A layout says how large its text is and is then scaled as a whole to fit the panel, so 10px text in a
 * layout drawn at 70% was 7px. css/text-floor.css holds it to 11px on screen, and no more than 1.6 times
 * the size the layout gives it, past which it would run into its neighbours. The saved layout is not
 * touched: this puts what the CSS needs to know on the drawn elements.
 */

const SIZED_TEXT = ".custom-control-label, .custom-layout-control .node-param-value, .custom-layout-text-label";

/** Once per drawn layout: the size each text was given, which an !important rule cannot read from `style`. */
export function markLayoutText(container: HTMLElement): void {
  container.classList.add("has-text-floor");
  container.querySelectorAll<HTMLElement>(SIZED_TEXT).forEach((text) => {
    if (text.style.fontSize) {
      text.style.setProperty("--own-size", text.style.fontSize);
    }
  });
  // Default controls on a backdrop with a scale of their own (one with an area is set as it is fitted).
  for (const child of Array.from(container.children)) {
    const scale = child instanceof HTMLElement ? /scale\([^,)]+,\s*([\d.]+)/.exec(child.style.transform) : null;
    if (scale) {
      setControlsScale(child as HTMLElement, Number.parseFloat(scale[1]));
    }
  }
}

export function setLayoutScale(container: HTMLElement, scale: number): void {
  container.style.setProperty("--layout-scale", String(scale));
}

export function setControlsScale(wrapper: HTMLElement, scale: number): void {
  wrapper.style.setProperty("--controls-scale", String(scale));
}
