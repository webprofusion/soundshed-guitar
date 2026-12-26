/**
 * The parametric EQ's row of band buttons. With 6 or 8 bands there is no room for every band's
 * controls at once, so the EQ dialog and the effect panel show one band's, picked here or by its
 * handle on the curve. Which band is picked is the page's own: it is not part of the sound.
 */
import { EQ_BAND_COLORS, EQ_BAND_LABELS, EQ_STANDARD_BANDS } from "./eqBands.js";
import { tr } from "./i18n.js";
import { escapeHtml } from "./utils.js";

/** Whether this many bands show one at a time, under the strip. */
export function eqShowsOneBand(count: number): boolean {
  return count > EQ_STANDARD_BANDS;
}

/** Draws the strip into `host` with `selected` pressed, or hides it when every band's controls show. */
export function renderEqBandStrip(host: HTMLElement, count: number, selected: number, onSelect: (bandIndex: number) => void): void {
  host.hidden = !eqShowsOneBand(count);
  if (host.hidden) {
    return;
  }
  if (host.childElementCount !== count) {
    host.className = "eq-band-strip";
    host.setAttribute("role", "group");
    host.setAttribute("aria-label", tr("effects.bands"));
    host.innerHTML = EQ_BAND_LABELS.slice(0, count).map((label, index) =>
      `<button type="button" class="eq-band-button" data-eq-band-button="${index}" style="--eq-band-color: ${escapeHtml(EQ_BAND_COLORS[index])}">${escapeHtml(label)}</button>`).join("");
  }
  host.querySelectorAll<HTMLButtonElement>("[data-eq-band-button]").forEach((button, index) => {
    button.setAttribute("aria-pressed", index === selected ? "true" : "false");
    button.onclick = () => onSelect(index);
  });
}
