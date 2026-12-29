/** The designer's toolbar: the layout's name, and the tools that act on the whole design. */

import { tr } from "../i18n.js";
import { openPopupMenu } from "../popupMenu.js";
import { showValue } from "./fields.js";
import type { DesignerActions } from "./shortcuts.js";

export interface ToolbarActions extends DesignerActions {
  close: () => void;
  rename: (name: string) => void;
  openAdd: (anchor: HTMLElement) => void;
  importFile: () => void;
  exportFile: () => void;
  reset: () => void;
  duplicateLayout: () => void;
  deleteLayout: () => void;
}

export interface ToolbarState {
  name: string;
  unsaved: boolean;
  undoCount: number;
  redoCount: number;
  gridOn: boolean;
  previewing: boolean;
  saving: boolean;
  canDelete: boolean;
}

export class DesignerToolbar {
  private readonly nameField: HTMLInputElement;
  private readonly buttons = new Map<string, HTMLButtonElement>();
  private state: ToolbarState | null = null;

  constructor(private readonly root: HTMLElement, private readonly actions: ToolbarActions) {
    this.nameField = root.querySelector<HTMLInputElement>("#layout-designer-name")!;
    this.nameField.addEventListener("change", () => actions.rename(this.nameField.value));
    this.nameField.addEventListener("keydown", (event) => {
      if (event.key === "Enter") this.nameField.blur();
    });
    this.bind("close", actions.close);
    this.bind("save", actions.save);
    this.bind("undo", actions.undo);
    this.bind("redo", actions.redo);
    this.bind("grid-toggle", actions.toggleGrid);
    this.bind("preview-toggle", actions.togglePreview);
    this.bind("zoom-out", () => actions.zoomBy(-0.25));
    this.bind("zoom-in", () => actions.zoomBy(0.25));
    this.bind("zoom-fit", actions.fit);
    this.bind("zoom-reset", actions.actualSize);
    this.bind("import", actions.importFile);
    this.bind("export", actions.exportFile);
    this.bind("reset", actions.reset);
    this.bind("duplicate", actions.duplicateLayout);
    this.bind("delete", actions.deleteLayout);
    this.bind("add", (button) => actions.openAdd(button));
    this.bind("more", (button) => void this.openMore(button));
  }

  get addButton(): HTMLElement {
    return this.buttons.get("add") ?? this.root;
  }

  private bind(id: string, run: (button: HTMLButtonElement) => void): void {
    const button = this.root.querySelector<HTMLButtonElement>(`#layout-designer-${id}`);
    if (!button) return;
    this.buttons.set(id, button);
    button.addEventListener("click", () => run(button));
  }

  private async openMore(anchor: HTMLElement): Promise<void> {
    const chosen = await openPopupMenu({
      anchor,
      alignEnd: true,
      label: tr("common.more3"),
      items: [
        { id: "import", label: tr("common.import") },
        { id: "export", label: tr("layouts.export") },
        { id: "reset", label: tr("common.reset"), separator: true },
        { id: "duplicate", label: tr("common.duplicate"), disabled: this.state?.saving },
        { id: "delete", label: tr("common.delete"), danger: true, disabled: !this.state?.canDelete, separator: true },
      ],
    });
    switch (chosen) {
      case "import": this.actions.importFile(); break;
      case "export": this.actions.exportFile(); break;
      case "reset": this.actions.reset(); break;
      case "duplicate": this.actions.duplicateLayout(); break;
      case "delete": this.actions.deleteLayout(); break;
    }
  }

  showEffect(name: string): void {
    const title = this.root.querySelector<HTMLElement>("#layout-designer-title");
    if (!title) return;
    title.textContent = name;
    title.title = name;
  }

  showZoom(zoom: number): void {
    const label = this.root.querySelector("#layout-designer-zoom-label");
    if (label) label.textContent = `${Math.round(zoom * 100)}%`;
  }

  show(state: ToolbarState): void {
    this.state = state;
    // Not over a name that is still being typed.
    if (document.activeElement !== this.nameField || this.nameField.value === this.nameField.defaultValue) showValue(this.nameField, state.name);
    const unsaved = this.root.querySelector<HTMLElement>("#layout-designer-unsaved");
    if (unsaved) unsaved.hidden = !state.unsaved;

    this.showStep("undo", state.undoCount, tr("layouts.undoCtrlZ"), tr("layouts.undoCtrlZSteps", { count: state.undoCount }));
    this.showStep("redo", state.redoCount, tr("layouts.redoCtrlY"), tr("layouts.redoCtrlYSteps", { count: state.redoCount }));
    this.showToggle("grid-toggle", state.gridOn, state.gridOn ? tr("layouts.gridOnMovesSnapTo") : tr("layouts.gridOffG"));
    this.showToggle("preview-toggle", state.previewing, state.previewing ? tr("layouts.previewTheControlsPlayThe") : tr("layouts.previewTheLayoutP"));

    const save = this.buttons.get("save");
    if (save) {
      save.disabled = state.saving;
      save.textContent = state.saving ? tr("common.saving") : tr("common.save");
    }
    const enable = (id: string, enabled: boolean) => {
      const button = this.buttons.get(id);
      if (button) button.disabled = !enabled;
    };
    enable("add", !state.previewing);
    enable("duplicate", !state.saving);
    enable("delete", state.canDelete);
  }

  private showStep(id: string, count: number, plain: string, counted: string): void {
    const button = this.buttons.get(id);
    if (!button) return;
    button.disabled = count === 0;
    button.title = count === 0 ? plain : counted;
  }

  private showToggle(id: string, on: boolean, title: string): void {
    const button = this.buttons.get(id);
    if (!button) return;
    button.classList.toggle("active", on);
    button.setAttribute("aria-pressed", String(on));
    button.title = title;
  }
}
