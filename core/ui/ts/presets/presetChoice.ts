/** A small searchable list of presets under a button, for adding one to something. */

import { htmlTag, htmlText } from "../htmlBuild.js";
import { closePopupMenu, openPopupPanel } from "../popupMenu.js";
import { uiState } from "../state.js";
import { tr } from "../i18n.js";

const MAX_ROWS = 200;

export function choosePreset(anchor: HTMLElement, label: string, leaveOut: readonly string[], onChoose: (presetId: string) => void): void {
  const choices = uiState.presets
    .filter((preset) => !leaveOut.includes(preset.id))
    .map(({ id, name }) => ({ id, name }))
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" }));

  void openPopupPanel({
    anchor,
    label,
    className: "preset-choice",
    build(panel) {
      panel.innerHTML = `${htmlTag("input", { type: "search", class: "preset-choice-search", placeholder: tr("common.searchPresets"), "aria-label": tr("common.searchPresets") })}
        <div class="preset-choice-list scrollbar-thin"></div>`;
      const search = panel.querySelector<HTMLInputElement>("input")!;
      const list = panel.querySelector<HTMLElement>(".preset-choice-list")!;
      const draw = (): void => {
        const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
        const shown = choices.filter(({ name }) => words.every((word) => name.toLowerCase().includes(word))).slice(0, MAX_ROWS);
        list.innerHTML = shown.length
          ? shown.map(({ id, name }) => htmlTag("button", { type: "button", class: "popup-menu-item", "data-preset-id": id }, htmlText(name))).join("")
          : `<div class="popup-menu-note">${htmlText(tr("common.nothingMatches"))}</div>`;
      };
      search.addEventListener("input", draw);
      list.addEventListener("click", (event) => {
        const id = (event.target as Element | null)?.closest<HTMLElement>("[data-preset-id]")?.dataset.presetId;
        if (!id) return;
        closePopupMenu();
        onChoose(id);
      });
      draw();
    },
  });
}
