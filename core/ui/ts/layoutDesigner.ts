/**
 * The layout designer: the editor for a custom effect layout, in a view that fills the window.
 *
 * This file owns the open design, the selection and the toolbar, and joins up the parts in
 * ./layoutDesigner/: the drawing surface (layoutCanvas, surfaceView, surfaceInput), the Add list,
 * the layers, the properties panels, the undo steps (editHistory), and saving (layoutStore).
 */

import { askToSave, isDialogOpen, showConfirm } from "./dialogs.js";
import { topOpenModal } from "./modalEscape.js";
import { tr, trHtml } from "./i18n.js";
import {
  ADD_BACKGROUND_SELECT_ID, enhanceImageSelects,
} from "./layoutDesigner/imagePicker.js";
import { addBackground, addChoiceOf, addListHtml, addToLayout, createDefaultLayout, uniqueLayoutName, type AddChoice } from "./layoutDesigner/addList.js";
import { CanvasProperties } from "./layoutDesigner/canvasProperties.js";
import { renderDefaultControlsProperties } from "./layoutDesigner/defaultControlsProperties.js";
import { DesignerToolbar } from "./layoutDesigner/designerToolbar.js";
import { EditHistory } from "./layoutDesigner/editHistory.js";
import { elementMenuItems, type ElementAction } from "./layoutDesigner/elementMenu.js";
import { ElementProperties } from "./layoutDesigner/elementProperties.js";
import {
  copyElement, elementExists, elementKey, elementPosition, findControl, findOverlay, isResourceControl, pasteElement, pasteOffset, removeElement, restackElement,
  sameElement, setElementPosition, type CopiedElement, type ElementNames,
} from "./layoutDesigner/elements.js";
import { input, showValue } from "./layoutDesigner/fields.js";
import { keepPointInside, type Point } from "./layoutDesigner/geometry.js";
import { imageOptionsHtml } from "./layoutDesigner/images.js";
import { bindLayersList, renderLayersList, type LayersListHost } from "./layoutDesigner/layersList.js";
import { LayoutCanvas } from "./layoutDesigner/layoutCanvas.js";
import { LayoutStore } from "./layoutDesigner/layoutStore.js";
import { findLiveEffect, liveResourcesKey, showPlayedValues, toggleLiveBypass, type LiveEffect } from "./layoutDesigner/livePreview.js";
import type { LayoutPropertiesHost } from "./layoutDesigner/propertiesHost.js";
import { resourceCandidates } from "./layoutDesigner/resourceCandidates.js";
import { isTypingTarget, runShortcut, type DesignerActions } from "./layoutDesigner/shortcuts.js";
import { watchSidebar } from "./layoutDesigner/sidebarEnhancements.js";
import { closeLayoutSizePreview, isLayoutSizePreviewOpen } from "./layoutDesigner/sizePreview.js";
import { statusText } from "./layoutDesigner/statusLine.js";
import { SurfaceInput } from "./layoutDesigner/surfaceInput.js";
import { SurfaceView } from "./layoutDesigner/surfaceView.js";
import type { LayoutResourceCandidate, SelectedElement } from "./layoutDesigner/types.js";
import { ensureLayoutImagesLoaded } from "./layoutImages.js";
import { copyOfLayout, getAvailableLayoutEntries, getLayoutPreferenceRules, showSavedLayout, type LayoutResolutionContext } from "./layoutPreferences.js";
import { generateLayoutId, layoutGridSize, layoutLookupKey, normalizeBackgroundLayers } from "./layoutTypes.js";
import type { EffectLayout, LayoutLibraryEntry } from "./layoutTypes.js";
import { showNotification } from "./notifications.js";
import { isPopupMenuOpen, closePopupMenu, openPopupMenu, openPopupPanel } from "./popupMenu.js";
import { EffectTypeRegistry } from "./presetV2.js";
import type { ParameterDef } from "./presetV2.js";
import { uiState } from "./state.js";

/** Below these widths the Add list folds into a button, and the panels go under the surface. */
const NARROW_BELOW = 1100;
const SMALL_BELOW = 720;

/** The position fields of each kind of element, which follow it while it is dragged. */
const POSITION_FIELDS: Record<string, string> = { control: "prop-pos", label: "prop-label-pos", overlay: "prop-overlay", defaultControls: "prop-dc-offset" };

export interface OpenDesignerOptions {
  /** The blend a per-blend layout is for, its name, and the controls it offers. */
  blendId?: string;
  blendName?: string;
  blendParamDefs?: ParameterDef[];
  /** Where the effect it is opened from looks for its layout. Left out when opened from a list. */
  shownOn?: LayoutResolutionContext;
  /** The node it is opened from, which the preview plays. */
  nodeId?: string;
}

interface DesignerDom {
  modal: HTMLElement;
  content: HTMLElement;
  viewport: HTMLElement;
  sidebar: HTMLElement;
  layers: HTMLElement;
  addPanel: HTMLElement;
  status: HTMLElement;
  message: HTMLElement;
  importFile: HTMLInputElement;
}

export class LayoutDesignerModal {
  private dom: DesignerDom | null = null;
  private toolbar!: DesignerToolbar;
  private canvas!: LayoutCanvas;
  private view!: SurfaceView;
  private surface!: SurfaceInput;

  private layout: EffectLayout | null = null;
  private effectType = "";
  private blendId = "";
  private nodeId: string | null = null;
  private shownOn: LayoutResolutionContext | null = null;
  private paramDefs: ParameterDef[] = [];
  private resources: LayoutResourceCandidate[] = [];
  /** What a layout with no name of its own is called: the effect, and its blend. */
  private effectName = "";
  private isFactoryLayout = false;
  private isNewLayout = true;

  private selected: SelectedElement = null;
  private gridOn = true;
  private previewing = false;
  /** The models and IRs the preview was drawn with. */
  private previewedResources = "";
  private readonly history = new EditHistory();
  /** The design as last saved, or as it was opened, to tell whether closing would lose anything. */
  private savedAs = "";
  /** The field an edit is coming from, which names its undo step. */
  private fieldInUse: string | null = null;
  private clipboard: { copied: CopiedElement; offset: number } | null = null;
  private finishTextEdit: (() => void) | null = null;
  /** Set while the question about unsaved changes is on screen, so Escape does not ask it twice. */
  private confirmingClose = false;
  private returnFocusTo: HTMLElement | null = null;
  private onCloseCallback?: (didSave: boolean) => void;

  private readonly store = new LayoutStore({
    getLayout: () => this.layout,
    getEffectType: () => this.effectType,
    getBlendId: () => this.blendId,
    getKnownControlKeys: () => new Set([...this.paramDefs.map((def) => def.key), ...this.resources.map((slot) => slot.controlKey)]),
    commitPendingEdit: () => this.commitPendingEdit(),
    setSaving: () => this.updateToolbar(),
    showSaveProblem: (message) => this.showMessage(message),
    notifySaved: (layout, savedAs) => {
      this.savedAs = savedAs;
      this.isNewLayout = false;
      this.isFactoryLayout = false;
      if (this.shownOn && layout.layoutId) showSavedLayout(this.shownOn, layout.layoutId);
      this.updateToolbar();
    },
    importLayout: (layout) => {
      this.leavePreview();
      this.layout = layout;
      this.selected = null;
      this.changed(null);
      this.renderSidebar();
      this.view.fit(1);
    },
    takeImportFile: () => {
      const file = this.dom?.importFile.files?.[0] ?? null;
      if (this.dom) this.dom.importFile.value = "";
      return file;
    },
    isDirty: () => this.isDirty(),
    closeModal: (didSave) => this.close(didSave),
  });

  private readonly propertiesHost: LayoutPropertiesHost = {
    getLayout: () => this.layout,
    getParamDefs: () => this.paramDefs,
    getResourceCandidates: () => this.resources,
    getSidebarContent: () => this.dom?.sidebar ?? null,
    changed: () => this.changed(this.fieldInUse && `${elementKey(this.selected)}/${this.fieldInUse}`),
    renderSidebar: () => this.renderSidebar(),
    holdStep: () => this.history.hold(),
    releaseStep: () => this.history.release(),
    removeSelected: () => this.removeSelected(),
    getDrawnSize: () => this.drawnSize(),
    renderImageOptionsHtml: imageOptionsHtml,
    isResourceControl,
  };
  private readonly canvasProperties = new CanvasProperties(this.propertiesHost);
  private readonly elementProperties = new ElementProperties(this.propertiesHost);

  private readonly layersHost: LayersListHost = {
    getLayout: () => this.layout,
    getNames: () => this.names(),
    getSelected: () => this.selected,
    select: (element) => {
      this.commitPendingEdit();
      this.select(element);
    },
    openMenu: (element, at) => {
      this.commitPendingEdit();
      this.select(element);
      void this.openElementMenu(element, at);
    },
  };

  private readonly actions: DesignerActions = {
    save: () => void this.store.save(),
    undo: () => this.step("undo"),
    redo: () => this.step("redo"),
    cut: () => this.cutSelected(),
    copy: () => this.copySelected(),
    paste: () => this.paste(),
    duplicate: () => this.duplicateSelected(),
    remove: () => this.removeSelected(),
    nudge: (dx, dy, coarse) => this.nudge(dx, dy, coarse),
    restack: (forward) => this.restack(forward),
    toggleGrid: () => this.setGrid(!this.gridOn),
    togglePreview: () => (this.previewing ? this.leavePreview() : this.enterPreview()),
    zoomBy: (step) => this.view.zoomTo(this.view.zoom + step),
    fit: () => this.view.fit(),
    actualSize: () => this.view.zoomTo(1),
    goBack: () => this.goBack(),
  };

  // === Setting up ===

  initialize(): void {
    if (this.dom) return;
    const find = (id: string) => document.getElementById(`layout-designer-${id}`);
    const modal = find("modal");
    const canvas = find("canvas");
    const viewport = find("canvas-wrapper");
    if (!modal || !canvas || !viewport) {
      console.warn("LayoutDesignerModal: modal element not found");
      return;
    }
    const dom: DesignerDom = {
      modal,
      viewport,
      content: modal.querySelector<HTMLElement>(".layout-designer-content")!,
      sidebar: find("sidebar-content")!,
      layers: find("layers")!,
      addPanel: find("add-panel")!,
      status: find("status")!,
      message: find("message")!,
      importFile: find("import-file") as HTMLInputElement,
    };
    this.dom = dom;

    this.canvas = new LayoutCanvas(canvas, find("grid")!, find("controls")!, {
      getLayout: () => this.layout,
      getEffectType: () => this.effectType,
      getParamDefs: () => this.paramDefs,
      getResourceCandidates: () => this.resources,
      getSelected: () => this.selected,
      isPreviewing: () => this.previewing,
      getLiveEffect: () => this.liveEffect(),
    });
    this.view = new SurfaceView(viewport, canvas, () => {
      this.canvas.drawGrid(this.gridOn && !this.previewing, this.view.zoom);
      this.toolbar.showZoom(this.view.zoom);
    });
    this.toolbar = new DesignerToolbar(dom.content, {
      ...this.actions,
      close: () => void this.requestClose(),
      rename: (name) => this.rename(name),
      openAdd: (anchor) => this.openAddFlyout(anchor),
      importFile: () => dom.importFile.click(),
      exportFile: () => void this.store.exportLayout(),
      reset: () => this.reset(),
      duplicateLayout: () => this.duplicateLayout(),
      deleteLayout: () => void this.confirmDelete(),
    });
    this.surface = new SurfaceInput(viewport, this.canvas, this.view, {
      getLayout: () => this.layout,
      getSelected: () => this.selected,
      isPreviewing: () => this.previewing,
      isGridOn: () => this.gridOn,
      commitPendingEdit: () => this.commitPendingEdit(),
      select: (element) => this.select(element),
      dragMoved: () => {
        this.updateStatus();
        this.showPlace();
      },
      dragEnded: () => this.changed(null),
      dragCancelled: () => {
        const before = this.history.lastRecorded();
        if (before) this.showLayout(before);
      },
      editLabel: (id) => this.editLabel(id),
      openMenu: (element, at) => void this.openElementMenu(element, at),
      toggleBypass: () => this.toggleBypass(),
    });

    dom.importFile.addEventListener("change", () => void this.store.handleImportFileSelected());
    dom.addPanel.addEventListener("click", (event) => {
      const pressed = addChoiceOf(event.target);
      if (pressed) this.add(pressed.choice, pressed.row);
    });
    dom.content.querySelectorAll<HTMLButtonElement>("[data-designer-tab]").forEach((tab) => {
      tab.addEventListener("click", () => this.showTab(tab.dataset.designerTab ?? ""));
    });
    bindLayersList(dom.layers, this.layersHost);
    watchSidebar(dom.sidebar, () => this.layout?.layoutId ?? "");
    this.watchFields(dom);
    document.addEventListener("keydown", (event) => this.onKeyDown(event), true);
    if (typeof ResizeObserver !== "undefined") {
      new ResizeObserver(() => this.fitToWindow()).observe(viewport);
      new ResizeObserver(() => this.fitToWindow()).observe(dom.content);
    }
  }

  /** Names the undo step after the field being changed, and keeps a held slider to one step. */
  private watchFields(dom: DesignerDom): void {
    const sidebar = dom.sidebar;
    for (const type of ["input", "change"]) {
      sidebar.addEventListener(type, (event) => {
        const field = event.target as HTMLElement;
        this.fieldInUse = field.dataset.field || field.id || null;
      }, true);
    }
    sidebar.addEventListener("click", () => { this.fieldInUse = null; }, true);
    let sliding = false;
    sidebar.addEventListener("pointerdown", (event) => {
      sliding = event.target instanceof HTMLInputElement && event.target.type === "range";
      if (sliding) this.history.hold();
    });
    for (const type of ["pointerup", "pointercancel"]) {
      document.addEventListener(type, () => {
        if (sliding) this.history.release();
        sliding = false;
      });
    }
    // After the field's own handler: a number out of its range shows the value it was brought to.
    sidebar.addEventListener("change", (event) => {
      const field = event.target;
      if (!(field instanceof HTMLInputElement) || field.type !== "number" || field.value.trim() === "") return;
      const low = field.min === "" ? -Infinity : Number(field.min), high = field.max === "" ? Infinity : Number(field.max);
      const value = Math.max(low, Math.min(high, Number(field.value)));
      if (value !== Number(field.value)) showValue(field, String(value));
    });
    // What is being typed counts as a change, before it is taken in.
    dom.content.addEventListener("input", () => this.updateToolbar());
  }

  // === Opening and closing ===

  /** Opens on `existingLayout`, or on a new layout with the effect's main controls. */
  open(effectType: string, existingLayout?: EffectLayout, options: OpenDesignerOptions = {}): void {
    this.initialize();
    const dom = this.dom;
    if (!dom) return;
    // Images are loaded on demand; the surface is drawn again when they arrive.
    ensureLayoutImagesLoaded();

    const typeInfo = EffectTypeRegistry.get(effectType);
    this.effectType = effectType;
    this.blendId = options.blendId ?? "";
    this.shownOn = options.shownOn ?? null;
    this.nodeId = options.nodeId ?? null;
    this.paramDefs = options.blendParamDefs?.length ? options.blendParamDefs : typeInfo?.parameters ?? [];
    this.resources = resourceCandidates(typeInfo);
    this.effectName = (typeInfo?.displayName || effectType) + (options.blendName ? ` — ${options.blendName}` : "");

    const layout: EffectLayout = existingLayout ? structuredClone(existingLayout) : this.newLayout();
    const entry = this.libraryEntry(layout)?.entry;
    this.isFactoryLayout = false;
    this.isNewLayout = !entry || entry.isFactory === true;
    if (entry?.isFactory) {
      // Factory layouts never change: this one is saved as a layout of the user's own.
      layout.layoutId = generateLayoutId();
      layout.name = tr("common.copy", { forkedFrom: layout.name || this.effectName });
      showNotification(tr("layouts.editingACopy"), tr("layouts.factoryLayoutsStayAsThey"));
    }
    // Set before the first save, as an image added meanwhile goes into the layout's own folder.
    layout.layoutId ??= generateLayoutId();
    layout.name ||= this.effectName;
    layout.overlays ??= [];
    normalizeBackgroundLayers(layout);
    if (this.blendId) layout.blendId = this.blendId;

    this.layout = layout;
    this.savedAs = JSON.stringify(layout);
    this.history.reset(layout);
    this.selected = null;
    this.previewing = false;
    this.gridOn = true;
    this.confirmingClose = false;
    this.showMessage(null);
    this.toolbar.showEffect(this.effectName);
    this.returnFocusTo = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dom.modal.style.display = "flex";
    dom.content.classList.remove("is-previewing");
    this.showTab("properties");
    this.fitToWindow();
    this.render();
    this.renderSidebar();
    this.view.fit(1);
    dom.content.focus({ preventScroll: true });
  }

  private newLayout(): EffectLayout {
    const names = getAvailableLayoutEntries(this.effectType, this.blendId || undefined).map((entry) => entry.layout.name ?? "");
    return { ...createDefaultLayout(this.effectType, this.paramDefs), name: uniqueLayoutName(this.effectName, names) };
  }

  close(didSave = false): void {
    closeLayoutSizePreview();
    closePopupMenu();
    this.finishTextEdit = null;
    this.store.cancelPendingSave();
    const wasPreviewing = this.previewing;
    this.previewing = false;
    this.layout = null;
    this.selected = null;
    this.shownOn = null;
    this.nodeId = null;
    this.effectType = "";
    this.blendId = "";
    this.history.reset(null);
    if (this.dom) this.dom.modal.style.display = "none";
    if (this.returnFocusTo?.isConnected) this.returnFocusTo.focus({ preventScroll: true });
    this.returnFocusTo = null;
    if (wasPreviewing) showPlayedValues();
    this.onCloseCallback?.(didSave);
  }

  onClose(callback: (didSave: boolean) => void): void {
    this.onCloseCallback = callback;
  }

  private get isOpen(): boolean {
    return this.layout !== null;
  }

  /** Whether closing now would lose something, what is still being typed included. */
  private isDirty(): boolean {
    return this.layout !== null && (JSON.stringify(this.layout) !== this.savedAs || this.pendingField() !== null);
  }

  /** Closes, asking first about changes that have not been saved. */
  private async requestClose(): Promise<void> {
    if (this.confirmingClose || !this.layout) return;
    if (!this.isDirty()) {
      this.close();
      return;
    }
    this.confirmingClose = true;
    try {
      this.commitPendingEdit();
      const answer = await askToSave(tr("presets.saveTheChangesTo", { name: this.layout.name || this.effectName }));
      if (!this.isOpen) return;
      if (answer === "save") await this.store.save({ thenClose: true });
      if (answer === "discard") this.close();
    } finally {
      this.confirmingClose = false;
    }
  }

  /** The engine's answer to a save; false when no save of that layout is waiting here. */
  handleSaveResult(result: { layoutId?: string; ok: boolean; message?: string }): boolean {
    return this.store.handleSaveResult(result);
  }

  /** Draws the surface again when layout images finish loading, if the designer is open. */
  notifyImagesLoaded(): void {
    if (this.isOpen && !this.surface.isDragging) this.canvas.render();
  }

  // === The design ===

  private names(): ElementNames {
    return { paramDefs: this.paramDefs, resources: this.resources };
  }

  /** Records what an edit changed as an undo step, joined to the last one of the same `key`, and shows it. */
  private changed(key: string | null): void {
    if (!this.layout) return;
    this.history.record(this.layout, key);
    this.render();
  }

  private render(): void {
    if (!this.layout) return;
    this.view.setSize(this.layout.dimensions);
    this.canvas.render();
    this.renderAddPanel();
    renderLayersList(this.dom?.layers ?? null, this.layersHost);
    this.updateToolbar();
    this.updateStatus();
  }

  /** Takes `layout` as the design: after undo, redo, or a drag given up. */
  private showLayout(layout: EffectLayout): void {
    this.layout = layout;
    if (!elementExists(layout, this.selected)) this.selected = null;
    this.render();
    this.renderSidebar();
  }

  private step(direction: "undo" | "redo"): void {
    if (this.previewing) return;
    this.commitPendingEdit();
    const layout = this.history[direction]();
    if (layout) this.showLayout(layout);
  }

  private rename(name: string): void {
    if (!this.layout) return;
    this.layout.name = name.trim() || this.effectName;
    this.changed("name");
  }

  /** The field of the designer being typed in, when what it shows has not been taken in. */
  private pendingField(): HTMLInputElement | null {
    const field = document.activeElement;
    return field instanceof HTMLInputElement && isTypingTarget(field) && this.dom?.content.contains(field)
      && !field.closest(".layout-image-picker") && field.value !== field.defaultValue ? field : null;
  }

  private commitPendingEdit(): void {
    this.finishTextEdit?.();
    const field = this.pendingField();
    if (!field) return;
    field.dispatchEvent(new Event("change", { bubbles: true }));
    field.defaultValue = field.value;
  }

  /** Puts the auto-generated design in the layout's place, keeping what makes it this layout. */
  private reset(): void {
    if (!this.layout) return;
    this.leavePreview();
    this.commitPendingEdit();
    const { layoutId, name, blendId, author, createdAt } = this.layout;
    this.layout = { ...createDefaultLayout(this.effectType, this.paramDefs), layoutId, name, author };
    if (blendId) this.layout.blendId = blendId;
    if (createdAt) this.layout.createdAt = createdAt;
    this.selected = null;
    this.changed(null);
    this.renderSidebar();
    showNotification(tr("layouts.layoutResetToDefault"));
  }

  /**
   * Goes on as a new copy of this layout: the next save makes a new layout, and the original
   * keeps what it last saved. The steps go, so that undo cannot return to the original.
   */
  private duplicateLayout(): void {
    if (!this.layout || this.store.isSaving) return;
    this.leavePreview();
    this.commitPendingEdit();
    this.layout = copyOfLayout(this.layout, this.effectType, this.blendId || undefined);
    this.isNewLayout = true;
    this.history.reset(this.layout);
    this.render();
    this.renderSidebar();
    showNotification(tr("layouts.nowEditingSaveToKeep", { name: this.layout.name }));
  }

  /** The layout's place in the library, under the blend's key or the effect's. */
  private libraryEntry(layout: EffectLayout): { key: string; entries: LayoutLibraryEntry[]; entry: LayoutLibraryEntry } | null {
    const keys = new Set([
      layoutLookupKey(this.effectType, this.blendId || layout.blendId || undefined),
      this.effectType,
      layoutLookupKey(layout.effectType, layout.blendId || undefined),
      layout.effectType,
    ]);
    for (const key of keys) {
      const entries = uiState.layoutLibrary?.byEffectType[key] ?? [];
      const entry = layout.layoutId ? entries.find((candidate) => candidate.layoutId === layout.layoutId) : undefined;
      if (entry) return { key, entries, entry };
    }
    return null;
  }

  private canDelete(): boolean {
    return this.layout !== null && !this.isNewLayout && !this.isFactoryLayout && !this.store.isSaving;
  }

  private async confirmDelete(): Promise<void> {
    const current = this.layout && this.libraryEntry(this.layout);
    if (!current || current.entry.isFactory || !this.canDelete()) return;
    const name = current.entry.layout.name || current.entry.layout.effectType;
    const count = getLayoutPreferenceRules().filter((rule) => rule.layoutId === current.entry.layoutId).length;
    const question = count ? tr("layouts.savedChoicesGoWithIt", { name, count }) : tr("common.deleteLayoutThisCannotBe", { name });
    if (await showConfirm(question, tr("common.deleteLayout"), { ok: tr("common.delete"), danger: true })) {
      this.store.deleteCurrentLayout(current.key, current.entries, current.entry);
    }
  }

  // === The selected element ===

  private select(element: SelectedElement): void {
    if (this.previewing) return;
    if (element && this.dom?.content.classList.contains("is-small")) this.showTab("properties");
    if (sameElement(element, this.selected)) return;
    this.selected = element;
    this.canvas.markSelection();
    renderLayersList(this.dom?.layers ?? null, this.layersHost);
    this.renderSidebar();
    this.updateStatus();
  }

  private drawnSize(): { width: number; height: number } {
    const box = this.canvas.boxOf(this.selected);
    return { width: box?.width ?? 0, height: box?.height ?? 0 };
  }

  private removeSelected(): void {
    if (!this.layout || this.previewing || !removeElement(this.layout, this.selected)) return;
    this.selected = null;
    this.changed(null);
    this.renderSidebar();
  }

  private nudge(dx: number, dy: number, coarse: boolean): void {
    const from = this.layout && elementPosition(this.layout, this.selected);
    if (!this.layout || !from) return;
    const by = coarse ? layoutGridSize(this.layout) : 1;
    setElementPosition(this.layout, this.selected, keepPointInside({ x: from.x + dx * by, y: from.y + dy * by }, this.drawnSize(), this.layout.dimensions, from));
    this.changed(`${elementKey(this.selected)}/nudge`);
    this.showPlace();
  }

  /** Has the open properties show where the element is, and how large, without drawing them again. */
  private showPlace(): void {
    const { layout, selected } = this;
    if (!layout || !selected) return;
    const show = (id: string, value: number | undefined) => {
      const field = input(id);
      if (field && value !== undefined) showValue(field, String(Math.round(value)));
    };
    const at = elementPosition(layout, selected);
    show(`${POSITION_FIELDS[selected.type]}-x`, at?.x);
    show(`${POSITION_FIELDS[selected.type]}-y`, at?.y);
    const overlay = findOverlay(layout, selected);
    show("prop-overlay-width", overlay?.size.width);
    show("prop-overlay-height", overlay?.size.height);
    show("prop-control-width", findControl(layout, selected)?.size?.width);
    if (selected.type === "defaultControls") {
      show("prop-dc-area-w", layout.defaultControlsArea?.width);
      show("prop-dc-area-h", layout.defaultControlsArea?.height);
    }
  }

  private restack(forward: boolean): void {
    if (!this.layout || this.previewing) return;
    this.selected = restackElement(this.layout, this.selected, forward);
    this.changed(null);
    this.renderSidebar();
  }

  private copySelected(): boolean {
    if (!this.layout || this.previewing) return false;
    this.commitPendingEdit();
    const copied = copyElement(this.layout, this.selected);
    if (copied) this.clipboard = { copied, offset: pasteOffset(this.layout) };
    return copied !== null;
  }

  private cutSelected(): void {
    if (!this.copySelected() || !this.clipboard) return;
    this.clipboard.offset = 0; // It goes back to where it was.
    this.removeSelected();
  }

  private paste(): void {
    if (!this.layout || !this.clipboard || this.previewing) return;
    this.commitPendingEdit();
    if (!this.putOnLayout(this.clipboard.copied, this.clipboard.offset)) {
      showNotification(tr("layouts.thatControlIsAlreadyOn"));
      return;
    }
    // The next one lands beside this one.
    const copied = copyElement(this.layout, this.selected);
    if (copied) this.clipboard = { copied, offset: pasteOffset(this.layout) };
  }

  private duplicateSelected(): void {
    if (!this.layout || this.previewing || this.selected?.type === "control") return;
    this.commitPendingEdit();
    const copied = copyElement(this.layout, this.selected);
    if (copied) this.putOnLayout(copied, pasteOffset(this.layout));
  }

  private putOnLayout(copied: CopiedElement, offset: number): boolean {
    const element = this.layout && pasteElement(this.layout, copied, offset);
    if (!this.layout || !element) return false;
    // Hidden while the standard controls are in use, but kept.
    this.selected = elementExists(this.layout, element) ? element : null;
    this.canvas.render();
    const at = elementPosition(this.layout, element);
    if (at) setElementPosition(this.layout, element, keepPointInside(at, this.drawnSize(), this.layout.dimensions, { x: 0, y: 0 }));
    this.changed(null);
    this.renderSidebar();
    return true;
  }

  private editLabel(id: string): void {
    this.finishTextEdit?.();
    this.finishTextEdit = this.surface.editText(id, (text) => {
      this.finishTextEdit = null;
      const label = this.layout?.textLabels.find((candidate) => candidate.id === id);
      if (!label) return;
      if (text !== null) label.text = text;
      this.changed(null);
      this.renderSidebar();
    });
  }

  private async openElementMenu(element: SelectedElement, point: Point): Promise<void> {
    if (!this.layout) return;
    const items = elementMenuItems(this.layout, element, this.clipboard !== null);
    const chosen = await openPopupMenu({ items, point, label: tr("common.layout") }) as ElementAction | null;
    if (!this.isOpen) return;
    switch (chosen) {
      case "cut": this.cutSelected(); break;
      case "copy": this.copySelected(); break;
      case "paste": this.paste(); break;
      case "duplicate": this.duplicateSelected(); break;
      case "forward": this.restack(true); break;
      case "backward": this.restack(false); break;
      case "delete": this.removeSelected(); break;
      case "add": this.openAddFlyout(this.toolbar.addButton, point); break;
      case null: break;
    }
  }

  // === Adding ===

  private renderAddPanel(): void {
    const panel = this.dom?.addPanel;
    if (!panel || !this.layout) return;
    const html = addListHtml(this.layout, this.names());
    if (this.addPanelHtml === html && panel.childElementCount) return;
    this.addPanelHtml = html;
    panel.innerHTML = html;
  }
  private addPanelHtml = "";

  private openAddFlyout(anchor: HTMLElement, point?: Point): void {
    if (!this.layout || this.previewing) return;
    const html = addListHtml(this.layout, this.names());
    void openPopupPanel({
      anchor,
      point,
      label: tr("layouts.addToTheLayout"),
      className: "layout-add-popup",
      build: (panel) => {
        panel.innerHTML = html;
        panel.addEventListener("click", (event) => {
          const pressed = addChoiceOf(event.target);
          if (!pressed) return;
          closePopupMenu();
          this.add(pressed.choice, anchor, point);
        });
      },
    });
  }

  private add(choice: AddChoice, anchor: HTMLElement, point?: Point): void {
    if (!this.layout || this.previewing) return;
    this.commitPendingEdit();
    if (choice.type === "backgroundImage") {
      this.pickBackgroundImage(anchor, point);
      return;
    }
    const places = { taken: this.canvas.otherBoxes(null), viewCentre: this.view.visibleCentre() };
    this.showAdded(addToLayout(this.layout, choice, this.names(), places));
  }

  private showAdded(element: SelectedElement): void {
    this.selected = element;
    this.changed(null);
    this.renderSidebar();
    if (element && this.dom?.content.classList.contains("is-small")) this.showTab("properties");
  }

  private pickBackgroundImage(anchor: HTMLElement, point?: Point): void {
    void openPopupPanel({
      anchor,
      point,
      label: tr("layouts.backgroundImage"),
      className: "layout-image-popup",
      build: (panel) => {
        panel.innerHTML = `<select id="${ADD_BACKGROUND_SELECT_ID}" aria-label="${trHtml("layouts.backgroundImage")}">${imageOptionsHtml("background")}</select>`;
        const select = panel.querySelector("select")!;
        select.addEventListener("change", () => {
          const imageId = select.value;
          closePopupMenu();
          this.handleImageSelected("background", imageId);
        });
        enhanceImageSelects(panel);
        const picker = panel.querySelector("details");
        if (picker) picker.open = true;
      },
    });
  }

  /** An image the engine added for the designer, or one chosen from the Add list. */
  handleImageSelected(purpose: string, imageId: string, layerIndex?: number, paramKey?: string): void {
    if (!this.layout || !imageId) return;
    if (purpose === "background") {
      const existing = layerIndex === undefined ? undefined : this.layout.backgrounds.find((bg) => bg.layerIndex === layerIndex);
      if (existing) Object.assign(existing, { type: "image", value: imageId });
      const element = existing ? { type: "background" as const, layerIndex: existing.layerIndex }
        : addBackground(this.layout, { type: "image", value: imageId, size: "contain" });
      if (element) this.showAdded(element);
      return;
    }
    const control = purpose === "knob" && paramKey ? findControl(this.layout, { type: "control", paramKey }) : undefined;
    if (control) (control.style ??= {}).knobImageId = imageId;
    this.changed(null);
    this.renderSidebar();
  }

  // === Preview ===

  private liveEffect(): LiveEffect | null {
    return findLiveEffect(this.effectType, this.blendId, this.nodeId);
  }

  private enterPreview(): void {
    if (this.previewing || !this.layout) return;
    this.surface.cancel();
    this.commitPendingEdit();
    this.setPreviewing(true);
  }

  private leavePreview(): void {
    if (!this.previewing) return;
    this.setPreviewing(false);
    showPlayedValues();
  }

  /** The chain has changed: the preview's selectors follow a model or IR chosen in it. */
  chainChanged(): void {
    if (!this.previewing || liveResourcesKey(this.liveEffect()) === this.previewedResources) return;
    this.previewedResources = liveResourcesKey(this.liveEffect());
    this.canvas.render();
  }

  private setPreviewing(previewing: boolean): void {
    this.previewing = previewing;
    this.previewedResources = previewing ? liveResourcesKey(this.liveEffect()) : "";
    this.dom?.content.classList.toggle("is-previewing", previewing);
    // The panels it hides give the surface their room.
    this.view.resized();
    this.render();
    this.dom?.content.focus({ preventScroll: true });
  }

  private toggleBypass(): void {
    const live = this.liveEffect();
    if (!live) return;
    toggleLiveBypass(live);
    this.canvas.render();
    // The chain takes the focus for the node it drew again.
    queueMicrotask(() => this.dom?.content.focus({ preventScroll: true }));
  }

  // === What is around the surface ===

  private renderSidebar(): void {
    const sidebar = this.dom?.sidebar;
    if (!sidebar || !this.layout) return;
    const focused = sidebar.contains(document.activeElement) ? document.activeElement?.id : "";
    const { scrollTop } = sidebar;
    switch (this.selected?.type) {
      case "control": this.elementProperties.renderControlProperties(this.selected.paramKey); break;
      case "label": this.elementProperties.renderLabelProperties(this.selected.id); break;
      case "overlay": this.elementProperties.renderOverlayProperties(this.selected.id); break;
      case "background": this.canvasProperties.renderBackgroundProperties(this.selected.layerIndex); break;
      case "defaultControls": renderDefaultControlsProperties(this.propertiesHost); break;
      default: this.canvasProperties.renderCanvasProperties();
    }
    const drawnFor = elementKey(this.selected);
    // The same element drawn again keeps its place; another starts at the top.
    sidebar.scrollTop = sidebar.dataset.drawnFor === drawnFor ? scrollTop : 0;
    sidebar.dataset.drawnFor = drawnFor;
    if (focused) document.getElementById(focused)?.focus({ preventScroll: true });
  }

  private updateToolbar(): void {
    if (!this.layout) return;
    this.toolbar.show({
      name: this.layout.name ?? "",
      unsaved: this.isDirty(),
      undoCount: this.previewing ? 0 : this.history.undoCount,
      redoCount: this.previewing ? 0 : this.history.redoCount,
      gridOn: this.gridOn,
      previewing: this.previewing,
      saving: this.store.isSaving,
      canDelete: this.canDelete(),
    });
  }

  private updateStatus(): void {
    if (!this.dom || !this.layout) return;
    this.dom.status.textContent = statusText({
      layout: this.layout,
      selected: this.selected,
      names: this.names(),
      size: this.drawnSize(),
      previewing: this.previewing,
      isLive: this.previewing && this.liveEffect() !== null,
      short: this.dom.content.classList.contains("is-small"),
    });
  }

  private showMessage(message: string | null): void {
    if (!this.dom) return;
    this.dom.message.textContent = message ?? "";
    this.dom.message.hidden = !message;
  }

  private setGrid(on: boolean): void {
    this.gridOn = on;
    this.canvas.drawGrid(on && !this.previewing, this.view.zoom);
    this.updateToolbar();
  }

  private showTab(name: string): void {
    const content = this.dom?.content;
    if (!content) return;
    content.dataset.tab = name;
    content.querySelectorAll<HTMLElement>("[data-designer-tab]").forEach((tab) => {
      tab.setAttribute("aria-selected", String(tab.dataset.designerTab === name));
    });
  }

  private fitToWindow(): void {
    if (!this.dom || !this.isOpen) return;
    const { content } = this.dom;
    const width = content.clientWidth;
    if (width > 0) {
      content.classList.toggle("is-narrow", width < NARROW_BELOW);
      content.classList.toggle("is-small", width < SMALL_BELOW);
    }
    this.view.resized();
    this.updateStatus();
  }

  // === Keys ===

  /** One step back: a drag, preview, the selection, then the designer itself. */
  private goBack(): void {
    if (this.surface.isDragging) this.surface.cancel();
    else if (this.previewing) this.leavePreview();
    else if (this.selected) this.select(null);
    else void this.requestClose();
  }

  private onKeyDown(event: KeyboardEvent): void {
    if (!this.isOpen || event.defaultPrevented || isDialogOpen()) return;
    // What is open above the designer has the keys, Escape among them.
    if (isPopupMenuOpen() || isLayoutSizePreviewOpen() || topOpenModal() !== this.dom?.modal) return;
    const target = event.target instanceof HTMLElement ? event.target : null;
    if (event.key === "Escape" && target && isTypingTarget(target)) {
      if (target.closest(".layout-text-edit, .layout-image-picker")) return;
      if (target instanceof HTMLInputElement) target.value = target.defaultValue;
      target.blur();
      this.updateToolbar();
    } else if (event.key === "Escape" && target?.closest(".layout-image-picker[open]")) {
      return;
    } else if (this.previewing && this.isForControls(event)) {
      return;
    } else if (!runShortcut(event, this.actions)) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  /** In preview the arrows turn the control in use, and there is nothing to remove or copy. */
  private isForControls(event: KeyboardEvent): boolean {
    if (event.ctrlKey || event.metaKey) return event.key.toLowerCase() !== "s";
    return event.key.startsWith("Arrow") || ["Delete", "Backspace", "]", "["].includes(event.key);
  }
}

export const layoutDesigner = new LayoutDesignerModal();
