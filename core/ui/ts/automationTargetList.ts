/** The list a mapping's target is picked from: a search box over the sections of buildTargetOptions. */

import { targetSectionLabel } from "./automationTargets.js";
import { tr, trHtml } from "./i18n.js";
import type { AutomationTargetOption, AutomationTargetSection } from "./midiMapping.js";
import { escapeHtml } from "./utils.js";

/** The options whose label or group has every word of `query`, each address once, where it comes first. */
export function searchTargetOptions(options: readonly AutomationTargetOption[], query: string): AutomationTargetOption[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [...options];
  const seen = new Set<string>();
  return options.filter((option) => {
    const text = `${option.label}\n${option.group}`.toLowerCase();
    if (seen.has(option.address) || !words.every((word) => text.includes(word))) return false;
    seen.add(option.address);
    return true;
  });
}

function renderSection(section: AutomationTargetSection, options: AutomationTargetOption[], current: string, searching: boolean): string {
  let group = "";
  const rows = options.map((option) => {
    // The other sections are short enough to read without a heading for each group.
    const heading = section === "effects" && !searching && option.group !== group ? `<div class="automation-target-group">${escapeHtml(option.group)}</div>` : "";
    group = option.group;
    const chosen = option.address === current;
    return `${heading}<button type="button" class="automation-target-option${chosen ? " is-chosen" : ""}" data-target-address="${escapeHtml(option.address)}" aria-pressed="${chosen}">${escapeHtml(option.label)}</button>`;
  }).join("");
  const title = escapeHtml(targetSectionLabel(section));
  return section === "effects" && !searching
    ? `<details class="automation-target-section"><summary>${title}</summary>${rows}</details>`
    : `<div class="automation-target-section"><div class="automation-target-heading">${title}</div>${rows}</div>`;
}

/** Fills `host`. `current` is marked; `onChoose` is told the address pressed, which is then marked. */
export function mountTargetList(host: HTMLElement, options: readonly AutomationTargetOption[], current: string, onChoose: (address: string) => void): void {
  host.innerHTML = `<input type="search" class="automation-target-search" placeholder="${trHtml("midi.searchControls")}" aria-label="${trHtml("midi.searchControls")}" />`
    + `<div class="automation-target-list" role="group" aria-label="${trHtml("midi.targetParameter")}"></div>`;
  const search = host.querySelector<HTMLInputElement>("input")!;
  const list = host.querySelector<HTMLElement>(".automation-target-list")!;
  let chosen = current;
  const draw = (): void => {
    const shown = searchTargetOptions(options, search.value);
    const searching = Boolean(search.value.trim());
    const sections = [...new Set(shown.map((option) => option.section))];
    list.innerHTML = sections.map((section) => renderSection(section, shown.filter((option) => option.section === section), chosen, searching)).join("")
      || `<p class="automation-target-none">${escapeHtml(tr("midi.noControlsMatch"))}</p>`;
  };
  search.addEventListener("input", draw);
  list.addEventListener("click", (event) => {
    const button = (event.target as HTMLElement).closest<HTMLElement>("[data-target-address]");
    if (!button) return;
    chosen = button.dataset.targetAddress ?? "";
    list.querySelectorAll<HTMLElement>("[data-target-address]").forEach((row) => {
      const on = row.dataset.targetAddress === chosen;
      row.classList.toggle("is-chosen", on);
      row.setAttribute("aria-pressed", String(on));
    });
    onChoose(chosen);
  });
  draw();
}
