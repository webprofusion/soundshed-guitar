/**
 * The Edit popover for one model or IR: its name, category and tags. A library entry is saved
 * to the library; a file that is in no library yet is saved by whoever opened the popover
 * (`onSaveFolder`: the index keeps the edit with the file), or added to the library with it.
 *
 * The Models & IRs page and the slot dialog both open this one. An empty category stays empty:
 * nothing is filled in for the user to save by accident.
 */

import { postMessage } from "../bridge.js";
import { askToSave } from "../dialogs.js";
import { showNotification } from "../notifications.js";
import { uiState } from "../state.js";
import { findResourceById } from "../utils.js";
import { getResourceTags } from "./helpers.js";
import { getAllLibraryTagSuggestions } from "./libraryTagActions.js";
import { isFactoryProvider } from "./factoryProvider.js";
import { parseTagList } from "./tagList.js";
import { createTagPillInput, type TagPillController } from "./tagPillInput.js";
import { showTagSuggestions, suggestTagsForEdit } from "./tagSuggestions.js";
import type { ResourceType } from "./types.js";
import { tr } from "../i18n.js";

export interface EditValues {
  name: string;
  category: string;
  tags: string[];
}

export interface EditPopoverOptions extends EditValues {
  /** The library entry being edited, or "" for a file that has none. */
  resourceId: string;
  resourceType: ResourceType;
  provider?: string;
  folderPath?: string;
  onSaveFolder?: (values: EditValues) => void;
}

export interface EditPopoverHost {
  /** The `saveLocalLibraryResource` message that adds a folder's file to the library with these values. */
  buildFolderImportPayload(path: string, resourceType: ResourceType, values: EditValues): Record<string, unknown>;
  folderFileDisplayName(path: string): string;
}

export class ResourceEditPopover {
  constructor(private readonly host: EditPopoverHost) {}

  private popover: HTMLElement | null = null;
  private nameInput: HTMLInputElement | null = null;
  private categoryInput: HTMLInputElement | null = null;
  private tagsInput: HTMLInputElement | null = null;
  private tagsMount: HTMLElement | null = null;
  private tagsPill: TagPillController | null = null;
  private editing: EditPopoverOptions | null = null;
  /** The values as they opened: what Cancel compares with. */
  private openedAs = "";
  /** What had the keyboard when the popover opened; it gets it back. */
  private opener: HTMLElement | null = null;

  private bind(): boolean {
    if (this.popover) return true;
    this.popover = document.getElementById("resource-browser-edit-popover");
    this.nameInput = document.getElementById("resource-browser-edit-name") as HTMLInputElement | null;
    this.categoryInput = document.getElementById("resource-browser-edit-category") as HTMLInputElement | null;
    this.tagsInput = document.getElementById("resource-browser-edit-tags") as HTMLInputElement | null;
    this.tagsMount = document.getElementById("resource-browser-edit-tags-pills");
    if (!this.popover || !this.nameInput || !this.categoryInput || !this.tagsInput) {
      this.popover = null;
      return false;
    }
    if (this.tagsMount) this.tagsPill = createTagPillInput({ container: this.tagsMount, placeholder: tr("library.typeOrPickTags") });
    document.getElementById("resource-browser-edit-save")?.addEventListener("click", () => this.save());
    document.getElementById("resource-browser-edit-cancel")?.addEventListener("click", () => void this.cancel());
    this.popover.addEventListener("mousedown", (event) => {
      if (event.target === this.popover) void this.cancel();
    });
    this.popover.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        void this.cancel();
      }
    });
    return true;
  }

  /** Edits a library entry. */
  open(resourceId: string, resourceType: ResourceType): void {
    const resource = findResourceById(uiState.resourceLibrary[resourceType] ?? [], resourceId);
    if (!resource) {
      showNotification(tr("library.couldNotEdit"), tr("library.itIsNoLongerIn"));
      return;
    }
    this.openForValues({
      resourceId,
      resourceType,
      name: (resource.name ?? "").trim() || resource.id,
      category: (resource.category ?? "").trim(),
      tags: getResourceTags(resource),
      provider: resource.metadata?.provider,
    });
  }

  openForValues(options: EditPopoverOptions): void {
    if (isFactoryProvider(options.provider)) {
      showNotification(tr("library.builtIn"), tr("library.builtInModelsAndIrs"));
      return;
    }
    if (!this.bind() || !this.popover || !this.nameInput || !this.categoryInput || !this.tagsInput) return;

    this.editing = options;
    this.opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    this.nameInput.value = options.name.trim() || "Unnamed";
    this.categoryInput.value = options.category.trim();
    // An IR is filed under its slot; the engine keeps the old category for anything else.
    this.categoryInput.setAttribute("list", options.resourceType === "ir" ? "resource-browser-ir-categories" : "");
    this.tagsInput.value = options.tags.join(", ");
    if (this.tagsPill) {
      this.tagsPill.setSuggestions(getAllLibraryTagSuggestions(options.tags));
      this.tagsPill.setTags(options.tags);
      if (this.tagsMount) showTagSuggestions(this.tagsPill, this.tagsMount, suggestTagsForEdit(options));
    }
    this.openedAs = JSON.stringify(this.values());
    this.popover.hidden = false;
    this.nameInput.focus();
    this.nameInput.select();
  }

  close(): void {
    if (this.popover) this.popover.hidden = true;
    this.editing = null;
    if (this.opener?.isConnected) this.opener.focus({ preventScroll: true });
    this.opener = null;
  }

  private values(): EditValues {
    return {
      name: this.nameInput?.value.trim() ?? "",
      category: this.categoryInput?.value.trim() ?? "",
      tags: this.tagsPill ? this.tagsPill.getTags() : parseTagList(this.tagsInput?.value ?? ""),
    };
  }

  /** Cancel, Escape and a press outside: asks when something was changed. */
  private async cancel(): Promise<void> {
    if (this.editing && JSON.stringify(this.values()) !== this.openedAs) {
      const answer = await askToSave(tr("presets.saveTheChangesTo", { name: this.editing.name }));
      if (answer === "cancel") return;
      if (answer === "save") {
        this.save();
        return;
      }
    }
    this.close();
  }

  private save(): void {
    const editing = this.editing;
    if (!editing) return;
    const values = this.values();
    this.close();

    if (editing.resourceId) {
      postMessage({
        type: "updateLibraryResource",
        resourceType: editing.resourceType,
        resourceId: editing.resourceId,
        name: values.name || editing.resourceId,
        category: values.category,
        tags: values.tags,
      });
      showNotification(tr("common.saved"), values.name || editing.resourceId);
    } else if (editing.onSaveFolder) {
      editing.onSaveFolder(values);
    } else if (editing.folderPath) {
      const name = values.name || this.host.folderFileDisplayName(editing.folderPath);
      postMessage(this.host.buildFolderImportPayload(editing.folderPath, editing.resourceType, { ...values, name }));
      showNotification(tr("library.addedToYourLibrary"), name);
    }
  }
}
