/**
 * The Tones pages hide the signal chain, so a model or IR dragged from them has
 * nowhere to land. While such a drag is active the chain floats back in over the
 * top of the page as a drop strip, and goes away again when the drag ends.
 */

const STRIP_CLASS = "resource-drop-strip";

/**
 * Shows the drop strip if the chain is hidden. Returns the function that removes it,
 * which is safe to call when nothing was shown.
 */
export function showResourceDropStrip(onShown?: () => void): () => void {
  const bar = document.getElementById("signal-path-bar");
  // The Mix tab draws the mixer in the chain's place, so there are no nodes to drop on.
  if (!bar || bar.style.display !== "none" || bar.classList.contains("mix-tab-active")) {
    return () => {};
  }
  bar.classList.add(STRIP_CLASS);
  onShown?.();
  return () => {
    bar.classList.remove(STRIP_CLASS, "has-no-drop-target");
    bar.removeAttribute("data-drop-hint");
  };
}

/** Says on the strip what can be done: where to drop, or that this chain has nowhere to. */
export function setResourceDropStripHint(resourceType: "nam" | "ir", compatibleNodes: number): void {
  const bar = document.getElementById("signal-path-bar");
  if (!bar?.classList.contains(STRIP_CLASS)) return;
  const needed = resourceType === "ir" ? "an IR Cabinet or IR Reverb" : "a NAM Amp or NAM Pedal";
  bar.dataset.dropHint = compatibleNodes > 0
    ? `Drop on a highlighted node to load this ${resourceType === "ir" ? "IR" : "model"}`
    : `Nothing here takes ${resourceType === "ir" ? "an IR" : "a model"}: add ${needed} first`;
  bar.classList.toggle("has-no-drop-target", compatibleNodes === 0);
}
