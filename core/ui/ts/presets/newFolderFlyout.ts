/**
 * The New folder button of a preset list's filter row, and the flyout it opens for the name. The
 * folder goes inside the one on show, or at the top level from Recents, Favourites and All Presets.
 */

import { htmlText } from "../htmlBuild.js";
import { tr, trHtml } from "../i18n.js";
import { closePopupMenu, openPopupPanel } from "../popupMenu.js";
import { createFolder, getCurrentRealPresetFolder } from "./folderControls.js";

/** What the button does now: it names the folder the new one goes in. */
function newFolderTitle(): string {
  const parent = getCurrentRealPresetFolder();
  return parent ? tr("presets.newFolderIn", { name: parent.name }) : tr("presets.newFolder");
}

export function syncNewFolderButton(button: HTMLElement | null): void {
  if (!button) return;
  button.title = newFolderTitle();
  button.setAttribute("aria-label", button.title);
}

export function openNewFolderFlyout(anchor: HTMLElement): void {
  // Where it goes is settled as it opens, and is what the title says.
  const parentId = getCurrentRealPresetFolder()?.id;
  const title = newFolderTitle();
  void openPopupPanel({
    anchor,
    label: title,
    className: "models-popover preset-new-folder-flyout",
    build(panel) {
      panel.innerHTML = `<div class="preset-new-folder-title">${htmlText(title)}</div>
        <form class="preset-new-folder-form">
          <input class="models-popover-search" type="text" placeholder="${trHtml("app.folderName")}" aria-label="${trHtml("common.name")}" autocomplete="off" />
          <button class="btn btn-primary" type="submit" disabled>${trHtml("presets.create")}</button>
        </form>`;
      const name = panel.querySelector<HTMLInputElement>("input")!;
      const create = panel.querySelector<HTMLButtonElement>("button")!;
      name.addEventListener("input", () => { create.disabled = !name.value.trim(); });
      panel.querySelector("form")!.addEventListener("submit", (event) => {
        event.preventDefault();
        if (!name.value.trim()) return;
        closePopupMenu();
        createFolder(name.value, parentId);
      });
    },
  });
}
