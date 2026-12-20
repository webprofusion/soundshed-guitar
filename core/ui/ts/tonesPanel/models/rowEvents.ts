/**
 * What happens in the Models & IRs list: a row's four actions and its ⋯ / right-click menu, the
 * details panel's buttons, a pack's header, a subfolder, the tick boxes and the bulk bar, the
 * keyboard, a double click, a drag towards the chain and files dropped in.
 */

import { openCompositeForEdit } from "../../compositeEditor.js";
import { Features, isFeatureEnabled } from "../../featureFlags.js";
import { switchMainPanel } from "../../navigation.js";
import { openPopupMenu } from "../../popupMenu.js";
import { postMessage } from "../../bridge.js";
import { canLookUpFolderFile, folderFileTone3000Metadata, lookUpFolderFileOnTone3000 } from "../../resourceBrowser/folderTone3000.js";
import { renderFileDetailsPanel, renderLibraryItemDetailsPanel, type DetailsTab } from "../../resourceBrowser/libraryDetails.js";
import { isRowAvailable, kindLabel, resourceRowMenu, type ResourceRow, type ResourceRowMenuAction } from "../../resourceBrowser/resourceRow.js";
import { importDroppedLibraryFiles, inferDroppedLocalResourceType } from "../../settings/libraryActions.js";
import { getResourceUsedBy } from "../../settings/resourceUsage.js";
import { openBlendEditorWithDefinition } from "../../signalPathBlend.js";
import {
  dispatchResourceItemDragStart, dispatchResourceItemQuickLoad, type ResourceItemDragPayload, type ResourceStepSource,
} from "../../signalPath/resourceItemDragEvents.js";
import { showConfirm } from "../../dialogs.js";
import { setPresetDirty, uiState } from "../../state.js";
import { canLookUpOnTone3000, lookUpOnTone3000 } from "../../tone3000ContentHash.js";
import { tone3000ToneFromResource } from "../../tone3000Shared.js";
import { requestTonesTab } from "../../tonesPanelLink.js";
import type { ResourceUseItem } from "../../types.js";
import {
  addRowsToLibrary, copyPath, deleteRows, editRow, openBlendForResources, removeRowFromIndex, revealPath, rowPayload, toggleRowFavourite,
} from "./actions.js";
import { runBulkAction, type BulkAction } from "./bulk.js";
import type { ListEntry } from "./list.js";
import { kindName, rangeKeys, toggleTag } from "./model.js";
import type { ModelsPageHost } from "./pageState.js";
import { Links } from "../../generated/appConfig.js";
import { tr } from "../../i18n.js";

const NEAR_END_PX = 900;

/** The Tone3000 tone a file is known to be from: a lookup's answer, the index's, or its library entry's. */
function fileToneDetails(row: ResourceRow): Record<string, string> | undefined {
  const found = folderFileTone3000Metadata(row.filePath);
  if (found) return found;
  if (row.file?.externalMetadata?.toneId) return row.file.externalMetadata;
  return row.resource?.metadata?.toneId ? row.resource.metadata : undefined;
}

function usageForRow(row: ResourceRow): { names: string[]; items: ResourceUseItem[]; count: number } | undefined {
  const hasLibId = Boolean(row.libraryId && row.libraryId !== "?");
  const used = hasLibId ? getResourceUsedBy(row.resourceType, row.libraryId) : null;
  if (used && (used.items.length > 0 || used.names.length > 0)) {
    return { names: used.names, items: used.items, count: used.count };
  }
  if (!row.inUse) return undefined;
  const activeId = uiState.activePresetId ?? "";
  const activeName = uiState.activePresetDraft?.name?.trim() || tr("library.activeSignalChain");
  const item: ResourceUseItem = activeId
    ? { kind: "preset", id: activeId, name: activeName }
    : { kind: "globalChain", id: "", name: activeName };
  return { names: [item.name], items: [item], count: 1 };
}

/** The details panel under a row. `allOpen` keeps "All metadata" open across the list's redraws. */
export function detailsForRow(row: ResourceRow, allOpen: boolean, activeTab: DetailsTab = "details"): string {
  const tone3000 = isFeatureEnabled(Features.Tone3000);
  const kind = [kindLabel(row.resourceType), row.category ? kindName(row.category) : ""].filter(Boolean).join(" · ");
  const usedBy = usageForRow(row);
  const activePresetId = uiState.activePresetId ?? undefined;
  if (row.origin === "library" && row.resource) {
    return renderLibraryItemDetailsPanel(row.resource, {
      kind,
      usedBy,
      activeTab,
      activePresetId,
      tone3000Title: tone3000 ? tone3000ToneFromResource(row.resource)?.title : undefined,
      tone3000Lookup: tone3000 && canLookUpOnTone3000(row.resource),
      allOpen,
    });
  }
  if (!row.file) return "";
  return renderFileDetailsPanel(row.file, {
    kind,
    usedBy,
    activeTab,
    activePresetId,
    tags: row.tags,
    tone3000: tone3000 ? fileToneDetails(row) : undefined,
    canIdentify: tone3000 && isRowAvailable(row) && canLookUpFolderFile(row.file),
    canOpenTone: true,
    allOpen,
  });
}

function handleUseAction(action: string, kind: string, id: string): void {
  if (kind === "preset" && id) {
    void (async () => {
      if (uiState.presetDirty && uiState.activePresetId && uiState.activePresetId !== id) {
        const discard = await showConfirm(tr("common.discardUnsavedChanges"), tr("common.unsavedChanges"));
        if (!discard) return;
        setPresetDirty(false);
      }
      postMessage({ type: "loadPreset", presetId: id });
      if (action === "edit") switchMainPanel("visualizer");
    })();
    return;
  }
  if (kind === "composite" && id) {
    openCompositeForEdit(id);
    return;
  }
  if (kind === "blend" && id) {
    const blend = (uiState.blendLibrary ?? []).find((entry) => entry.id === id);
    if (blend) openBlendEditorWithDefinition(JSON.parse(JSON.stringify(blend)));
    return;
  }
  if (kind === "globalChain") {
    switchMainPanel("visualizer");
  }
}

function openTone(row: ResourceRow): void {
  const tone = row.origin === "library" ? tone3000ToneFromResource(row.resource) : null;
  const details = tone ? undefined : fileToneDetails(row);
  if (!tone && !details?.toneId) return;
  void import("../../tone3000TonePage.js").then(({ openTone3000TonePage }) => {
    requestTonesTab("tone3000");
    openTone3000TonePage(tone ?? {
      id: Number(details?.toneId) || 0,
      title: details?.toneTitle || details?.groupName || tr("library.tone2", { toneId: details?.toneId }),
      url: details?.toneUrl || `${Links.tone3000Tones}${encodeURIComponent(details?.toneId ?? "")}`,
    } as Parameters<typeof openTone3000TonePage>[0]);
  });
}

export function bindRowEvents(list: HTMLElement, bulk: HTMLElement, host: ModelsPageHost): void {
  const { state, virtualList } = host;
  const rowByKey = (key: string | undefined | null): ResourceRow | undefined => (key ? state.rows.find((row) => row.key === key) : undefined);
  const rowAt = (element: Element | null): ResourceRow | undefined => rowByKey(element?.closest<HTMLElement>("[data-row-key]")?.dataset.rowKey);

  // ── Listening ──
  const sameAs = (row: ResourceRow, current: ResourceItemDragPayload): boolean =>
    current.kind === "library" ? row.origin === "library" && row.libraryId === current.resourceId
      : current.kind === "folder" ? row.origin === "file" && row.filePath === current.filePath : false;
  const steps: ResourceStepSource = {
    step(current, direction) {
      const candidates = state.rows.filter((row) => row.resourceType === current.resourceType && isRowAvailable(row));
      const next = candidates[candidates.findIndex((row) => sameAs(row, current)) + direction];
      if (!next) return null;
      highlight(next.key, true);
      return rowPayload(next);
    },
    position(current) {
      const candidates = state.rows.filter((row) => row.resourceType === current.resourceType && isRowAvailable(row));
      const index = candidates.findIndex((row) => sameAs(row, current));
      return index < 0 ? null : { index, total: candidates.length };
    },
  };
  const listen = (row: ResourceRow): void => {
    const payload = rowPayload(row);
    if (payload) dispatchResourceItemQuickLoad(payload, steps);
  };
  const toggleDetails = (row: ResourceRow): void => {
    virtualList.forgetMeasurement(row.key);
    if (state.expandedKey) virtualList.forgetMeasurement(state.expandedKey);
    state.expandedKey = state.expandedKey === row.key ? null : row.key;
    state.expandedTab = "details";
    host.redrawRows();
  };

  // ── The keyboard's row ──
  function applyHighlightClass(key: string | null): void {
    list.querySelectorAll<HTMLElement>(".is-kbd-focused").forEach((element) => element.classList.remove("is-kbd-focused"));
    if (!key) return;
    list.querySelector<HTMLElement>(`[data-row-key="${CSS.escape(key)}"] > .resource-browser-item`)?.classList.add("is-kbd-focused");
  }

  function highlight(key: string | null, reveal: boolean): void {
    state.highlightKey = key;
    const index = key ? virtualList.indexOfKey(key) : -1;
    if (reveal && index >= 0) {
      virtualList.scrollToIndex(index);
      return;
    }
    // Toggle the highlight class in place rather than redrawing innerHTML: replacing the row DOM
    // between the two clicks of a double click detaches the target so Chromium never fires dblclick.
    applyHighlightClass(key);
  }

  // ── Selection ──
  const setChecked = (row: ResourceRow, checked: boolean, range: boolean): void => {
    const selectable = new Set(state.rows.filter((listed) => listed.origin === "library" || isRowAvailable(listed)).map((listed) => listed.key));
    const keys = range
      ? rangeKeys(state.rows.map((listed) => listed.key), state.anchorKey, row.key).filter((key) => selectable.has(key))
      : selectable.has(row.key) ? [row.key] : [];
    for (const key of keys) {
      if (checked) state.selected.add(key);
      else state.selected.delete(key);
    }
    state.anchorKey = row.key;
    host.redrawRows();
  };

  // ── The ⋯ menu, which is also the right-click menu ──
  const runMenu = async (row: ResourceRow, action: ResourceRowMenuAction): Promise<void> => {
    if (action === "edit") editRow(row, () => host.draw());
    else if (action === "add") {
      addRowsToLibrary([row]);
      host.draw();
    } else if (action === "reveal") revealPath(row.filePath);
    else if (action === "copyPath") await copyPath(row.filePath);
    else if (action === "delete") await deleteRows([row]);
    else if (action === "removeFromIndex" && await removeRowFromIndex(row)) host.reload();
  };
  const openRowMenu = async (row: ResourceRow, anchor: HTMLElement | null, point?: { x: number; y: number }): Promise<void> => {
    const items = resourceRowMenu(row);
    if (!items.length) return;
    const choice = await openPopupMenu({ label: tr("library.actionsFor", { name: row.name }), anchor, point, alignEnd: true, items });
    if (choice) await runMenu(row, choice as ResourceRowMenuAction);
  };
  const openPackMenu = async (packKey: string, anchor: HTMLElement | null, point?: { x: number; y: number }): Promise<void> => {
    const pack = state.entries.find((entry): entry is Extract<ListEntry, { kind: "pack" }> => entry.kind === "pack" && entry.packKey === packKey);
    if (!pack) return;
    const models = pack.rows.filter((row) => row.resourceType === "nam").map((row) => row.libraryId);
    const unused = pack.rows.filter((row) => !row.inUse && !row.builtIn);
    const items = [
      ...(isFeatureEnabled(Features.BlendTools) && models.length >= 2 ? [{ id: "blend", label: tr("library.createBlend") }] : []),
      ...(unused.length ? [{ id: "delete", label: tr("library.deleteUnused", { count: unused.length }), danger: true }] : []),
    ];
    if (!items.length) items.push({ id: "", label: tr("library.nothingToDoForThis"), note: true } as never);
    const choice = await openPopupMenu({ label: tr("library.actionsFor", { name: pack.title }), anchor, point, alignEnd: true, items });
    if (choice === "blend") openBlendForResources(pack.title, pack.packKey, models);
    else if (choice === "delete") await deleteRows(unused);
  };

  // ── Clicks ──
  list.addEventListener("click", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    if (!target) return;

    const empty = target.closest<HTMLElement>("[data-empty-action]")?.dataset.emptyAction;
    if (empty === "clear") return host.clearFilters();
    if (empty === "add-folder") return host.addFolder();

    const row = rowAt(target);
    const actionButton = target.closest<HTMLElement>("[data-row-action]");
    if (actionButton && row) {
      const action = actionButton.dataset.rowAction;
      if (action === "check") {
        setChecked(row, (actionButton as HTMLInputElement).checked, (event as MouseEvent).shiftKey);
      } else if (action === "listen") {
        listen(row);
      } else if (action === "favourite") {
        toggleRowFavourite(row);
        if (state.filter.favouritesOnly && (state.mode === "index" || state.mode === "all")) host.reload();
        else host.draw();
      } else if (action === "details") {
        toggleDetails(row);
      } else if (action === "used-by") {
        virtualList.forgetMeasurement(row.key);
        if (state.expandedKey) virtualList.forgetMeasurement(state.expandedKey);
        if (state.expandedKey === row.key && state.expandedTab === "used-by") {
          state.expandedKey = null;
          state.expandedTab = "details";
        } else {
          state.expandedKey = row.key;
          state.expandedTab = "used-by";
        }
        host.redrawRows();
      } else if (action === "menu") {
        void openRowMenu(row, actionButton);
      } else if (action === "add") {
        addRowsToLibrary([row]);
        host.draw();
      } else if (action === "copies" && row.contentHash) {
        host.setFilter({ copiesOf: { contentHash: row.contentHash, resourceType: row.resourceType, name: row.name } });
      }
      return;
    }

    const detailsTabBtn = target.closest<HTMLElement>("[data-details-tab]");
    if (detailsTabBtn && row) {
      const nextTab = detailsTabBtn.dataset.detailsTab;
      if (nextTab === "details" || nextTab === "used-by") {
        state.expandedKey = row.key;
        state.expandedTab = nextTab;
        virtualList.forgetMeasurement(row.key);
        host.redrawRows();
      }
      return;
    }

    const useActionBtn = target.closest<HTMLElement>("[data-use-action]");
    if (useActionBtn) {
      handleUseAction(
        useActionBtn.dataset.useAction ?? "",
        useActionBtn.dataset.useKind ?? "",
        useActionBtn.dataset.useId ?? "",
      );
      return;
    }

    const packTab = target.closest<HTMLButtonElement>(".resource-browser-pack-section-tab[data-pack-key]");
    if (packTab) {
      const packKey = packTab.dataset.packKey ?? "";
      const section = packTab.dataset.packSection;
      if (packKey && (section === "models" || section === "details")) {
        state.packSections.set(packKey, section);
        virtualList.forgetMeasurement(`pack-details:${packKey}`);
        host.draw();
      }
      return;
    }
    const packMenu = target.closest<HTMLElement>("[data-pack-menu]");
    if (packMenu) {
      void openPackMenu(packMenu.dataset.packMenu ?? "", packMenu);
      return;
    }
    const packHeader = target.closest<HTMLElement>(".resource-browser-pack-header[data-pack-key]");
    if (packHeader) {
      host.togglePack(packHeader.dataset.packKey ?? "", packHeader.getAttribute("aria-expanded") !== "true");
      return;
    }

    const tag = target.closest<HTMLElement>("[data-filter-tag]")?.dataset.filterTag;
    if (tag) return host.setFilter({ tags: toggleTag(state.filter.tags, tag) });
    const creator = target.closest<HTMLElement>("[data-filter-creator]")?.dataset.filterCreator;
    if (creator) {
      // Folders are not listed by creator; there the name is searched for.
      return host.setFilter(state.source.group === "library" ? { creator } : { query: creator });
    }
    const jump = target.closest<HTMLElement>("[data-jump-folder]")?.dataset.jumpFolder;
    if (jump) return host.openFolder(jump);

    const reveal = target.closest<HTMLElement>(".resource-browser-reveal-path-btn");
    if (reveal) return revealPath(reveal.dataset.path ?? "");
    const copy = target.closest<HTMLElement>(".resource-browser-local-path-copy-btn");
    if (copy) return void copyPath(copy.dataset.copyPath ?? "");
    const change = target.closest<HTMLElement>(".resource-browser-change-path-btn");
    if (change && row?.origin === "library") {
      return postMessage({ type: "browseLibraryResourcePath", resourceType: row.resourceType, resourceId: row.libraryId });
    }
    const identify = target.closest<HTMLButtonElement>(".resource-browser-details-tone3000-lookup-btn");
    if (identify && row) {
      if (row.origin === "library") void lookUpOnTone3000(identify, row.resourceType, () => host.draw());
      else if (row.file) void lookUpFolderFileOnTone3000(identify, row.file, () => host.draw());
      return;
    }
    const openToneBtn = target.closest<HTMLElement>(".resource-browser-details-tone3000-btn");
    if (openToneBtn) {
      if (row) return openTone(row);
      const packKey = openToneBtn.closest<HTMLElement>("[data-pack-details]")?.dataset.packDetails;
      const repId = openToneBtn.dataset.resourceId ?? "";
      const packDetails = state.entries.find((entry): entry is Extract<ListEntry, { kind: "pack-details" }> => entry.kind === "pack-details" && entry.packKey === packKey);
      const repRow = packDetails?.rows.find((candidate) => candidate.libraryId === repId) ?? packDetails?.rows[0];
      if (repRow) return openTone(repRow);
    }
    if (target.closest("a, summary, button, input")) return;

    const dir = target.closest<HTMLElement>('[data-kind="dir"]');
    if (dir?.dataset.path) return host.openFolder(dir.dataset.path);
    if (row && !target.closest(".resource-browser-item-details-panel") && (event as MouseEvent).detail <= 1) {
      highlight(row.key, false);
    }
  });

  // "All metadata" is remembered, so a redraw while scrolling does not close it.
  list.addEventListener("toggle", (event) => {
    const details = event.target instanceof HTMLDetailsElement && event.target.classList.contains("models-details-all") ? event.target : null;
    const row = details ? rowAt(details) : undefined;
    if (!details || !row) return;
    const next = details.open ? row.key : state.allMetadataKey === row.key ? null : state.allMetadataKey;
    if (next === state.allMetadataKey) return;
    state.allMetadataKey = next;
    virtualList.forgetMeasurement(row.key);
    virtualList.queueWindowRender();
  }, true);

  list.addEventListener("dblclick", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    if (!target || target.closest("button, a, input, select, summary, .resource-browser-item-details-panel")) return;
    const row = rowAt(target);
    if (row) toggleDetails(row);
  });

  list.addEventListener("contextmenu", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    const point = { x: event.clientX, y: event.clientY };
    const packKey = target?.closest<HTMLElement>(".models-pack-row")?.querySelector<HTMLElement>("[data-pack-menu]")?.dataset.packMenu;
    const row = rowAt(target);
    if (!row && !packKey) return;
    event.preventDefault();
    if (row) {
      state.highlightKey = row.key;
      host.redrawRows();
      void openRowMenu(row, null, point);
    } else if (packKey) {
      void openPackMenu(packKey, null, point);
    }
  });

  // ── Keyboard ──
  list.addEventListener("keydown", (event) => {
    const target = event.target instanceof HTMLElement ? event.target : null;
    if (!target || target.closest("input:not([type='checkbox']), select, textarea") || event.altKey || event.ctrlKey || event.metaKey) return;
    const entries = state.entries.filter((entry) => entry.kind === "row" || entry.kind === "pack" || entry.kind === "dir");
    if (!entries.length) return;
    const at = entries.findIndex((entry) => entry.key === state.highlightKey);
    const onControl = target !== list && Boolean(target.closest("button, a, summary, input"));

    if (event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "Home" || event.key === "End") {
      event.preventDefault();
      const next = event.key === "Home" ? 0
        : event.key === "End" ? entries.length - 1
          : event.key === "ArrowDown" ? Math.min(entries.length - 1, at + 1) : Math.max(0, at < 0 ? 0 : at - 1);
      list.focus({ preventScroll: true });
      highlight(entries[next].key, true);
      return;
    }
    if (onControl || at < 0) return;
    const entry = entries[at];
    if (event.key === "Enter") {
      event.preventDefault();
      if (entry.kind === "row") listen(entry.row);
      else if (entry.kind === "dir") host.openFolder(entry.dir.path);
      else if (entry.kind === "pack") host.togglePack(entry.packKey, !entry.open);
    } else if (event.key === " " && entry.kind === "row") {
      event.preventDefault();
      if (isRowAvailable(entry.row) || entry.row.origin === "library") setChecked(entry.row, !state.selected.has(entry.key), event.shiftKey);
    } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      const element = list.querySelector<HTMLElement>(`[data-row-key="${CSS.escape(entry.key)}"] [data-row-action="menu"]`);
      if (entry.kind === "row" && element) {
        event.preventDefault();
        void openRowMenu(entry.row, element);
      }
    }
  });

  // ── Dragging a row to the chain ──
  list.addEventListener("pointerdown", (event: PointerEvent) => {
    if (event.button !== 0) return;
    const target = event.target instanceof Element ? event.target : null;
    if (!target || target.closest("button, a, input, select, summary, .resource-browser-item-details-panel")) return;
    const source = target.closest<HTMLElement>("[data-resource-drag-item]");
    const row = source ? rowAt(source) : undefined;
    const payload = row ? rowPayload(row) : null;
    if (source && payload) dispatchResourceItemDragStart({ source, pointerEvent: event, payload });
  });

  // ── Paging and windowing ──
  list.addEventListener("scroll", () => {
    virtualList.queueWindowRender();
    if ((state.mode === "index" || state.mode === "all") && virtualList.distanceFromEnd() < NEAR_END_PX) host.nextPage();
  }, { passive: true });

  // ── Files dropped in: imported to the library ──
  const droppedFiles = (event: DragEvent): File[] =>
    Array.from(event.dataTransfer?.files ?? []).filter((file) => inferDroppedLocalResourceType(file.name) !== null);
  const takesFiles = (event: DragEvent): boolean =>
    (state.source.group === "library" || state.source.group === "all") && Array.from(event.dataTransfer?.types ?? []).includes("Files");
  list.addEventListener("dragover", (event) => {
    if (!takesFiles(event)) return;
    event.preventDefault();
    list.classList.add("riff-drop-active");
    if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
  });
  list.addEventListener("dragleave", (event) => {
    if (event.target === list) list.classList.remove("riff-drop-active");
  });
  list.addEventListener("drop", (event) => {
    list.classList.remove("riff-drop-active");
    const files = droppedFiles(event);
    if (!files.length) return;
    event.preventDefault();
    void importDroppedLibraryFiles(files);
  });

  // ── Bulk bar ──
  bulk.addEventListener("click", (event) => {
    const action = (event.target instanceof Element ? event.target.closest<HTMLElement>("[data-bulk]")?.dataset.bulk : undefined) as BulkAction | undefined;
    if (!action) return;
    if (action === "all") {
      for (const row of state.rows) {
        if (isRowAvailable(row) || row.origin === "library") state.selected.add(row.key);
      }
      host.redrawRows();
      return;
    }
    if (action === "clear") {
      state.selected.clear();
      state.anchorKey = null;
      host.redrawRows();
      list.focus({ preventScroll: true });
      return;
    }
    const chosen = state.rows.filter((row) => state.selected.has(row.key));
    void runBulkAction(action, chosen, {
      knownTags: state.tagCounts.map((entry) => entry.tag),
      categories: state.kindOptions.filter((option) => option.indent && option.type === "nam").map((option) => option.category),
      changed: () => host.draw(),
    });
  });
}
