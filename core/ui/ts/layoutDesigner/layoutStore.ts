/**
 * Getting a layout in and out of the app: saving it, deleting it, exporting it
 * as a file, and importing one back.
 *
 * A layout is addressed by the effect type it belongs to, plus the blend id
 * when it is a blend's own layout — so every path through here has to carry
 * both, and the host is asked for them rather than being assumed.
 */

import { postMessage } from "../bridge.js";
import type { EffectLayout, LayoutLibraryEntry } from "../layoutTypes.js";
import { generateLayoutId, layoutImageIds, layoutLookupKey } from "../layoutTypes.js";
import { stampLayoutRequirements } from "../layoutRequirements.js";
import { showNotification } from "../notifications.js";
import { uiState } from "../state.js";
import { arrayBufferToBase64 } from "../utils.js";
import { removeLayoutPreferencesForLayout } from "../layoutPreferences.js";
import { LAYOUT_LIBRARY_CHANGED_EVENT } from "./events.js";
import { getLayoutImageUrl } from "./images.js";
import { prepareLayoutImport } from "./layoutImport.js";
import { layoutThumbnail } from "./thumbnail.js";
import { tr } from "../i18n.js";

/**
 * What the store needs from the designer around it: which layout is open, what
 * it belongs to, and where to show how a save went.
 */
export interface LayoutStoreHost {
  getLayout(): EffectLayout | null;
  /** The effect type this layout is for. */
  getEffectType(): string;
  /** Set when the layout belongs to a blend rather than a plain effect type. */
  getBlendId(): string;
  /** Parameter and resource keys the open effect has, so an import can say what does not match. */
  getKnownControlKeys(): ReadonlySet<string>;
  /** Take in what is still being typed, and give a layout without a name the effect's. */
  commitPendingEdit(): void;
  /** Show that a save is under way. */
  setSaving(saving: boolean): void;
  /** Show why the last save failed, until the next one; null takes it away. */
  showSaveProblem(message: string | null): void;
  /** The engine has the layout. `savedAs` is the design as it was when it was sent. */
  notifySaved(layout: EffectLayout, savedAs: string): void;
  /** An imported design takes the place of the open one, as one undo step. */
  importLayout(layout: EffectLayout): void;
  /** The file input behind Import — read it, then clear it for the next pick. */
  takeImportFile(): File | null;
  /** Whether the design has changes that no save has taken in. */
  isDirty(): boolean;
  closeModal(didSave?: boolean): void;
}

/** How long a save waits for the engine to answer before Save is offered again. */
const SAVE_ANSWER_TIMEOUT_MS = 15000;

interface PendingSave {
  layoutId: string;
  /** What was sent. */
  layout: EffectLayout;
  /** The open design at that moment, to tell what has changed since. */
  savedAs: string;
  /** The save was asked for by closing. */
  thenClose: boolean;
  timer: ReturnType<typeof setTimeout>;
}

export class LayoutStore {
  /** The save sent to the engine and not yet answered. */
  private pendingSave: PendingSave | null = null;
  /** Set from the click until the save is sent, so a double click cannot send two. */
  private preparingSave = false;
  /** Closing was asked for while the save was still being prepared. */
  private closeWhenSaved = false;

  constructor(private readonly host: LayoutStoreHost) {}

  private persistLayoutLocally(layout: EffectLayout): void {
    if (!uiState.layoutLibrary) {
      uiState.layoutLibrary = { byEffectType: {}, defaults: {}, images: [] };
    }

    const blendId = this.host.getBlendId() || layout.blendId || "";
    const lookupKey = layoutLookupKey(this.host.getEffectType() || layout.effectType, blendId || undefined);
    if (!uiState.layoutLibrary.byEffectType[lookupKey]) {
      uiState.layoutLibrary.byEffectType[lookupKey] = [];
    }

    const list = uiState.layoutLibrary.byEffectType[lookupKey];
    const layoutId = layout.layoutId || generateLayoutId();
    layout.layoutId = layoutId;

    const clonedLayout = JSON.parse(JSON.stringify(layout)) as EffectLayout;
    const existingIndex = list.findIndex((entry) => entry.layoutId === layoutId);
    const newEntry: LayoutLibraryEntry = {
      layout: clonedLayout,
      isDefault: true,
      layoutId,
      filePath: existingIndex >= 0 ? list[existingIndex].filePath : undefined,
    };

    if (existingIndex >= 0) {
      list[existingIndex] = newEntry;
    } else {
      list.push(newEntry);
    }

    uiState.layoutLibrary.defaults[lookupKey] = layoutId;
    uiState.layoutLibrary.byEffectType[lookupKey] = list.map((entry) => ({
      ...entry,
      isDefault: entry.layoutId === layoutId,
    }));
    window.dispatchEvent(new CustomEvent(LAYOUT_LIBRARY_CHANGED_EVENT));
  }

  deleteCurrentLayout(key: string, entries: LayoutLibraryEntry[], entry: LayoutLibraryEntry): void {
    const library = uiState.layoutLibrary;
    if (!library) {
      return;
    }
    const layoutName = entry.layout.name || entry.layout.effectType;

    postMessage({
      type: "deleteLayout",
      effectType: entry.layout.effectType,
      blendId: entry.layout.blendId ?? "",
      layoutId: entry.layoutId,
    });

    library.byEffectType[key] = entries.filter((candidate) => candidate.layoutId !== entry.layoutId);
    if (library.defaults[key] === entry.layoutId) {
      const nextDefault =
        library.byEffectType[key]?.find((candidate) => !candidate.isFactory)?.layoutId ??
        library.byEffectType[key]?.[0]?.layoutId;
      if (nextDefault) {
        library.defaults[key] = nextDefault;
        library.byEffectType[key] = library.byEffectType[key].map((candidate) => ({
          ...candidate,
          isDefault: candidate.layoutId === nextDefault,
        }));
      } else {
        delete library.defaults[key];
      }
    }

    if ((library.byEffectType[key] ?? []).length === 0) {
      delete library.byEffectType[key];
    }

    removeLayoutPreferencesForLayout(entry.layoutId);
    window.dispatchEvent(new CustomEvent(LAYOUT_LIBRARY_CHANGED_EVENT));
    showNotification(tr("layouts.layoutDeleted", { layoutName }));
    this.host.closeModal();
  }

  /** Whether a save has been asked for and not yet answered. */
  get isSaving(): boolean {
    return this.preparingSave || this.pendingSave !== null;
  }

  /**
   * Sends the layout to the engine, which answers through handleSaveResult. The designer goes on
   * meanwhile, and closes afterwards only with `thenClose`, when the save worked.
   */
  async save({ thenClose = false }: { thenClose?: boolean } = {}): Promise<void> {
    this.closeWhenSaved ||= thenClose;
    if (!this.host.getLayout() || this.preparingSave) return;
    if (this.pendingSave) {
      this.pendingSave.thenClose ||= thenClose;
      return;
    }
    this.preparingSave = true;
    this.host.setSaving(true);
    this.host.showSaveProblem(null);
    try {
      await this.sendSave();
    } finally {
      this.preparingSave = false;
      this.closeWhenSaved = false;
      if (!this.pendingSave) this.host.setSaving(false);
    }
  }

  private async sendSave(): Promise<void> {
    this.host.commitPendingEdit();
    const layout = this.host.getLayout();
    if (!layout) return;
    // The engine mints an id for a layout without one, and the library cache here would
    // then hold the layout under a different one until the next reload.
    layout.layoutId ??= generateLayoutId();
    const layoutId = layout.layoutId;

    // A copy is stamped and sent: the design may go on changing before the engine answers.
    const savedAs = JSON.stringify(layout);
    const sent = JSON.parse(savedAs) as EffectLayout;
    sent.modifiedAt = new Date().toISOString();
    if (this.host.getBlendId()) sent.blendId = this.host.getBlendId();
    // Version 1 unless the layout uses something an older app cannot draw.
    stampLayoutRequirements(sent);
    try {
      const thumbnail = await layoutThumbnail(sent);
      if (thumbnail) sent.thumbnailDataUrl = thumbnail;
    } catch { /* A picture that cannot be drawn must not block the save. */ }

    // The designer may have closed while the thumbnail was drawn.
    if (this.host.getLayout()?.layoutId !== layoutId) return;

    this.pendingSave = {
      layoutId,
      layout: sent,
      savedAs,
      thenClose: this.closeWhenSaved,
      timer: setTimeout(() => this.handleSaveTimeout(layoutId), SAVE_ANSWER_TIMEOUT_MS),
    };

    // The engine copies every image the layout draws on into the layout's own folder.
    postMessage({
      type: "saveEffectLayout",
      effectType: this.host.getEffectType(),
      blendId: this.host.getBlendId() || undefined,
      layoutId,
      layout: sent,
    });
  }

  /**
   * The engine's answer to a save. Returns false when it is not for the save this
   * designer is waiting on, so the caller can report it some other way.
   */
  handleSaveResult(result: { layoutId?: string; ok: boolean; message?: string }): boolean {
    const pending = this.pendingSave;
    if (!pending || result.layoutId !== pending.layoutId) return false;

    clearTimeout(pending.timer);
    this.pendingSave = null;
    this.host.setSaving(false);

    if (!result.ok) {
      this.host.showSaveProblem(tr("layouts.layoutNotSaved", { message: result.message || tr("layouts.engineCouldNotWriteIt") }));
      return true;
    }

    this.persistLayoutLocally(pending.layout);
    this.host.notifySaved(pending.layout, pending.savedAs);
    showNotification(tr("common.layoutSaved"));
    // Not over changes made since it was sent.
    if (pending.thenClose && !this.host.isDirty()) this.host.closeModal(true);
    return true;
  }

  /** Forget a save still in flight: the designer is closing, so nothing waits on the answer. */
  cancelPendingSave(): void {
    if (this.pendingSave) {
      clearTimeout(this.pendingSave.timer);
      this.pendingSave = null;
    }
    this.host.setSaving(false);
  }

  private handleSaveTimeout(layoutId: string): void {
    if (this.pendingSave?.layoutId !== layoutId) return;
    this.pendingSave = null;
    this.host.setSaving(false);
    this.host.showSaveProblem(tr("layouts.theLayoutMayNotHave"));
  }

  async exportLayout(): Promise<void> {
    this.host.commitPendingEdit();
    const layout = this.host.getLayout();
    if (!layout) return;

    const zipLib = window.JSZip;
    if (!zipLib) {
      showNotification(tr("layouts.exportFailedArchiveLibraryNot"));
      return;
    }

    const zip = new zipLib();

    // Every image the layout draws on, the image knobs, toggles, sliders and overlays included.
    const referencedImageIds = layoutImageIds(layout);

    // Add referenced images to zip
    const imagesFolder = zip.folder("images");
    const imageManifest: Array<{ imageId: string; fileName: string; type?: string; license?: string; credit?: string }> = [];

    if (imagesFolder) {
      const images = uiState.layoutLibrary?.images ?? [];
      for (const imageId of referencedImageIds) {
        const img = images.find((i) => i.imageId === imageId);
        const url = getLayoutImageUrl(imageId);
        if (!img || !url) continue;

        // The bytes as the engine serves them (or the data URL of an image imported this session).
        let blob: Blob;
        try {
          const response = await fetch(url);
          if (!response.ok) continue;
          blob = await response.blob();
        } catch {
          continue;
        }

        const subtype = blob.type.replace(/^image\//, "").replace(/\+xml$/, "");
        const ext = subtype === "jpeg" ? "jpg" : subtype || "png";
        const fileName = img.fileName || `${imageId}.${ext}`;

        imagesFolder.file(fileName, await blob.arrayBuffer());
        // The licence and credit go with the picture.
        imageManifest.push({
          imageId: img.imageId,
          fileName,
          type: img.type,
          ...(img.license ? { license: img.license } : {}),
          ...(img.credit ? { credit: img.credit } : {}),
        });
      }
    }

    // The whole design, with the placed controls that wait behind the standard ones.
    const exportData = {
      formatVersion: 1,
      createdAt: new Date().toISOString(),
      layout,
      images: imageManifest,
    };

    zip.file("layout.json", JSON.stringify(exportData, null, 2));

    const blob = await zip.generateAsync({ type: "blob" });
    const buffer = await blob.arrayBuffer();
    const data = arrayBufferToBase64(buffer);

    const safeName = this.host.getEffectType().replace(/[^a-zA-Z0-9_-]/g, "_");
    const blendSuffix = this.host.getBlendId() ? `--${this.host.getBlendId().replace(/[^a-zA-Z0-9_-]/g, "_")}` : "";
    postMessage({
      type: "exportEffectLayout",
      fileName: `${safeName}${blendSuffix}.sgfxlayout.zip`,
      data,
    });
  }

  async handleImportFileSelected(): Promise<void> {
    const file = this.host.takeImportFile();
    if (!file) return;

    const zipLib = window.JSZip;
    if (!zipLib) {
      showNotification(tr("layouts.importFailedArchiveLibraryNot"));
      return;
    }

    const current = this.host.getLayout();
    if (!current?.layoutId) return;
    const expectedLayoutId = current.layoutId;

    try {
      const buffer = await file.arrayBuffer();
      const zip = await zipLib.loadAsync(buffer);

      const layoutEntry = zip.file("layout.json");
      if (!layoutEntry) {
        showNotification(tr("layouts.importFailedArchiveIsMissing"));
        return;
      }

      const archive = JSON.parse(await layoutEntry.async("text")) as unknown;
      const prepared = await prepareLayoutImport(
        archive,
        async (archivePath) => {
          const entry = zip.file(archivePath);
          return entry ? entry.async("arraybuffer") : null;
        },
        {
          layoutId: expectedLayoutId,
          effectType: this.host.getEffectType() || current.effectType,
          blendId: this.host.getBlendId() || undefined,
          name: current.name,
          createdAt: current.createdAt,
        },
        this.host.getKnownControlKeys(),
      );

      if (this.host.getLayout()?.layoutId !== expectedLayoutId) {
        return;
      }

      if ("error" in prepared) {
        showNotification(tr("common.importFailed2", { error: prepared.error }));
        return;
      }

      // The images go into the open layout's own folder, under names chosen here.
      if (!uiState.layoutLibrary) {
        uiState.layoutLibrary = { byEffectType: {}, defaults: {}, images: [] };
      }
      for (const image of prepared.images) {
        uiState.layoutLibrary.images.push({
          imageId: image.imageId,
          fileName: image.fileName,
          dataUrl: image.dataUrl,
          type: image.type,
          license: image.license,
          credit: image.credit,
        });
        postMessage({
          type: "saveLayoutImage",
          imageId: image.imageId,
          fileName: image.fileName,
          data: image.base64,
          layoutId: current.layoutId,
          // The engine files the image under the category the archive gives it, with its credit.
          category: image.type,
          license: image.license,
          credit: image.credit,
        });
      }

      this.host.importLayout(prepared.layout);

      const notes: string[] = [];
      if (prepared.skippedImages.length) {
        notes.push(tr("layouts.imagesCouldNotBeUsed", { count: prepared.skippedImages.length }));
      }
      if (prepared.unmatchedControls) {
        notes.push(tr("layouts.controlsDontMatchThisEffect", { count: prepared.unmatchedControls }));
      }
      showNotification(notes.length ? tr("layouts.importedWithNotes", { notes: notes.join(", ") }) : tr("common.layoutImported"));
    } catch (err) {
      console.error("[LayoutDesigner] Import failed:", err);
      showNotification(tr("common.importFailed2", { error: err instanceof Error ? err.message : tr("common.unknownErrorLower") }));
    }
  }
}
